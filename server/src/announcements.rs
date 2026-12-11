//! Annunci: messaggi dei rappresentanti a un gruppo, separati dagli eventi.
//!
//! Arrivano nell'Inbox di chi fa parte del gruppo; quelli importanti vengono notificati subito.
//! Chi e' menzionato nel testo e' salvato come `@{id}`, cosi' il nome segue i cambi e le eliminazioni.

use crate::{
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    state::AppState,
    work,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::post,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_TEXT: usize = 2000;
const MAX_MENTIONS: usize = 40;
/// Il server li tiene tutti; la bacheca ne scarica i piu' recenti.
const MAX_LISTED: i64 = 300;
/// Annunci che una persona puo' pubblicare in un'ora.
const MAX_PER_HOUR: u32 = 20;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/announcements", post(create))
        .route("/announcements/{id}/delete", post(delete))
        .route("/announcements/{id}/seen", post(seen))
}

const NOT_ALLOWED: &str = "solo i rappresentanti del gruppo possono pubblicare annunci";
const EMPTY: &str = "l'annuncio deve avere da 1 a 2000 caratteri";
const NOT_MEMBER: &str = "si possono menzionare solo le persone del gruppo";

/// Il rappresentante di un gruppo stabile della classe. I gruppi di lavoro non hanno annunci.
fn may_announce(c: &Connection, u: &AuthUser, group_id: &str) -> Result<bool, ApiError> {
    Ok(u.role == "rappresentante" && common::can_access_group(c, u, group_id)? && !work::is_work_group(c, group_id)?)
}

/// Scrive `@{id}` al posto di `@Nome Cognome`. Restituisce il testo e chi vi compare davvero.
/// I nomi piu' lunghi passano per primi: "@Anna Rossi" non deve diventare la menzione di "Anna".
pub(crate) fn mark_mentions(text: &str, mut people: Vec<(String, String)>) -> (String, Vec<String>) {
    people.sort_by_key(|(_, name)| std::cmp::Reverse(name.len()));
    let mut out = text.to_owned();
    let mut found = vec![];
    for (id, name) in people {
        let written = format!("@{name}");
        if out.contains(&written) {
            out = out.replace(&written, &format!("@{{{id}}}"));
            found.push(id);
        }
    }
    (out, found)
}

/// Il testo come si legge, con i nomi attuali.
pub fn readable(body: &str, mentions: &[(String, String)]) -> String {
    mentions.iter().fold(body.to_owned(), |out, (id, name)| out.replace(&format!("@{{{id}}}"), &format!("@{name}")))
}

pub fn mentions_of(c: &Connection, id: &str) -> Result<Vec<(String, String)>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT u.id, u.display_name FROM announcement_mentions m JOIN users u ON u.id = m.user_id
          WHERE m.announcement_id = ?1 ORDER BY u.display_name COLLATE NOCASE",
    )?;
    let found = stmt.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// Gli annunci dei gruppi dell'utente, dal piu' recente. Chi entra dopo trova i vecchi gia' letti.
pub fn list(c: &Connection, u: &AuthUser) -> Result<Vec<Value>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT a.id, a.group_id, a.body, a.important, a.created_at, w.display_name, a.author_id,
                EXISTS (SELECT 1 FROM inbox i WHERE i.user_id = ?1 AND i.kind = 'announcement' AND i.read_at IS NULL
                          AND json_extract(i.diff, '$.announcement_id') = a.id)
           FROM announcements a
           JOIN group_members m ON m.group_id = a.group_id AND m.user_id = ?1
           JOIN users w ON w.id = a.author_id
          ORDER BY a.created_at DESC, a.rowid DESC LIMIT ?2",
    )?;
    type Row = (String, String, String, bool, i64, String, String, bool);
    let rows: Vec<Row> = stmt
        .query_map(params![u.id, MAX_LISTED], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, group_id, body, important, at, author, author_id, unread)| {
            let mentions = mentions_of(c, &id)?;
            Ok(json!({
                "id": id, "group_id": group_id, "text": readable(&body, &mentions), "important": important, "at": at,
                "author": author, "read": !unread,
                "mentions": mentions.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
                "can_delete": author_id == u.id || may_announce(c, u, &group_id)?,
            }))
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateReq {
    group_id: String,
    text: String,
    #[serde(default)]
    important: bool,
    #[serde(default)]
    mentions: Vec<String>,
}

async fn create(State(st): State<AppState>, user: AuthUser, Json(req): Json<CreateReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    if !st.limiter.hit(&format!("announce:{}", user.id), MAX_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let text = common::optional_text(Some(req.text), MAX_TEXT, EMPTY)?.ok_or(ApiError::BadRequest(EMPTY))?;
    if req.mentions.len() > MAX_MENTIONS {
        return Err(ApiError::BadRequest("troppe persone menzionate"));
    }
    let id = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            if !may_announce(&tx, &user, &req.group_id)? {
                return Err(ApiError::Forbidden(NOT_ALLOWED));
            }
            let mut people = vec![];
            for who in &req.mentions {
                let name: Option<String> = tx
                    .query_row(
                        "SELECT u.display_name FROM group_members m JOIN users u ON u.id = m.user_id
                          WHERE m.group_id = ?1 AND u.id = ?2 AND u.role <> 'admin'",
                        params![req.group_id, who],
                        |r| r.get(0),
                    )
                    .optional()?;
                people.push((who.clone(), name.ok_or(ApiError::BadRequest(NOT_MEMBER))?));
            }
            let (body, mentioned) = mark_mentions(&text, people);
            let id = auth::random_hex(16);
            tx.execute(
                "INSERT INTO announcements (id, group_id, author_id, body, important, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, req.group_id, user.id, body, req.important, now()],
            )?;
            for who in mentioned {
                tx.execute("INSERT OR IGNORE INTO announcement_mentions (announcement_id, user_id) VALUES (?1, ?2)", params![id, who])?;
            }
            let payload = json!({ "announcement_id": id }).to_string();
            tx.execute(
                "INSERT INTO inbox (id, user_id, kind, actor_id, diff, created_at)
                 SELECT lower(hex(randomblob(16))), u.id, 'announcement', ?1, ?2, ?3 FROM users u
                   JOIN group_members m ON m.user_id = u.id
                  WHERE m.group_id = ?4 AND u.disabled = 0 AND u.pending = 0 AND u.id <> ?1",
                params![user.id, payload, now(), req.group_id],
            )?;
            common::audit(&tx, &user.id, "announcement_created", Some(&id))?;
            tx.commit()?;
            Ok(id)
        })
        .await?;
    Ok(Json(json!({ "id": id })))
}

/// Presa visione: vale solo per chi la da'.
async fn seen(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            c.execute(
                "UPDATE inbox SET read_at = ?3 WHERE user_id = ?1 AND kind = 'announcement' AND read_at IS NULL
                    AND json_extract(diff, '$.announcement_id') = ?2",
                params![user.id, id, now()],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Lo toglie chi lo ha scritto, o un rappresentante del gruppo.
async fn delete(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let (group, author): (String, String) = tx
                .query_row("SELECT group_id, author_id FROM announcements WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .ok_or(ApiError::NotFound)?;
            if !common::can_access_group(&tx, &user, &group)? {
                return Err(ApiError::NotFound);
            }
            if author != user.id && !may_announce(&tx, &user, &group)? {
                return Err(ApiError::Forbidden(NOT_ALLOWED));
            }
            tx.execute("DELETE FROM inbox WHERE kind = 'announcement' AND json_extract(diff, '$.announcement_id') = ?1", params![id])?;
            tx.execute("DELETE FROM announcements WHERE id = ?1", params![id])?;
            common::audit(&tx, &user.id, "announcement_deleted", Some(&id))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mentions_keep_the_longest_name_and_follow_renames() {
        let people = vec![("1".to_owned(), "Anna".to_owned()), ("2".to_owned(), "Anna Rossi".to_owned()), ("3".to_owned(), "Ugo".to_owned())];
        let (body, found) = mark_mentions("Domani @Anna Rossi e @Anna.", people);
        assert_eq!(body, "Domani @{2} e @{1}.");
        assert_eq!(found, ["2", "1"], "chi non compare non e' menzionato");
        assert_eq!(readable(&body, &[("1".into(), "Anna B".into()), ("2".into(), "Account eliminato".into())]), "Domani @Account eliminato e @Anna B.");
    }
}
