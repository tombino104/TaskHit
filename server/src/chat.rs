//! Chat dei rappresentanti: una sola per classe, tra i suoi rappresentanti.
//!
//! Esiste quando la classe ha almeno due rappresentanti attivi; la leggono e la scrivono solo loro,
//! non l'admin e non gli altri ruoli. Solo testo, con le menzioni (`@{id}`, come negli annunci).
//! Chi smette di essere rappresentante o esce dalla classe non la vede piu'.
//! I messaggi stanno in chiaro nel database, come gli annunci: li protegge SQLCipher su disco.

use crate::{
    announcements,
    auth::AuthUser,
    common::{self, now},
    error::ApiError,
    push,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_TEXT: usize = 2000;
const MAX_MENTIONS: usize = 40;
/// Messaggi per pagina: la chat si apre sugli ultimi, i precedenti si caricano a richiesta.
const PAGE: i64 = 60;
/// La chat tiene gli ultimi messaggi; i piu' vecchi si cancellano.
const KEEP: i64 = 5_000;
/// Messaggi che una persona puo' mandare in un minuto.
const MAX_PER_MINUTE: u32 = 30;

/// Per quanto «sta scrivendo» resta acceso dopo l'ultimo segnale: il telefono lo rinnova ogni pochi secondi.
const TYPING_FOR: Duration = Duration::from_secs(6);

const EMPTY: &str = "il messaggio deve avere da 1 a 2000 caratteri";
const NOT_MEMBER: &str = "si possono menzionare solo i rappresentanti della chat";
const NOT_YOURS: &str = "puoi eliminare solo i tuoi messaggi";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/chat/{group}", get(list).post(send))
        .route("/chat/{group}/read", post(read))
        .route("/chat/{group}/typing", post(typing))
        .route("/chat/messages/{id}/delete", post(delete))
}

/// Chi sta scrivendo, per classe: non si salva nel database e si perde al riavvio, senza danno.
#[derive(Default)]
pub struct Typing(Mutex<HashMap<(String, String), Instant>>);

impl Typing {
    fn mark(&self, group: &str, user: &str, at: Instant) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.retain(|_, t| at.duration_since(*t) < TYPING_FOR);
        m.insert((group.to_owned(), user.to_owned()), at);
    }
    fn clear(&self, group: &str, user: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&(group.to_owned(), user.to_owned()));
    }
    /// Gli altri che stanno scrivendo in questa classe adesso.
    fn now_in(&self, group: &str, except: &str, at: Instant) -> Vec<String> {
        let m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<String> = m
            .iter()
            .filter(|((g, u), t)| g == group && u != except && at.duration_since(**t) < TYPING_FOR)
            .map(|((_, u), _)| u.clone())
            .collect();
        out.sort();
        out
    }
}

/// I rappresentanti attivi di una classe, per nome.
fn members(c: &Connection, group: &str) -> Result<Vec<(String, String)>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT u.id, u.display_name FROM group_members m
           JOIN users u ON u.id = m.user_id JOIN groups g ON g.id = m.group_id
          WHERE m.group_id = ?1 AND g.kind = 'classe' AND u.role = 'rappresentante'
            AND u.disabled = 0 AND u.pending = 0 AND u.removed_at IS NULL
          ORDER BY u.display_name COLLATE NOCASE",
    )?;
    let found = stmt.query_map(params![group], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// Chi e' nella chat, se la chat c'e' e `u` ne fa parte. Per gli altri la chat non esiste.
fn open_for(c: &Connection, u: &AuthUser, group: &str) -> Result<Vec<(String, String)>, ApiError> {
    if u.role != "rappresentante" {
        return Err(ApiError::NotFound);
    }
    let people = members(c, group)?;
    if people.len() < 2 || !people.iter().any(|(id, _)| id == &u.id) {
        return Err(ApiError::NotFound);
    }
    Ok(people)
}

/// Gli identificativi menzionati in un testo salvato, nell'ordine in cui compaiono.
fn mentioned_ids(body: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut rest = body;
    while let Some(i) = rest.find("@{") {
        rest = &rest[i + 2..];
        if let Some(id) = rest.get(..32).filter(|id| common::valid_id(id) && rest[32..].starts_with('}')) {
            if !out.iter().any(|o| o == id) {
                out.push(id.to_owned());
            }
        }
    }
    out
}

/// Il nome attuale di chi e' menzionato: segue i cambi di nome e l'eliminazione dell'account.
fn name_of(c: &Connection, cache: &mut HashMap<String, Option<String>>, id: &str) -> Result<Option<String>, ApiError> {
    if let Some(found) = cache.get(id) {
        return Ok(found.clone());
    }
    let name: Option<String> = c.query_row("SELECT display_name FROM users WHERE id = ?1", params![id], |r| r.get(0)).optional()?;
    cache.insert(id.to_owned(), name.clone());
    Ok(name)
}

fn last_read(c: &Connection, user: &str, group: &str) -> Result<i64, ApiError> {
    Ok(c.query_row("SELECT last_id FROM rep_chat_reads WHERE user_id = ?1 AND group_id = ?2", params![user, group], |r| r.get(0))
        .optional()?
        .unwrap_or(0))
}

/// Le chat di questa persona, per l'Inbox: quanti messaggi nuovi e se qualcuno l'ha menzionata.
pub fn summaries(c: &Connection, u: &AuthUser) -> Result<Vec<Value>, ApiError> {
    if u.role != "rappresentante" {
        return Ok(vec![]);
    }
    let mut stmt = c.prepare(
        "SELECT g.id, g.name FROM groups g JOIN group_members m ON m.group_id = g.id
          WHERE m.user_id = ?1 AND g.kind = 'classe' ORDER BY g.name COLLATE NOCASE",
    )?;
    let classes: Vec<(String, String)> = stmt.query_map(params![u.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut out = vec![];
    for (group, name) in classes {
        let people = members(c, &group)?;
        if people.len() < 2 || !people.iter().any(|(id, _)| id == &u.id) {
            continue;
        }
        let read = last_read(c, &u.id, &group)?;
        let (unread, mentioned, last_at): (i64, bool, Option<i64>) = c.query_row(
            "SELECT COUNT(*) FILTER (WHERE id > ?3 AND author_id <> ?2),
                    ifnull(MAX(id > ?3 AND author_id <> ?2 AND instr(body, '@{' || ?2 || '}') > 0), 0),
                    MAX(created_at)
               FROM rep_chat_messages WHERE group_id = ?1",
            params![group, u.id, read],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        out.push(json!({
            "group_id": group, "name": name, "unread": unread, "mentioned": mentioned, "last_at": last_at,
            "members": people.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        }));
    }
    Ok(out)
}

#[derive(Deserialize)]
struct ListQuery {
    /// Solo i messaggi precedenti a questo: per scorrere all'indietro.
    before: Option<i64>,
}

async fn list(State(st): State<AppState>, user: AuthUser, Path(group): Path<String>, Query(q): Query<ListQuery>) -> Result<Json<Value>, ApiError> {
    let writing = st.typing.now_in(&group, &user.id, Instant::now());
    let res = st
        .db
        .run(move |c| {
            let people = open_for(c, &user, &group)?;
            let name: String = c.query_row("SELECT name FROM groups WHERE id = ?1", params![group], |r| r.get(0))?;
            let mut stmt = c.prepare(
                "SELECT m.id, m.author_id, u.display_name, m.body, m.created_at FROM rep_chat_messages m JOIN users u ON u.id = m.author_id
                  WHERE m.group_id = ?1 AND m.id < ?2 ORDER BY m.id DESC LIMIT ?3",
            )?;
            type Row = (i64, String, String, String, i64);
            let mut rows: Vec<Row> = stmt
                .query_map(params![group, q.before.unwrap_or(i64::MAX), PAGE + 1], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
                .collect::<Result<_, _>>()?;
            let more = rows.len() as i64 > PAGE;
            rows.truncate(PAGE as usize);
            rows.reverse();
            let mut names = HashMap::new();
            let mut messages = vec![];
            for (id, author_id, author, body, at) in rows {
                let mut mentions = vec![];
                for who in mentioned_ids(&body) {
                    if let Some(name) = name_of(c, &mut names, &who)? {
                        mentions.push((who, name));
                    }
                }
                messages.push(json!({
                    "id": id, "at": at, "mine": author_id == user.id,
                    "author": { "id": author_id, "name": author },
                    "text": announcements::readable(&body, &mentions),
                    "mentions": mentions.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
                }));
            }
            Ok(json!({
                "group_id": group, "name": name, "more": more, "read_id": last_read(c, &user.id, &group)?,
                "members": people.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
                "messages": messages,
                // Solo chi e' ancora nella chat: i nomi vengono dall'elenco dei membri.
                "typing": people.iter().filter(|(id, _)| writing.contains(id)).map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
            }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SendReq {
    text: String,
    #[serde(default)]
    mentions: Vec<String>,
}

async fn send(State(st): State<AppState>, user: AuthUser, Path(group): Path<String>, Json(req): Json<SendReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    if !st.limiter.hit(&format!("chat:{}", user.id), MAX_PER_MINUTE, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let text = common::optional_text(Some(req.text), MAX_TEXT, EMPTY)?.ok_or(ApiError::BadRequest(EMPTY))?;
    if req.mentions.len() > MAX_MENTIONS {
        return Err(ApiError::BadRequest("troppe persone menzionate"));
    }
    let (group_now, user_id) = (group.clone(), user.id.clone());
    let id = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let people = open_for(&tx, &user, &group)?;
            let mut chosen = vec![];
            for who in &req.mentions {
                let found = people.iter().find(|(id, _)| id == who).ok_or(ApiError::BadRequest(NOT_MEMBER))?;
                chosen.push(found.clone());
            }
            let (body, mentioned) = announcements::mark_mentions(&text, chosen);
            let at = now();
            tx.execute(
                "INSERT INTO rep_chat_messages (group_id, author_id, body, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![group, user.id, body, at],
            )?;
            let id = tx.last_insert_rowid();
            // Chi scrive ha letto fin qui.
            tx.execute(
                "INSERT INTO rep_chat_reads (user_id, group_id, last_id) VALUES (?1, ?2, ?3)
                 ON CONFLICT (user_id, group_id) DO UPDATE SET last_id = max(last_id, excluded.last_id)",
                params![user.id, group, id],
            )?;
            tx.execute(
                "DELETE FROM rep_chat_messages WHERE group_id = ?1 AND id <=
                   (SELECT id FROM rep_chat_messages WHERE group_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET ?2)",
                params![group, KEEP],
            )?;
            let class: String = tx.query_row("SELECT name FROM groups WHERE id = ?1", params![group], |r| r.get(0))?;
            for (who, _) in people.iter().filter(|(who, _)| who != &user.id) {
                let tagged = mentioned.contains(who);
                if tagged || push::wants_chat(&tx, who)? {
                    push::notify(&tx, who, |lang| push::chat_message(&group, &class, &user.display_name, &text, tagged, lang), at)?;
                }
            }
            tx.commit()?;
            Ok(id)
        })
        .await?;
    // Mandato il messaggio, non si sta piu' scrivendo.
    st.typing.clear(&group_now, &user_id);
    Ok(Json(json!({ "id": id })))
}

/// «Sto scrivendo»: il telefono lo manda mentre si scrive, al massimo ogni pochi secondi.
async fn typing(State(st): State<AppState>, user: AuthUser, Path(group): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    if !st.limiter.hit(&format!("chat-typing:{}", user.id), 60, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let (g, u) = (group.clone(), user.id.clone());
    st.db.run(move |c| open_for(c, &user, &group).map(|_| ())).await?;
    st.typing.mark(&g, &u, Instant::now());
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct ReadReq {
    /// L'ultimo messaggio visto.
    id: i64,
}

async fn read(State(st): State<AppState>, user: AuthUser, Path(group): Path<String>, Json(req): Json<ReadReq>) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            open_for(&tx, &user, &group)?;
            let last: i64 = tx.query_row("SELECT ifnull(MAX(id), 0) FROM rep_chat_messages WHERE group_id = ?1", params![group], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO rep_chat_reads (user_id, group_id, last_id) VALUES (?1, ?2, ?3)
                 ON CONFLICT (user_id, group_id) DO UPDATE SET last_id = max(last_id, excluded.last_id)",
                params![user.id, group, req.id.clamp(0, last)],
            )?;
            // Letta la chat, la notifica che non e' ancora partita non serve piu'.
            tx.execute(
                "DELETE FROM push_outbox WHERE tag = ?1 AND subscription_id IN (SELECT id FROM push_subscriptions WHERE user_id = ?2)",
                params![format!("chat-{group}"), user.id],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Un messaggio lo toglie solo chi l'ha scritto.
async fn delete(State(st): State<AppState>, user: AuthUser, Path(id): Path<i64>) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let (group, author): (String, String) = tx
                .query_row("SELECT group_id, author_id FROM rep_chat_messages WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .ok_or(ApiError::NotFound)?;
            open_for(&tx, &user, &group)?;
            if author != user.id {
                return Err(ApiError::Forbidden(NOT_YOURS));
            }
            tx.execute("DELETE FROM rep_chat_messages WHERE id = ?1", params![id])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, role: &str) -> AuthUser {
        AuthUser { id: id.into(), username: id.into(), display_name: id.into(), role: role.into(), session_id: "s".into() }
    }

    const R1: &str = "11111111111111111111111111111111";
    const R2: &str = "22222222222222222222222222222222";
    const AL: &str = "33333333333333333333333333333333";

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::db::migrate(&mut c).unwrap();
        c.execute_batch(&format!(
            "INSERT INTO users (id, username, display_name, role, auth_hash, kdf_salt, wrapped_key, created_at, updated_at)
             VALUES ('{R1}','anna','Anna Rossi','rappresentante','h','s','w',0,0), ('{R2}','ugo','Ugo','rappresentante','h','s','w',0,0),
                    ('{AL}','eva','Eva','alunno','h','s','w',0,0);
             INSERT INTO groups (id, name, kind, created_at) VALUES ('g','4B','classe',0);
             INSERT INTO group_members (group_id, user_id) VALUES ('g','{R1}'), ('g','{R2}'), ('g','{AL}');"
        ))
        .unwrap();
        c
    }

    #[test]
    fn sta_scrivendo_si_spegne_da_solo_e_non_mostra_se_stessi() {
        let t = Typing::default();
        let at = Instant::now();
        t.mark("g", R1, at);
        assert_eq!(t.now_in("g", R2, at), vec![R1.to_owned()]);
        assert!(t.now_in("g", R1, at).is_empty(), "chi scrive non vede se stesso");
        assert!(t.now_in("altra", R2, at).is_empty(), "solo nella sua classe");
        assert!(t.now_in("g", R2, at + TYPING_FOR).is_empty(), "dopo qualche secondo senza segnali si spegne");
        t.mark("g", R1, at);
        t.clear("g", R1);
        assert!(t.now_in("g", R2, at).is_empty(), "mandato il messaggio, si spegne subito");
    }

    #[test]
    fn la_chat_e_solo_dei_rappresentanti_e_ne_servono_due() {
        let c = db();
        assert_eq!(open_for(&c, &user(R1, "rappresentante"), "g").unwrap().len(), 2);
        assert!(open_for(&c, &user(AL, "alunno"), "g").is_err(), "un alunno della classe non la vede");
        assert_eq!(summaries(&c, &user(R1, "rappresentante")).unwrap().len(), 1);
        c.execute("UPDATE users SET disabled = 1 WHERE id = ?1", params![R2]).unwrap();
        assert!(open_for(&c, &user(R1, "rappresentante"), "g").is_err(), "con un solo rappresentante attivo la chat sparisce");
        assert!(summaries(&c, &user(R1, "rappresentante")).unwrap().is_empty());
    }

    #[test]
    fn i_nuovi_si_contano_dopo_l_ultimo_letto() {
        let c = db();
        c.execute_batch(&format!(
            "INSERT INTO rep_chat_messages (group_id, author_id, body, created_at) VALUES
               ('g','{R2}','ciao',1), ('g','{R2}','@{{{R1}}} domani?',2), ('g','{R1}','si',3);"
        ))
        .unwrap();
        let s = &summaries(&c, &user(R1, "rappresentante")).unwrap()[0];
        assert_eq!(s["unread"], 2, "i propri messaggi non contano");
        assert_eq!(s["mentioned"], true);
        c.execute("INSERT INTO rep_chat_reads (user_id, group_id, last_id) VALUES (?1, 'g', 2)", params![R1]).unwrap();
        let s = &summaries(&c, &user(R1, "rappresentante")).unwrap()[0];
        assert_eq!(s["unread"], 0);
        assert_eq!(s["mentioned"], false);
    }

    #[test]
    fn le_menzioni_si_ritrovano_nel_testo() {
        let body = format!("@{{{R1}}} e @{{{R2}}} e di nuovo @{{{R1}}}, ma non @{{abc}}");
        assert_eq!(mentioned_ids(&body), [R1, R2]);
        assert!(mentioned_ids("@{").is_empty());
    }

    #[test]
    fn i_messaggi_spariscono_con_la_classe() {
        let c = db();
        c.execute("INSERT INTO rep_chat_messages (group_id, author_id, body, created_at) VALUES ('g', ?1, 'x', 0)", params![R1]).unwrap();
        c.execute("DELETE FROM group_members WHERE group_id = 'g'", []).unwrap();
        c.execute("DELETE FROM groups WHERE id = 'g'", []).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM rep_chat_messages", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }
}
