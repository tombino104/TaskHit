//! Appunti collegati agli eventi: una nota, una cartella o la cartella di una materia.
//!
//! Rappresentanti e nerd del gruppo dell'evento collegano da se'; gli altri lo chiedono a loro.
//! Collegare non allarga nulla: ognuno vede il collegamento solo se puo' vedere sia l'evento sia gli
//! appunti.

use crate::{
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    notes::{self, To},
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::post,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_PER_EVENT: i64 = 30;
const MAX_PENDING: i64 = 30;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/note-links", post(create))
        .route("/note-links/{id}/decide", post(decide))
        .route("/note-links/{id}/delete", post(delete))
}

struct Event {
    group_id: String,
    title: String,
}

/// L'evento, se e' pubblico e questa persona lo vede.
fn event(c: &Connection, u: &AuthUser, id: &str) -> Result<Event, ApiError> {
    c.query_row(
        "SELECT e.group_id, e.title FROM events e JOIN group_members m ON m.group_id = e.group_id AND m.user_id = ?2
          WHERE e.id = ?1 AND e.visibility = 'public' AND e.deleted_at IS NULL AND (e.publish_at IS NULL OR ?3)",
        params![id, u.id, u.role == "rappresentante"],
        |r| Ok(Event { group_id: r.get(0)?, title: r.get(1)? }),
    )
    .optional()?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateReq {
    event_id: String,
    #[serde(default)]
    note_id: Option<String>,
    #[serde(default)]
    folder_id: Option<String>,
    /// La cartella di una materia: serve anche il gruppo.
    #[serde(default)]
    tag_id: Option<String>,
    #[serde(default)]
    group_id: Option<String>,
}

/// Il gruppo e il nome di cio' che si collega, se chi chiede lo puo' vedere.
fn target(c: &Connection, u: &AuthUser, req: &CreateReq) -> Result<(String, String), ApiError> {
    const ONE: ApiError = ApiError::BadRequest("scegli una nota o una cartella");
    match (&req.note_id, &req.folder_id, &req.tag_id) {
        (Some(note), None, None) => {
            let (found, _) = notes::visible(c, u, note)?;
            if !found.published {
                return Err(ApiError::BadRequest("si collegano solo le note già pubblicate"));
            }
            Ok((found.group_id, found.content.title))
        }
        (None, Some(folder), None) => {
            let (group, name): (String, String) = c
                .query_row("SELECT group_id, name FROM note_folders WHERE id = ?1", params![folder], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?
                .ok_or(ApiError::NotFound)?;
            notes::require_group(c, u, &group)?;
            Ok((group, name))
        }
        (None, None, Some(tag)) => {
            let group = req.group_id.clone().ok_or(ONE)?;
            notes::require_group(c, u, &group)?;
            let name = c.query_row("SELECT name FROM tags WHERE id = ?1", params![tag], |r| r.get(0)).optional()?.ok_or(ApiError::NotFound)?;
            Ok((group, name))
        }
        _ => Err(ONE),
    }
}

/// Le notizie di un collegamento: `id` e' quello del collegamento, l'evento serve per arrivarci.
fn tell(c: &Connection, actor: &str, id: &str, event_id: &str, e: &Event, title: &str, action: &str, to: To<'_>) -> Result<(), ApiError> {
    let about = json!({ "id": event_id, "title": e.title });
    notes::tell(c, actor, id, &e.group_id, title, action, None, Some(about), to)
}

fn settle(c: &Connection, id: &str) -> Result<(), ApiError> {
    notes::settle(c, id, "link")
}

async fn create(State(st): State<AppState>, user: AuthUser, Json(req): Json<CreateReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !st.limiter.hit(&format!("link:{}", user.id), 120, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let e = event(&tx, &user, &req.event_id)?;
            let (group, title) = target(&tx, &user, &req)?;
            let direct = notes::reviews(&tx, &user, &e.group_id)?;
            let existing: Option<(String, bool)> = tx
                .query_row(
                    "SELECT id, pending FROM event_notes WHERE event_id = ?1 AND group_id = ?2 AND note_id IS ?3 AND folder_id IS ?4 AND tag_id IS ?5",
                    params![req.event_id, group, req.note_id, req.folder_id, req.tag_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (id, pending) = match existing {
                Some((id, true)) if direct => {
                    tx.execute("UPDATE event_notes SET pending = 0 WHERE id = ?1", params![id])?;
                    settle(&tx, &id)?;
                    (id, false)
                }
                Some(found) => found,
                None => {
                    let count = |sql: &str, with: &str| -> Result<i64, ApiError> { Ok(tx.query_row(sql, params![with], |r| r.get(0))?) };
                    if count("SELECT COUNT(*) FROM event_notes WHERE event_id = ?1", &req.event_id)? >= MAX_PER_EVENT
                        || (!direct && count("SELECT COUNT(*) FROM event_notes WHERE requested_by = ?1 AND pending = 1", &user.id)? >= MAX_PENDING)
                    {
                        return Err(ApiError::BadRequest("troppi appunti collegati o in attesa"));
                    }
                    let id = auth::random_hex(16);
                    tx.execute(
                        "INSERT INTO event_notes (id, event_id, group_id, note_id, folder_id, tag_id, requested_by, pending, created_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                        params![id, req.event_id, group, req.note_id, req.folder_id, req.tag_id, user.id, !direct, now()],
                    )?;
                    if !direct {
                        tell(&tx, &user.id, &id, &req.event_id, &e, &title, "link", To::Reviewers)?;
                    }
                    (id, !direct)
                }
            };
            tx.commit()?;
            Ok(json!({ "id": id, "pending": pending }))
        })
        .await?;
    Ok(Json(res))
}

struct Link {
    event_id: String,
    requested_by: Option<String>,
    pending: bool,
    title: String,
}

fn load(c: &Connection, id: &str) -> Result<Link, ApiError> {
    c.query_row(
        "SELECT l.event_id, l.requested_by, l.pending, coalesce(n.title, f.name, t.name, '')
           FROM event_notes l LEFT JOIN class_notes n ON n.id = l.note_id
           LEFT JOIN note_folders f ON f.id = l.folder_id LEFT JOIN tags t ON t.id = l.tag_id
          WHERE l.id = ?1",
        params![id],
        |r| Ok(Link { event_id: r.get(0)?, requested_by: r.get(1)?, pending: r.get(2)?, title: r.get(3)? }),
    )
    .optional()?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DecideReq {
    approve: bool,
}

async fn decide(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<DecideReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let link = load(&tx, &id)?;
            let e = event(&tx, &user, &link.event_id)?;
            if !notes::reviews(&tx, &user, &e.group_id)? {
                return Err(ApiError::Forbidden("decidono i rappresentanti e i nerd del gruppo"));
            }
            if !link.pending {
                return Err(ApiError::Conflict("non c'è niente da approvare"));
            }
            if req.approve {
                tx.execute("UPDATE event_notes SET pending = 0 WHERE id = ?1", params![id])?;
            } else {
                tx.execute("DELETE FROM event_notes WHERE id = ?1", params![id])?;
            }
            settle(&tx, &id)?;
            if let Some(who) = &link.requested_by {
                tell(&tx, &user.id, &id, &link.event_id, &e, &link.title, if req.approve { "linked" } else { "refused" }, To::One(who))?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Toglie un collegamento (chi approva), o ritira la propria richiesta.
async fn delete(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let link = load(&tx, &id)?;
            let e = event(&tx, &user, &link.event_id)?;
            let mine = link.pending && link.requested_by.as_deref() == Some(user.id.as_str());
            if !mine && !notes::reviews(&tx, &user, &e.group_id)? {
                return Err(ApiError::Forbidden("i collegamenti li tolgono i rappresentanti e i nerd"));
            }
            tx.execute("DELETE FROM event_notes WHERE id = ?1", params![id])?;
            tx.execute("DELETE FROM inbox WHERE kind = 'note' AND read_at IS NULL AND json_extract(diff, '$.note.id') = ?1", params![id])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// I collegamenti che questa persona vede, per l'elenco delle note.
pub fn list(c: &Connection, u: &AuthUser) -> Result<Vec<Value>, ApiError> {
    let reviewer = matches!(u.role.as_str(), "rappresentante" | "nerd");
    let mut stmt = c.prepare(
        "SELECT l.id, l.event_id, l.group_id, l.note_id, l.folder_id, l.tag_id, l.pending, l.requested_by, w.display_name, e.title, e.starts_at
           FROM event_notes l
           JOIN events e ON e.id = l.event_id AND e.deleted_at IS NULL AND (e.publish_at IS NULL OR ?3)
           JOIN group_members em ON em.group_id = e.group_id AND em.user_id = ?1
           JOIN group_members nm ON nm.group_id = l.group_id AND nm.user_id = ?1
           LEFT JOIN class_notes n ON n.id = l.note_id
           LEFT JOIN users w ON w.id = l.requested_by
          WHERE (l.pending = 0 OR l.requested_by = ?1 OR ?2) AND (n.id IS NULL OR n.published = 1)
          ORDER BY l.created_at, l.rowid",
    )?;
    let found = stmt.query_map(params![u.id, reviewer, u.role == "rappresentante"], |r| {
        let requester: Option<String> = r.get(7)?;
        let mine = requester.as_deref() == Some(u.id.as_str());
        let pending: bool = r.get(6)?;
        Ok(json!({
            "id": r.get::<_, String>(0)?, "event_id": r.get::<_, String>(1)?, "group_id": r.get::<_, String>(2)?,
            "note_id": r.get::<_, Option<String>>(3)?, "folder_id": r.get::<_, Option<String>>(4)?, "tag_id": r.get::<_, Option<String>>(5)?,
            "pending": pending, "requester": r.get::<_, Option<String>>(8)?,
            "event_title": r.get::<_, String>(9)?, "event_starts_at": r.get::<_, i64>(10)?,
            "can_decide": reviewer && pending, "can_delete": reviewer || (mine && pending),
        }))
    })?;
    Ok(found.collect::<Result<_, _>>()?)
}
