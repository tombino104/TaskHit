//! Eventi.
//!
//! Pubblici: campi in chiaro, visibili ai membri del gruppo; i nerd li modificano solo tramite proposta.
//! Privati: il server riceve e restituisce un blob cifrato (`payload`) e non ne conosce il contenuto.
//!
//! I rappresentanti possono programmare la pubblicazione: fino a quell'ora l'evento (`publish_at`) lo
//! vedono solo i rappresentanti del gruppo, senza cronologia ne' notifiche. Poi nasce come gli altri.
//!
//! L'id puo' sceglierlo il dispositivo: chi crea senza rete rimanda finche' non ha risposta, e un
//! doppione non deve nascere.

use crate::{
    auth::{self, AuthUser},
    common::{self, Publish, now},
    error::ApiError,
    state::AppState,
    work,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    response::Response,
    routing::{get, post, put},
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const MAX_PAYLOAD_CHARS: usize = 32_000;
const MAX_PENDING_PROPOSALS: i64 = 50;
const MAX_PRIVATE_EVENTS: i64 = 2_000;
/// 1 gennaio 2100: oltre e' certamente un errore.
const MAX_TIME: i64 = 4_102_444_800;
/// Un evento di piu' giorni (vacanze, stage) dura al massimo questo.
const MAX_LENGTH: i64 = 120 * 86_400;
/// Le date di un evento ricorrente al massimo.
const MAX_SERIES: i64 = 60;
const ALERTS: [&str; 4] = ["g1", "g2", "sera", "sett"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/events", get(list).post(create))
        .route("/events/{id}", put(update))
        .route("/events/{id}/delete", post(delete))
        .route("/events/{id}/history", get(history))
}

const MAX_LINKS: usize = 10;
const MAX_URL_BYTES: usize = 1000;

/// Un collegamento a una risorsa che sta altrove: TaskHit ne conserva solo l'indirizzo.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub url: String,
    #[serde(default)]
    pub name: Option<String>,
}

/// Solo pagine web: niente `javascript:`, `data:` o indirizzi con spazi.
fn web_address(url: &str) -> bool {
    let rest = ["https://", "http://"].iter().find_map(|p| url.get(..p.len()).filter(|s| s.eq_ignore_ascii_case(p)).map(|_| &url[p.len()..]));
    url.len() <= MAX_URL_BYTES && rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/')) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// I campi di un evento pubblico.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub group_id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tag_id: Option<String>,
    #[serde(default)]
    pub label_id: Option<String>,
    #[serde(default)]
    pub sub_kind: Option<String>,
    #[serde(default)]
    pub subject_id: Option<String>,
    pub starts_at: i64,
    #[serde(default)]
    pub ends_at: Option<i64>,
    #[serde(default)]
    pub alerts: Vec<String>,
    #[serde(default)]
    pub links: Vec<Link>,
}

/// Controlla i campi e li normalizza. Si usa sia in ingresso sia quando si approva una proposta.
pub fn clean(c: &Connection, mut d: Data) -> Result<Data, ApiError> {
    d.title = common::required_text(&d.title, 120, "il titolo deve avere da 1 a 120 caratteri")?;
    d.description = common::optional_text(d.description, 4000, "la descrizione è troppo lunga")?;
    if !(0..MAX_TIME).contains(&d.starts_at) || d.ends_at.is_some_and(|e| e <= d.starts_at || e - d.starts_at > MAX_LENGTH) {
        return Err(ApiError::BadRequest("data o orario non validi: la fine deve seguire l'inizio"));
    }
    if !common::exists(c, "SELECT 1 FROM groups WHERE id = ?1", &d.group_id)? {
        return Err(ApiError::BadRequest("il gruppo scelto non esiste"));
    }
    if let Some(t) = &d.tag_id {
        if !common::exists(c, "SELECT 1 FROM tags WHERE id = ?1", t)? {
            return Err(ApiError::BadRequest("la materia scelta non esiste"));
        }
    }
    let subs: Option<String> = match &d.label_id {
        None => None,
        Some(l) => Some(
            c.query_row("SELECT subs FROM labels WHERE id = ?1", params![l], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::BadRequest("il tipo scelto non esiste"))?,
        ),
    };
    if let Some(s) = &d.sub_kind {
        if !subs.as_deref().unwrap_or("").split(',').any(|x| !x.is_empty() && x == s) {
            return Err(ApiError::BadRequest("modalità non valida per questo tipo"));
        }
    }
    if let Some(user) = &d.subject_id {
        let member = c
            .prepare("SELECT 1 FROM group_members m JOIN users u ON u.id = m.user_id
                       WHERE m.group_id = ?1 AND m.user_id = ?2 AND u.role <> 'admin'")?
            .exists(params![d.group_id, user])?;
        if !member {
            return Err(ApiError::BadRequest("l'alunno scelto non fa parte del gruppo"));
        }
    }
    if d.alerts.iter().any(|a| !ALERTS.contains(&a.as_str())) {
        return Err(ApiError::BadRequest("avviso non valido"));
    }
    if d.links.len() > MAX_LINKS {
        return Err(ApiError::BadRequest("troppi link: al massimo 10 per evento"));
    }
    for link in &mut d.links {
        link.url = link.url.trim().to_owned();
        if !web_address(&link.url) {
            return Err(ApiError::BadRequest("un link non è valido: deve essere un indirizzo http o https"));
        }
        link.name = common::optional_text(link.name.take(), 80, "il nome di un link è troppo lungo")?;
    }
    // Ordine fisso e senza doppioni, cosi' il confronto tra versioni e' stabile.
    d.alerts = ALERTS.iter().filter(|a| d.alerts.iter().any(|x| x == *a)).map(|a| (*a).to_owned()).collect();
    Ok(d)
}

pub struct Stored {
    pub visibility: String,
    pub owner_id: String,
    pub rev: i64,
    pub deleted: bool,
    /// Quando sara' pubblicato; assente per quelli gia' visibili.
    pub publish_at: Option<i64>,
    /// Presente solo per gli eventi pubblici.
    pub data: Option<Data>,
}

fn split_alerts(s: &str) -> Vec<String> {
    s.split(',').filter(|x| !x.is_empty()).map(str::to_owned).collect()
}

/// Legge le colonne pubbliche a partire dall'indice `at`, nell'ordine di `DATA_COLUMNS`.
fn data_from_row(r: &Row<'_>, at: usize) -> rusqlite::Result<Option<Data>> {
    let Some(group_id) = r.get::<_, Option<String>>(at)? else { return Ok(None) };
    Ok(Some(Data {
        group_id,
        title: r.get(at + 1)?,
        description: r.get(at + 2)?,
        tag_id: r.get(at + 3)?,
        label_id: r.get(at + 4)?,
        sub_kind: r.get(at + 5)?,
        subject_id: r.get(at + 6)?,
        starts_at: r.get(at + 7)?,
        ends_at: r.get(at + 8)?,
        alerts: split_alerts(&r.get::<_, String>(at + 9)?),
        links: serde_json::from_str(&r.get::<_, String>(at + 10)?).unwrap_or_default(),
    }))
}

const DATA_COLUMNS: &str =
    "e.group_id, e.title, e.description, e.tag_id, e.label_id, e.sub_kind, e.subject_id, e.starts_at, e.ends_at, e.alerts, e.links";

pub fn load(c: &Connection, id: &str) -> Result<Option<Stored>, ApiError> {
    let sql = format!("SELECT e.visibility, e.owner_id, e.rev, e.deleted_at IS NOT NULL, e.publish_at, {DATA_COLUMNS} FROM events e WHERE e.id = ?1");
    Ok(c.query_row(&sql, params![id], |r| {
        Ok(Stored { visibility: r.get(0)?, owner_id: r.get(1)?, rev: r.get(2)?, deleted: r.get(3)?, publish_at: r.get(4)?, data: data_from_row(r, 5)? })
    })
    .optional()?)
}

/// Fotografia dei campi che l'Inbox mostra, cosi' resta leggibile anche se l'evento cambia o sparisce.
pub fn snapshot(d: &Data) -> Value {
    json!({ "title": d.title, "tag_id": d.tag_id, "label_id": d.label_id, "sub_kind": d.sub_kind, "group_id": d.group_id, "starts_at": d.starts_at, "subject_id": d.subject_id })
}

fn diff(old: &Data, new: &Data) -> Map<String, Value> {
    let (a, b) = (json!(old), json!(new));
    let mut out = Map::new();
    if let (Value::Object(a), Value::Object(b)) = (a, b) {
        for (k, v) in b {
            let before = a.get(&k).cloned().unwrap_or(Value::Null);
            if before != v {
                out.insert(k, json!([before, v]));
            }
        }
    }
    out
}

/// Chi ha fatto la modifica e, se era una proposta, chi l'ha approvata.
pub struct Actor<'a> {
    pub id: &'a str,
    pub approver: Option<&'a str>,
}

/// Scrive la voce di cronologia e quella di sincronizzazione, senza avvisare nessuno.
fn note_change(c: &Connection, kind: &str, event_id: &str, who: &Actor<'_>, d: &Data, old_group: Option<&str>, changes: Option<&Map<String, Value>>, rev: i64) -> Result<(), ApiError> {
    let changes_json = changes.map(|m| Value::Object(m.clone()).to_string());
    c.execute(
        "INSERT INTO event_history (event_id, at, actor_id, approver_id, kind, changes) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![event_id, now(), who.id, who.approver, kind, changes_json],
    )?;
    let op = if kind == "deleted" { "delete" } else { "upsert" };
    common::log_change(c, "event", event_id, op, Some(&d.group_id), None, rev)?;
    if let Some(old) = old_group.filter(|g| *g != d.group_id) {
        common::log_change(c, "event", event_id, "delete", Some(old), None, rev)?;
    }
    Ok(())
}

/// Come `note_change`, piu' le notifiche nell'Inbox dei membri.
fn record(c: &Connection, kind: &str, event_id: &str, who: &Actor<'_>, d: &Data, old_group: Option<&str>, changes: Option<&Map<String, Value>>, rev: i64) -> Result<(), ApiError> {
    note_change(c, kind, event_id, who, d, old_group, changes, rev)?;
    let approver_name: Option<String> = match who.approver {
        Some(a) => c.query_row("SELECT display_name FROM users WHERE id = ?1", params![a], |r| r.get(0)).optional()?,
        None => None,
    };
    let payload = json!({ "event": snapshot(d), "changes": changes, "approver": approver_name }).to_string();
    c.execute(
        "INSERT INTO inbox (id, user_id, kind, event_id, actor_id, diff, created_at)
         SELECT lower(hex(randomblob(16))), u.id, ?1, ?2, ?3, ?4, ?5 FROM users u
          WHERE u.disabled = 0 AND u.pending = 0 AND u.id <> ?3 AND u.id <> ifnull(?6, '')
            AND EXISTS (SELECT 1 FROM group_members m WHERE m.user_id = u.id AND m.group_id IN (?7, ?8))",
        params![kind, event_id, who.id, payload, now(), who.approver, d.group_id, old_group.unwrap_or(&d.group_id)],
    )?;
    Ok(())
}

fn insert_row(c: &Connection, id: &str, d: &Data, author: &str, publish_at: Option<i64>) -> Result<(), ApiError> {
    c.execute(
        "INSERT INTO events (id, visibility, owner_id, group_id, title, description, tag_id, label_id, sub_kind, subject_id, starts_at, ends_at, alerts, created_by, created_at, updated_by, updated_at, publish_at, links)
         VALUES (?1, 'public', ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?2, ?13, ?2, ?13, ?14, ?15)",
        params![id, author, d.group_id, d.title, d.description, d.tag_id, d.label_id, d.sub_kind, d.subject_id, d.starts_at, d.ends_at, d.alerts.join(","), now(), publish_at, json!(d.links).to_string()],
    )?;
    Ok(())
}

pub fn insert_public(c: &Connection, id: &str, d: &Data, who: &Actor<'_>) -> Result<(), ApiError> {
    insert_row(c, id, d, who.id, None)?;
    record(c, "added", id, who, d, None, None, 1)
}

/// Un evento pubblico che non entra da solo nell'Inbox: chi lo crea avvisa a modo suo (un giro di turni,
/// le date successive di un evento ricorrente).
pub fn insert_silent(c: &Connection, id: &str, d: &Data, author: &str) -> Result<(), ApiError> {
    insert_row(c, id, d, author, None)?;
    c.execute("INSERT INTO event_history (event_id, at, actor_id, kind) VALUES (?1, ?2, ?3, 'added')", params![id, now(), author])?;
    common::log_change(c, "event", id, "upsert", Some(&d.group_id), None, 1)
}

/// Rende visibile un evento programmato: solo ora compare nella cronologia e nell'Inbox degli altri.
fn release(c: &Connection, id: &str, rev: i64, d: &Data, who: &str) -> Result<(), ApiError> {
    // `updated_at` e' adesso: un avviso la cui ora e' passata mentre l'evento era nascosto non suona.
    c.execute("UPDATE events SET publish_at = NULL, updated_at = ?2, rev = ?3 WHERE id = ?1", params![id, now(), rev])?;
    record(c, "added", id, &Actor { id: who, approver: None }, d, None, None, rev)
}

/// Pubblica gli eventi programmati arrivati alla loro ora. Restituisce quanti.
pub fn publish_scheduled(c: &mut Connection, at: i64) -> Result<usize, ApiError> {
    let tx = c.transaction()?;
    let due: Vec<(String, String)> = tx
        .prepare("SELECT id, updated_by FROM events WHERE publish_at <= ?1 AND deleted_at IS NULL ORDER BY publish_at, rowid")?
        .query_map(params![at], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, who) in &due {
        if let Some(Stored { rev, data: Some(d), .. }) = load(&tx, id)? {
            release(&tx, id, rev + 1, &d, who)?;
        }
    }
    tx.commit()?;
    Ok(due.len())
}

pub async fn publish_due(st: &AppState) -> Result<usize, ApiError> {
    st.db.run(|c| publish_scheduled(c, now())).await
}

/// Restituisce `false` se non cambia nulla (in quel caso non scrive niente).
pub fn update_public(c: &Connection, id: &str, rev: i64, old: &Data, d: &Data, who: &Actor<'_>) -> Result<bool, ApiError> {
    write_update(c, id, rev, old, d, who, true)
}

fn write_update(c: &Connection, id: &str, rev: i64, old: &Data, d: &Data, who: &Actor<'_>, notify: bool) -> Result<bool, ApiError> {
    let changes = diff(old, d);
    if changes.is_empty() {
        return Ok(false);
    }
    c.execute(
        "UPDATE events SET group_id = ?2, title = ?3, description = ?4, tag_id = ?5, label_id = ?6, sub_kind = ?7, subject_id = ?8,
                starts_at = ?9, ends_at = ?10, alerts = ?11, updated_by = ?12, updated_at = ?13, links = ?14, rev = rev + 1 WHERE id = ?1",
        params![id, d.group_id, d.title, d.description, d.tag_id, d.label_id, d.sub_kind, d.subject_id, d.starts_at, d.ends_at, d.alerts.join(","), who.id, now(), json!(d.links).to_string()],
    )?;
    // Una data dei turni spostata a un altro gruppo smette di essere una data dei turni.
    if old.group_id != d.group_id {
        c.execute("DELETE FROM turn_slots WHERE event_id = ?1", params![id])?;
    }
    let write = if notify { record } else { note_change };
    write(c, "modified", id, who, d, Some(&old.group_id), Some(&changes), rev + 1)?;
    Ok(true)
}

pub fn delete_public(c: &Connection, id: &str, rev: i64, d: &Data, who: &Actor<'_>) -> Result<(), ApiError> {
    write_delete(c, id, rev, d, who, true)
}

fn write_delete(c: &Connection, id: &str, rev: i64, d: &Data, who: &Actor<'_>, notify: bool) -> Result<(), ApiError> {
    c.execute(
        "UPDATE events SET deleted_at = ?2, updated_by = ?3, updated_at = ?2, rev = rev + 1 WHERE id = ?1",
        params![id, now(), who.id],
    )?;
    // Chi si era prenotato torna libero di scegliere un'altra data.
    c.execute("DELETE FROM turn_slots WHERE event_id = ?1", params![id])?;
    // Le proposte ancora aperte su un evento eliminato non hanno piu' senso.
    c.execute(
        "UPDATE proposals SET status = 'rejected', decided_by = ?2, decided_at = ?3 WHERE event_id = ?1 AND status = 'pending'",
        params![id, who.approver.unwrap_or(who.id), now()],
    )?;
    let write = if notify { record } else { note_change };
    write(c, "deleted", id, who, d, None, None, rev + 1)
}

/// Una data di un evento ricorrente. Entra nell'Inbox solo la prima: le altre della stessa serie, dallo
/// stesso autore e arrivate entro un giorno, si aggiungono in silenzio.
fn insert_in_series(c: &Connection, id: &str, d: &Data, series: &str, who: &str) -> Result<(), ApiError> {
    let (total, foreign): (i64, i64) = c.query_row(
        "SELECT COUNT(*), ifnull(SUM(created_by <> ?2 OR ifnull(group_id, '') <> ?3), 0) FROM events WHERE series_id = ?1",
        params![series, who, d.group_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if foreign > 0 {
        return Err(ApiError::Conflict(TAKEN));
    }
    if total >= MAX_SERIES {
        return Err(ApiError::Conflict("un evento ricorrente ha al massimo 60 date"));
    }
    let announced = c
        .prepare("SELECT 1 FROM events WHERE series_id = ?1 AND deleted_at IS NULL AND title = ?2 AND label_id IS ?3 AND created_at > ?4")?
        .exists(params![series, d.title, d.label_id, now() - 86_400])?;
    if announced {
        insert_silent(c, id, d, who)?;
    } else {
        insert_public(c, id, d, &Actor { id: who, approver: None })?;
    }
    c.execute("UPDATE events SET series_id = ?2 WHERE id = ?1", params![id, series])?;
    Ok(())
}

/// Le altre date della stessa serie e dello stesso gruppo, tra quelle indicate, ancora pubblicate.
fn sibling(c: &Connection, main: &str, id: &str, group_id: &str) -> Result<Option<Stored>, ApiError> {
    let same = c
        .prepare("SELECT 1 FROM events a JOIN events b ON b.series_id = a.series_id WHERE a.id = ?1 AND b.id = ?2 AND b.id <> a.id AND b.group_id = ?3")?
        .exists(params![main, id, group_id])?;
    if !same {
        return Ok(None);
    }
    Ok(load(c, id)?.filter(|e| !e.deleted && e.publish_at.is_none()))
}

/// Porta sulle date indicate quello che e' cambiato in `main`, ognuna con il suo giorno e orario.
fn follow(c: &Connection, main: &str, old: &Data, new: &Data, following: Vec<Follower>, who: &str) -> Result<(), ApiError> {
    let changes = diff(old, new);
    for f in following {
        let Some(Stored { rev, data: Some(before), .. }) = sibling(c, main, &f.id, &old.group_id)? else { continue };
        // Qualcuno l'ha cambiata nel frattempo: non si salva niente, cosi' non si scrive sopra al suo lavoro.
        if f.rev.is_some_and(|seen| seen != rev) {
            return Err(ApiError::Conflict(STALE_SERIES));
        }
        let mut fields = json!(before);
        for (key, pair) in &changes {
            fields[key] = pair[1].clone();
        }
        fields["starts_at"] = json!(f.starts_at);
        fields["ends_at"] = json!(f.ends_at);
        let after = clean(c, serde_json::from_value(fields).map_err(|e| ApiError::Internal(e.to_string()))?)?;
        write_update(c, &f.id, rev, &before, &after, &Actor { id: who, approver: None }, false)?;
    }
    Ok(())
}

/// Le date della serie che vengono dopo questa.
fn later_in_series(c: &Connection, id: &str, d: &Data) -> Result<Vec<String>, ApiError> {
    Ok(c.prepare(
        "SELECT b.id FROM events a JOIN events b ON b.series_id = a.series_id
          WHERE a.id = ?1 AND b.id <> a.id AND b.group_id = ?2 AND b.starts_at >= ?3 AND b.deleted_at IS NULL AND b.publish_at IS NULL",
    )?
    .query_map(params![id, d.group_id, d.starts_at], |r| r.get(0))?
    .collect::<Result<_, _>>()?)
}

/// Registra una proposta e avvisa chi puo' approvarla: i rappresentanti, o il capogruppo.
fn propose(c: &Connection, u: &AuthUser, id: &str, kind: &str, event_id: Option<&str>, base_rev: Option<i64>, d: &Data, note: Option<&str>) -> Result<(), ApiError> {
    let open: i64 = c.query_row("SELECT COUNT(*) FROM proposals WHERE proposed_by = ?1 AND status = 'pending'", params![u.id], |r| r.get(0))?;
    if open >= MAX_PENDING_PROPOSALS {
        return Err(ApiError::Conflict("hai troppe proposte in attesa: aspetta che vengano decise"));
    }
    c.execute(
        "INSERT INTO proposals (id, kind, event_id, base_rev, proposed_by, data, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![id, kind, event_id, base_rev, u.id, json!(d).to_string(), note, now()],
    )?;
    let payload = json!({ "event": snapshot(d), "proposal_id": id, "proposal_kind": kind }).to_string();
    c.execute(
        "INSERT INTO inbox (id, user_id, kind, event_id, actor_id, diff, created_at)
         SELECT lower(hex(randomblob(16))), u.id, 'proposal', ?1, ?2, ?3, ?4 FROM users u
          WHERE u.disabled = 0 AND u.pending = 0 AND u.id <> ?2
            AND EXISTS (SELECT 1 FROM group_members m JOIN groups g ON g.id = m.group_id
                         WHERE m.user_id = u.id AND g.id = ?5
                           AND CASE WHEN g.expires_at IS NULL THEN u.role = 'rappresentante' ELSE g.leader_id = u.id END)",
        params![event_id, u.id, payload, now(), d.group_id],
    )?;
    Ok(())
}

/// Gli eventi non ancora pubblicati li vedono solo i rappresentanti del gruppo.
fn sees_scheduled(u: &AuthUser) -> bool {
    u.role == "rappresentante"
}

async fn list(State(st): State<AppState>, user: AuthUser, headers: HeaderMap) -> Result<Response, ApiError> {
    let who = user.id.clone();
    if user.role == "admin" {
        return Ok(st.snapshots.events(&who, &headers, vec![]));
    }
    let events = st
        .db
        .run(move |c| {
            let sql = format!(
                "SELECT e.id, e.visibility, e.owner_id, e.rev, e.created_at, e.updated_at, e.created_by,
                        cu.display_name, cu.role, uu.display_name, uu.role,
                        (SELECT a.display_name FROM users a WHERE a.id =
                            (SELECT h.approver_id FROM event_history h WHERE h.event_id = e.id ORDER BY h.id DESC LIMIT 1)),
                        EXISTS (SELECT 1 FROM proposals p WHERE p.event_id = e.id AND p.status = 'pending' AND p.proposed_by = ?1),
                        e.payload, e.publish_at, e.series_id, {DATA_COLUMNS}
                   FROM events e
                   JOIN users cu ON cu.id = e.created_by
                   JOIN users uu ON uu.id = e.updated_by
                  WHERE e.deleted_at IS NULL AND (
                        (e.visibility = 'private' AND e.owner_id = ?1)
                     OR (e.visibility = 'public' AND (e.publish_at IS NULL OR ?2) AND EXISTS
                            (SELECT 1 FROM group_members m WHERE m.group_id = e.group_id AND m.user_id = ?1)))
                  ORDER BY e.starts_at, e.created_at"
            );
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt.query_map(params![user.id, sees_scheduled(&user)], |r| {
                Ok(json!({
                    "id": r.get::<_, String>(0)?,
                    "visibility": r.get::<_, String>(1)?,
                    "owner_id": r.get::<_, String>(2)?,
                    "rev": r.get::<_, i64>(3)?,
                    "created_at": r.get::<_, i64>(4)?,
                    "updated_at": r.get::<_, i64>(5)?,
                    "created_by": { "id": r.get::<_, String>(6)?, "name": r.get::<_, String>(7)?, "role": r.get::<_, String>(8)? },
                    "updated_by": { "name": r.get::<_, String>(9)?, "role": r.get::<_, String>(10)? },
                    "approved_by": r.get::<_, Option<String>>(11)?,
                    "proposed": r.get::<_, bool>(12)?,
                    "payload": r.get::<_, Option<String>>(13)?,
                    "publish_at": r.get::<_, Option<i64>>(14)?,
                    "series_id": r.get::<_, Option<String>>(15)?,
                    "data": data_from_row(r, 16)?,
                }))
            })?;
            let mut found = rows.collect::<Result<Vec<_>, _>>()?;
            crate::turns::attach(c, &user, &mut found)?;
            Ok(found)
        })
        .await?;
    Ok(st.snapshots.events(&who, &headers, events))
}

#[derive(Deserialize)]
struct CreateReq {
    visibility: String,
    /// Scelto dal dispositivo. Obbligatorio per i privati (fa parte del contesto di cifratura); per i
    /// pubblici, se c'e', diventa l'id dell'evento o della proposta e rende ripetibile la richiesta.
    id: Option<String>,
    /// Solo eventi pubblici dei rappresentanti: quando renderlo visibile. Un'ora passata vale subito.
    publish_at: Option<i64>,
    data: Option<Data>,
    payload: Option<String>,
    note: Option<String>,
    /// Solo eventi pubblici che si pubblicano subito: lega le date di un evento ricorrente.
    series: Option<String>,
}

fn check_payload(payload: Option<String>) -> Result<String, ApiError> {
    payload
        .filter(|p| auth::valid_b64(p, None, MAX_PAYLOAD_CHARS))
        .ok_or(ApiError::BadRequest("contenuto cifrato mancante o non valido"))
}

async fn create(State(st): State<AppState>, user: AuthUser, Json(req): Json<CreateReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let out = match req.visibility.as_str() {
                "private" => {
                    if req.data.is_some() || req.series.is_some() {
                        return Err(ApiError::BadRequest("un evento privato non accetta campi in chiaro"));
                    }
                    let id = req.id.filter(|i| common::valid_id(i)).ok_or(ApiError::BadRequest("identificativo non valido"))?;
                    let payload = check_payload(req.payload)?;
                    if req.publish_at.is_some() {
                        return Err(ApiError::BadRequest("la pubblicazione si programma solo per gli eventi pubblici"));
                    }
                    if common::exists(&tx, "SELECT 1 FROM events WHERE id = ?1", &id)? {
                        // La stessa richiesta arrivata due volte: e' gia' salvato.
                        let same = tx
                            .prepare("SELECT 1 FROM events WHERE id = ?1 AND owner_id = ?2 AND visibility = 'private' AND payload = ?3")?
                            .exists(params![id, user.id, payload])?;
                        return if same { Ok(json!({ "status": "saved", "id": id })) } else { Err(ApiError::Conflict(TAKEN)) };
                    }
                    let n: i64 = tx.query_row("SELECT COUNT(*) FROM events WHERE owner_id = ?1 AND visibility = 'private' AND deleted_at IS NULL", params![user.id], |r| r.get(0))?;
                    if n >= MAX_PRIVATE_EVENTS {
                        return Err(ApiError::Conflict("hai raggiunto il numero massimo di eventi privati"));
                    }
                    tx.execute(
                        "INSERT INTO events (id, visibility, owner_id, payload, created_by, created_at, updated_by, updated_at)
                         VALUES (?1, 'private', ?2, ?3, ?2, ?4, ?2, ?4)",
                        params![id, user.id, payload, now()],
                    )?;
                    common::log_change(&tx, "event", &id, "upsert", None, Some(&user.id), 1)?;
                    json!({ "status": "saved", "id": id })
                }
                "public" => {
                    if req.payload.is_some() {
                        return Err(ApiError::BadRequest("un evento pubblico non ha contenuto cifrato"));
                    }
                    let id = match req.id {
                        Some(id) if !common::valid_id(&id) => return Err(ApiError::BadRequest("identificativo non valido")),
                        Some(id) => {
                            if let Some(status) = already_sent(&tx, &user, &id)? {
                                return Ok(json!({ "status": status, "id": id }));
                            }
                            id
                        }
                        None => auth::random_hex(16),
                    };
                    let data = clean(&tx, req.data.ok_or(ApiError::BadRequest("mancano i dati dell'evento"))?)?;
                    if !common::can_access_group(&tx, &user, &data.group_id)? {
                        return Err(ApiError::Forbidden("non fai parte di questo gruppo"));
                    }
                    let right = work::right(&tx, &user, &data.group_id)?;
                    if right == Publish::No {
                        return Err(ApiError::Forbidden(refusal(&tx, &data.group_id)?));
                    }
                    let note = common::optional_text(req.note, 300, "la nota è troppo lunga")?;
                    if let Some(series) = req.series {
                        if !common::valid_id(&series) {
                            return Err(ApiError::BadRequest("identificativo non valido"));
                        }
                        if right != Publish::Direct || req.publish_at.is_some() {
                            return Err(ApiError::BadRequest("un evento ricorrente si pubblica solo subito, senza approvazione"));
                        }
                        insert_in_series(&tx, &id, &data, &series, &user.id)?;
                        json!({ "status": "published", "id": id })
                    } else if let Some(at) = scheduled_time(&tx, &user, &data.group_id, req.publish_at)? {
                        insert_row(&tx, &id, &data, &user.id, Some(at))?;
                        json!({ "status": "scheduled", "id": id })
                    } else if right == Publish::Direct {
                        insert_public(&tx, &id, &data, &Actor { id: &user.id, approver: None })?;
                        json!({ "status": "published", "id": id })
                    } else {
                        propose(&tx, &user, &id, "create", None, None, &data, note.as_deref())?;
                        json!({ "status": "proposed", "id": id })
                    }
                }
                _ => return Err(ApiError::BadRequest("visibilità non valida")),
            };
            tx.commit()?;
            Ok(out)
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct UpdateReq {
    /// Revisione su cui si basa la modifica: se nel frattempo e' cambiata si risponde 409.
    rev: i64,
    data: Option<Data>,
    payload: Option<String>,
    note: Option<String>,
    /// Solo per un evento non ancora pubblicato: la nuova ora (passata, per esempio 0, vale subito).
    /// Assente, resta quella di prima.
    publish_at: Option<i64>,
    /// Evento ricorrente: le date successive a cui portare le stesse modifiche.
    #[serde(default)]
    following: Vec<Follower>,
}

#[derive(Deserialize)]
struct Follower {
    id: String,
    /// La revisione che il dispositivo stava guardando. Manca solo dalle app non ancora aggiornate.
    rev: Option<i64>,
    starts_at: i64,
    ends_at: Option<i64>,
}

/// Una creazione con questo id e' gia' arrivata da questa persona: con che esito.
fn already_sent(c: &Connection, u: &AuthUser, id: &str) -> Result<Option<&'static str>, ApiError> {
    let event: Option<(bool, Option<i64>)> = c
        .query_row("SELECT created_by = ?2 AND visibility = 'public', publish_at FROM events WHERE id = ?1", params![id, u.id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    match event {
        Some((false, _)) => return Err(ApiError::Conflict(TAKEN)),
        Some((true, at)) => return Ok(Some(if at.is_some() { "scheduled" } else { "published" })),
        None => {}
    }
    let proposer: Option<String> = c.query_row("SELECT proposed_by FROM proposals WHERE id = ?1", params![id], |r| r.get(0)).optional()?;
    match proposer {
        Some(p) if p != u.id => Err(ApiError::Conflict(TAKEN)),
        Some(_) => Ok(Some("proposed")),
        None => Ok(None),
    }
}

/// L'ora a cui pubblicare, se va davvero programmata: possono farlo i rappresentanti, non nei gruppi di lavoro.
fn scheduled_time(c: &Connection, u: &AuthUser, group_id: &str, at: Option<i64>) -> Result<Option<i64>, ApiError> {
    let Some(at) = at.filter(|&t| t > now()) else { return Ok(None) };
    if !sees_scheduled(u) || work::is_work_group(c, group_id)? {
        return Err(ApiError::Forbidden("solo i rappresentanti possono programmare la pubblicazione di un evento della classe"));
    }
    if at >= MAX_TIME {
        return Err(ApiError::BadRequest("l'ora di pubblicazione non è valida"));
    }
    Ok(Some(at))
}

/// L'evento, se l'utente puo' vederlo. Gli eventi altrui o di altri gruppi risultano inesistenti.
fn visible(c: &Connection, user: &AuthUser, id: &str) -> Result<Stored, ApiError> {
    let ev = load(c, id)?.filter(|e| !e.deleted).ok_or(ApiError::NotFound)?;
    let ok = match &ev.data {
        Some(d) => (ev.publish_at.is_none() || sees_scheduled(user)) && common::can_access_group(c, user, &d.group_id)?,
        None => ev.owner_id == user.id,
    };
    if ok { Ok(ev) } else { Err(ApiError::NotFound) }
}

/// Perche' non si puo' scrivere in un gruppo di cui si fa parte.
fn refusal(c: &Connection, group_id: &str) -> Result<&'static str, ApiError> {
    Ok(if work::is_work_group(c, group_id)? {
        CLOSED
    } else {
        ROLE_REFUSAL
    })
}

const CLOSED: &str = "il gruppo di lavoro è chiuso: si può solo consultare";
const ROLE_REFUSAL: &str = "il tuo ruolo non permette di modificare gli eventi pubblici";
const TAKEN: &str = "esiste già un evento con questo identificativo";
const STALE: &str = "l'evento è stato modificato nel frattempo: ricarica e riprova";
const STALE_SERIES: &str = "una delle date successive è stata modificata nel frattempo: ricarica e riprova";

async fn update(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<UpdateReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let ev = visible(&tx, &user, &id)?;
            let out = if ev.visibility == "private" {
                if req.data.is_some() {
                    return Err(ApiError::BadRequest("la visibilità di un evento non si può cambiare"));
                }
                let payload = check_payload(req.payload)?;
                if req.publish_at.is_some() {
                    return Err(ApiError::BadRequest("la pubblicazione si programma solo per gli eventi pubblici"));
                }
                if ev.rev != req.rev {
                    return Err(ApiError::Conflict(STALE));
                }
                tx.execute(
                    "UPDATE events SET payload = ?2, updated_by = ?3, updated_at = ?4, rev = rev + 1 WHERE id = ?1",
                    params![id, payload, user.id, now()],
                )?;
                common::log_change(&tx, "event", &id, "upsert", None, Some(&user.id), ev.rev + 1)?;
                "saved"
            } else {
                if req.payload.is_some() {
                    return Err(ApiError::BadRequest("la visibilità di un evento non si può cambiare"));
                }
                let data = clean(&tx, req.data.ok_or(ApiError::BadRequest("mancano i dati dell'evento"))?)?;
                if !common::can_access_group(&tx, &user, &data.group_id)? {
                    return Err(ApiError::Forbidden("non fai parte di questo gruppo"));
                }
                let old = ev.data.as_ref().ok_or_else(|| ApiError::Internal("evento pubblico senza dati".into()))?;
                // Gli eventi non entrano ne' escono dai gruppi di lavoro: li vedrebbe chi non deve.
                if old.group_id != data.group_id && (work::is_work_group(&tx, &old.group_id)? || work::is_work_group(&tx, &data.group_id)?) {
                    return Err(ApiError::BadRequest("un evento non si sposta da o verso un gruppo di lavoro"));
                }
                // Servono i diritti sia sul gruppo di partenza sia su quello di arrivo.
                let right = match (work::right(&tx, &user, &old.group_id)?, work::right(&tx, &user, &data.group_id)?) {
                    (Publish::No, _) => return Err(ApiError::Forbidden(refusal(&tx, &old.group_id)?)),
                    (_, Publish::No) => return Err(ApiError::Forbidden(refusal(&tx, &data.group_id)?)),
                    (Publish::Direct, Publish::Direct) => Publish::Direct,
                    _ => Publish::Propose,
                };
                if ev.rev != req.rev {
                    return Err(ApiError::Conflict(STALE));
                }
                let note = common::optional_text(req.note, 300, "la nota è troppo lunga")?;
                if ev.publish_at.is_some() {
                    // Non ancora pubblicato: si corregge in silenzio.
                    if right != Publish::Direct {
                        return Err(ApiError::Forbidden(ROLE_REFUSAL));
                    }
                    let at = match req.publish_at {
                        None => ev.publish_at,
                        Some(t) => scheduled_time(&tx, &user, &data.group_id, Some(t))?,
                    };
                    tx.execute(
                        "UPDATE events SET group_id = ?2, title = ?3, description = ?4, tag_id = ?5, label_id = ?6, sub_kind = ?7, subject_id = ?8,
                                starts_at = ?9, ends_at = ?10, alerts = ?11, updated_by = ?12, updated_at = ?13, publish_at = ?14, links = ?15, rev = rev + 1 WHERE id = ?1",
                        params![id, data.group_id, data.title, data.description, data.tag_id, data.label_id, data.sub_kind, data.subject_id, data.starts_at, data.ends_at, data.alerts.join(","), user.id, now(), at, json!(data.links).to_string()],
                    )?;
                    match at {
                        Some(_) => "scheduled",
                        None => {
                            release(&tx, &id, ev.rev + 2, &data, &user.id)?;
                            "published"
                        }
                    }
                } else if req.publish_at.is_some_and(|t| t > now()) {
                    return Err(ApiError::BadRequest("un evento già pubblicato non si può riprogrammare"));
                } else if right == Publish::Direct {
                    if req.following.len() as i64 > MAX_SERIES {
                        return Err(ApiError::BadRequest("un evento ricorrente ha al massimo 60 date"));
                    }
                    // Si avvisa una volta sola, con la notizia di questa data.
                    update_public(&tx, &id, ev.rev, old, &data, &Actor { id: &user.id, approver: None })?;
                    follow(&tx, &id, old, &data, req.following, &user.id)?;
                    "published"
                } else {
                    if *old == data {
                        return Err(ApiError::BadRequest("non hai cambiato nulla"));
                    }
                    propose(&tx, &user, &auth::random_hex(16), "update", Some(&id), Some(ev.rev), &data, note.as_deref())?;
                    "proposed"
                }
            };
            tx.commit()?;
            Ok(json!({ "status": out, "id": id }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct DeleteReq {
    rev: i64,
    note: Option<String>,
    /// Evento ricorrente: elimina anche le date successive.
    #[serde(default)]
    following: bool,
}

async fn delete(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<DeleteReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let ev = visible(&tx, &user, &id)?;
            let right = match &ev.data {
                Some(d) => match work::right(&tx, &user, &d.group_id)? {
                    Publish::No => return Err(ApiError::Forbidden(refusal(&tx, &d.group_id)?)),
                    r => r,
                },
                None => Publish::No,
            };
            if ev.rev != req.rev {
                return Err(ApiError::Conflict(STALE));
            }
            let out = match &ev.data {
                None => {
                    // Il contenuto cifrato viene cancellato; resta solo il segno per la sincronizzazione.
                    tx.execute(
                        "UPDATE events SET payload = '', deleted_at = ?2, updated_at = ?2, rev = rev + 1 WHERE id = ?1",
                        params![id, now()],
                    )?;
                    common::log_change(&tx, "event", &id, "delete", None, Some(&user.id), ev.rev + 1)?;
                    "saved"
                }
                // Mai pubblicato: sparisce senza cronologia ne' notifiche.
                Some(_) if ev.publish_at.is_some() => {
                    if right != Publish::Direct {
                        return Err(ApiError::Forbidden(ROLE_REFUSAL));
                    }
                    tx.execute(
                        "UPDATE events SET deleted_at = ?2, updated_by = ?3, updated_at = ?2, publish_at = NULL, rev = rev + 1 WHERE id = ?1",
                        params![id, now(), user.id],
                    )?;
                    "saved"
                }
                Some(d) if right == Publish::Direct => {
                    let who = Actor { id: &user.id, approver: None };
                    if req.following {
                        for other in later_in_series(&tx, &id, d)? {
                            if let Some(Stored { rev, data: Some(od), .. }) = load(&tx, &other)? {
                                write_delete(&tx, &other, rev, &od, &who, false)?;
                            }
                        }
                    }
                    delete_public(&tx, &id, ev.rev, d, &who)?;
                    "published"
                }
                Some(d) => {
                    let note = common::optional_text(req.note, 300, "la nota è troppo lunga")?;
                    propose(&tx, &user, &auth::random_hex(16), "delete", Some(&id), Some(ev.rev), d, note.as_deref())?;
                    "proposed"
                }
            };
            tx.commit()?;
            Ok(json!({ "status": out, "id": id }))
        })
        .await?;
    Ok(Json(res))
}

async fn history(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let items = st
        .db
        .run(move |c| {
            visible(c, &user, &id)?;
            let mut stmt = c.prepare(
                "SELECT h.at, h.kind, h.changes, a.display_name, p.display_name
                   FROM event_history h
                   LEFT JOIN users a ON a.id = h.actor_id
                   LEFT JOIN users p ON p.id = h.approver_id
                  WHERE h.event_id = ?1 ORDER BY h.id DESC LIMIT 50",
            )?;
            let rows = stmt.query_map(params![id], |r| {
                let changes = r.get::<_, Option<String>>(2)?.and_then(|s| serde_json::from_str::<Value>(&s).ok());
                Ok(json!({
                    "at": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "changes": changes,
                    "actor": r.get::<_, Option<String>>(3)?, "approver": r.get::<_, Option<String>>(4)?,
                }))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    Ok(Json(json!({ "history": items })))
}
