//! Note.
//!
//! Della classe: in chiaro, scritte in markdown. Rappresentanti e nerd del gruppo pubblicano da soli e
//! approvano gli altri; finche' una modifica aspetta, la classe continua a leggere la versione di prima.
//! Personali: il dispositivo le cifra; il server conserva blob e revisione, e non sa altro.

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
    routing::{get, post, put},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_TITLE: usize = 120;
const MAX_BODY: usize = 60_000;
const MAX_COMMENT: usize = 1000;
const MAX_FOLDER_NAME: usize = 60;
const MAX_PAYLOAD: usize = 200_000;
const MAX_PERSONAL: i64 = 2_000;
const MAX_PER_AUTHOR: i64 = 1_000;
const MAX_WAITING: i64 = 30;
const MAX_FOLDERS: i64 = 300;
const MAX_DEPTH: i64 = 5;
const WRITES_PER_HOUR: u32 = 600;

const BAD_TITLE: &str = "il titolo deve avere da 1 a 120 caratteri";
const BAD_BODY: &str = "la nota è troppo lunga (al massimo 60000 caratteri)";
const NOT_YOURS: &str = "la modificano l'autore, i rappresentanti e i nerd";
const REVIEWERS_ONLY: &str = "decidono i rappresentanti e i nerd del gruppo";
const STALE: &str = "la nota è cambiata nel frattempo: riaprila";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/notes", get(list).post(create))
        .route("/notes/{id}", put(update))
        .route("/notes/{id}/review", post(review))
        .route("/notes/{id}/delete", post(delete))
        .route("/note-folders", post(create_folder))
        .route("/note-folders/{id}", put(rename_folder))
        .route("/note-folders/{id}/delete", post(delete_folder))
        .route("/personal-notes", get(personal))
        .route("/personal-notes/{id}", put(save_personal))
        .route("/personal-notes/{id}/delete", post(delete_personal))
        .route("/inbox/notes/{id}/read", post(mark_read))
}

/// Chi approva: rappresentanti e nerd, nei gruppi di cui fanno parte.
pub(crate) fn reviews(c: &Connection, u: &AuthUser, group_id: &str) -> Result<bool, ApiError> {
    Ok(matches!(u.role.as_str(), "rappresentante" | "nerd") && common::can_access_group(c, u, group_id)?)
}

/// Le note stanno nei gruppi stabili di cui si fa parte.
pub(crate) fn require_group(c: &Connection, u: &AuthUser, group_id: &str) -> Result<(), ApiError> {
    if !common::can_access_group(c, u, group_id)? || work::is_work_group(c, group_id)? {
        return Err(ApiError::NotFound);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Content {
    pub(crate) title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    tag_id: Option<String>,
    #[serde(default)]
    folder_id: Option<String>,
}

/// Controlla il contenuto. Una nota in una cartella prende la materia della cartella.
fn clean(c: &Connection, group_id: &str, mut n: Content) -> Result<Content, ApiError> {
    n.title = common::required_text(&n.title, MAX_TITLE, BAD_TITLE)?;
    n.body = common::optional_text(Some(n.body), MAX_BODY, BAD_BODY)?.unwrap_or_default();
    if let Some(folder) = &n.folder_id {
        n.tag_id = c
            .query_row("SELECT tag_id FROM note_folders WHERE id = ?1 AND group_id = ?2", params![folder, group_id], |r| r.get(0))
            .optional()?
            .ok_or(ApiError::BadRequest("la cartella non esiste"))?;
    } else if let Some(tag) = &n.tag_id {
        if !common::exists(c, "SELECT 1 FROM tags WHERE id = ?1", tag)? {
            return Err(ApiError::BadRequest("la materia non esiste"));
        }
    }
    Ok(n)
}

pub(crate) struct Note {
    pub(crate) group_id: String,
    author_id: String,
    pub(crate) content: Content,
    pub(crate) published: bool,
    draft: Option<Content>,
    status: Option<String>,
    rev: i64,
}

fn load(c: &Connection, id: &str) -> Result<Option<Note>, ApiError> {
    Ok(c.query_row(
        "SELECT group_id, author_id, title, body, tag_id, folder_id, published, draft, draft_status, rev FROM class_notes WHERE id = ?1",
        params![id],
        |r| {
            let draft: Option<String> = r.get(7)?;
            Ok(Note {
                group_id: r.get(0)?,
                author_id: r.get(1)?,
                content: Content { title: r.get(2)?, body: r.get(3)?, tag_id: r.get(4)?, folder_id: r.get(5)? },
                published: r.get(6)?,
                draft: draft.and_then(|d| serde_json::from_str(&d).ok()),
                status: r.get(8)?,
                rev: r.get(9)?,
            })
        },
    )
    .optional()?)
}

/// La nota, solo se questa persona la puo' vedere.
pub(crate) fn visible(c: &Connection, u: &AuthUser, id: &str) -> Result<(Note, bool), ApiError> {
    let note = load(c, id)?.ok_or(ApiError::NotFound)?;
    require_group(c, u, &note.group_id)?;
    let reviewer = reviews(c, u, &note.group_id)?;
    if !note.published && !reviewer && note.author_id != u.id {
        return Err(ApiError::NotFound);
    }
    Ok((note, reviewer))
}

/// Avvisa nell'Inbox. `to`: una persona sola, i revisori del gruppo, oppure tutti i suoi membri.
pub(crate) enum To<'a> {
    One(&'a str),
    Reviewers,
    Everyone,
}

pub(crate) fn tell(c: &Connection, actor: &str, id: &str, group_id: &str, title: &str, action: &str, comment: Option<&str>, event: Option<Value>, to: To<'_>) -> Result<(), ApiError> {
    let mut payload = json!({ "note": { "id": id, "group_id": group_id, "title": title }, "action": action, "comment": comment });
    if let Some(event) = event {
        payload["event"] = event;
    }
    let payload = payload.to_string();
    let (only, reviewers) = match to {
        To::One(who) => (Some(who), false),
        To::Reviewers => (None, true),
        To::Everyone => (None, false),
    };
    // Di una nota resta una sola novita' non letta per tipo.
    c.execute(
        "DELETE FROM inbox WHERE kind = 'note' AND read_at IS NULL AND json_extract(diff, '$.note.id') = ?1
            AND json_extract(diff, '$.action') = ?2 AND (?3 IS NULL OR user_id = ?3)",
        params![id, action, only],
    )?;
    c.execute(
        "INSERT INTO inbox (id, user_id, kind, actor_id, diff, created_at)
         SELECT lower(hex(randomblob(16))), u.id, 'note', ?1, ?2, ?3 FROM users u
           JOIN group_members m ON m.user_id = u.id AND m.group_id = ?4
          WHERE u.disabled = 0 AND u.pending = 0 AND u.id <> ?1
            AND (?5 IS NULL OR u.id = ?5) AND (?6 = 0 OR u.role IN ('rappresentante', 'nerd'))",
        params![actor, payload, now(), group_id, only, reviewers],
    )?;
    Ok(())
}

/// Le richieste (di approvazione, di collegamento) su una cosa sono evase per tutti.
pub(crate) fn settle(c: &Connection, id: &str, action: &str) -> Result<(), ApiError> {
    c.execute(
        "UPDATE inbox SET read_at = ?2 WHERE kind = 'note' AND read_at IS NULL AND json_extract(diff, '$.action') = ?3 AND json_extract(diff, '$.note.id') = ?1",
        params![id, now(), action],
    )?;
    Ok(())
}

async fn list(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let res = st
        .db
        .run(move |c| {
            let reviewer = matches!(user.role.as_str(), "rappresentante" | "nerd");
            let mut stmt = c.prepare(
                "SELECT n.id, n.group_id, n.author_id, a.display_name, n.tag_id, n.folder_id, n.title, n.body, n.published,
                        n.draft, n.draft_status, n.draft_comment, n.rev, n.created_at, n.updated_at, w.display_name
                   FROM class_notes n
                   JOIN group_members m ON m.group_id = n.group_id AND m.user_id = ?1
                   JOIN users a ON a.id = n.author_id
                   LEFT JOIN users w ON w.id = n.updated_by
                  WHERE n.published = 1 OR n.author_id = ?1 OR ?2
                  ORDER BY n.updated_at DESC, n.rowid DESC",
            )?;
            let notes: Vec<Value> = stmt
                .query_map(params![user.id, reviewer], |r| {
                    let author_id: String = r.get(2)?;
                    let mine = author_id == user.id;
                    let draft: Option<String> = r.get(9)?;
                    let draft = draft
                        .filter(|_| mine || reviewer)
                        .and_then(|d| serde_json::from_str::<Value>(&d).ok())
                        .map(|mut d| {
                            d["status"] = json!(r.get::<_, Option<String>>(10).ok().flatten());
                            d["comment"] = json!(r.get::<_, Option<String>>(11).ok().flatten());
                            d
                        });
                    let published: bool = r.get(8)?;
                    Ok(json!({
                        "id": r.get::<_, String>(0)?, "group_id": r.get::<_, String>(1)?, "author_id": author_id,
                        "author": r.get::<_, String>(3)?, "tag_id": r.get::<_, Option<String>>(4)?, "folder_id": r.get::<_, Option<String>>(5)?,
                        "title": r.get::<_, String>(6)?, "body": r.get::<_, String>(7)?, "published": published, "draft": draft,
                        "rev": r.get::<_, i64>(12)?, "created_at": r.get::<_, i64>(13)?, "updated_at": r.get::<_, i64>(14)?,
                        "updated_by": r.get::<_, Option<String>>(15)?,
                        "can_edit": mine || reviewer, "can_review": reviewer, "can_delete": reviewer || (mine && !published),
                    }))
                })?
                .collect::<Result<_, _>>()?;
            let mut stmt = c.prepare(
                "SELECT f.id, f.group_id, f.tag_id, f.parent_id, f.name FROM note_folders f
                   JOIN group_members m ON m.group_id = f.group_id AND m.user_id = ?1
                  ORDER BY f.name COLLATE NOCASE",
            )?;
            let folders: Vec<Value> = stmt
                .query_map(params![user.id], |r| {
                    Ok(json!({ "id": r.get::<_, String>(0)?, "group_id": r.get::<_, String>(1)?, "tag_id": r.get::<_, Option<String>>(2)?,
                               "parent_id": r.get::<_, Option<String>>(3)?, "name": r.get::<_, String>(4)? }))
                })?
                .collect::<Result<_, _>>()?;
            Ok(json!({ "notes": notes, "folders": folders, "links": crate::links::list(c, &user)? }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct CreateReq {
    group_id: String,
    #[serde(flatten)]
    content: Content,
}

async fn create(State(st): State<AppState>, user: AuthUser, Json(req): Json<CreateReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !st.limiter.hit(&format!("note:{}", user.id), WRITES_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            require_group(&tx, &user, &req.group_id)?;
            let n = clean(&tx, &req.group_id, req.content)?;
            let direct = reviews(&tx, &user, &req.group_id)?;
            let count = |extra: &str| -> Result<i64, ApiError> {
                Ok(tx.query_row(&format!("SELECT COUNT(*) FROM class_notes WHERE author_id = ?1 {extra}"), params![user.id], |r| r.get(0))?)
            };
            if count("")? >= MAX_PER_AUTHOR || (!direct && count("AND draft_status IS NOT NULL")? >= MAX_WAITING) {
                return Err(ApiError::BadRequest("hai troppe note, o troppe in attesa di approvazione"));
            }
            let id = auth::random_hex(16);
            let draft = (!direct).then(|| serde_json::to_string(&n)).transpose().map_err(ApiError::internal)?;
            tx.execute(
                "INSERT INTO class_notes (id, group_id, author_id, tag_id, folder_id, title, body, published, draft, draft_status, created_at, updated_at, updated_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?3)",
                params![id, req.group_id, user.id, n.tag_id, n.folder_id, n.title, n.body, direct, draft, (!direct).then_some("pending"), now()],
            )?;
            let (action, to) = if direct { ("published", To::Everyone) } else { ("review", To::Reviewers) };
            tell(&tx, &user.id, &id, &req.group_id, &n.title, action, None, None, to)?;
            tx.commit()?;
            Ok(json!({ "id": id, "published": direct }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct UpdateReq {
    rev: i64,
    #[serde(flatten)]
    content: Content,
}

async fn update(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<UpdateReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !st.limiter.hit(&format!("note:{}", user.id), WRITES_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let res = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let (note, reviewer) = visible(&tx, &user, &id)?;
            if !reviewer && note.author_id != user.id {
                return Err(ApiError::Forbidden(NOT_YOURS));
            }
            if note.rev != req.rev {
                return Err(ApiError::Conflict(STALE));
            }
            let n = clean(&tx, &note.group_id, req.content)?;
            if reviewer {
                tx.execute(
                    "UPDATE class_notes SET title = ?2, body = ?3, tag_id = ?4, folder_id = ?5, published = 1, draft = NULL, draft_status = NULL,
                            draft_comment = NULL, rev = rev + 1, updated_at = ?6, updated_by = ?7 WHERE id = ?1",
                    params![id, n.title, n.body, n.tag_id, n.folder_id, now(), user.id],
                )?;
                settle(&tx, &id, "review")?;
                let action = if note.published { "updated" } else { "published" };
                tell(&tx, &user.id, &id, &note.group_id, &n.title, action, None, None, To::Everyone)?;
            } else {
                let draft = serde_json::to_string(&n).map_err(ApiError::internal)?;
                tx.execute(
                    "UPDATE class_notes SET draft = ?2, draft_status = 'pending', draft_comment = NULL, rev = rev + 1 WHERE id = ?1",
                    params![id, draft],
                )?;
                // Chi approva ha gia' la richiesta se non l'ha ancora aperta: se ne tiene una.
                tell(&tx, &user.id, &id, &note.group_id, &n.title, "review", None, None, To::Reviewers)?;
            }
            tx.commit()?;
            Ok(json!({ "ok": true, "published": reviewer }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct ReviewReq {
    rev: i64,
    approve: bool,
    #[serde(default)]
    comment: Option<String>,
}

/// Approva la versione in attesa, oppure chiede modifiche spiegando quali.
async fn review(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<ReviewReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let comment = common::optional_text(req.comment, MAX_COMMENT, "il commento è troppo lungo")?;
    if !req.approve && comment.is_none() {
        return Err(ApiError::BadRequest("scrivi quali modifiche servono"));
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let (note, reviewer) = visible(&tx, &user, &id)?;
            if !reviewer {
                return Err(ApiError::Forbidden(REVIEWERS_ONLY));
            }
            if note.rev != req.rev {
                return Err(ApiError::Conflict(STALE));
            }
            let (Some(draft), Some("pending")) = (note.draft, note.status.as_deref()) else {
                return Err(ApiError::Conflict("non c'è niente da approvare"));
            };
            if req.approve {
                // La cartella puo' essere sparita nel frattempo: la nota resta nella materia.
                let mut draft = draft;
                if draft.folder_id.as_ref().is_some_and(|f| !common::exists(&tx, "SELECT 1 FROM note_folders WHERE id = ?1", f).unwrap_or(false)) {
                    draft.folder_id = None;
                }
                if draft.tag_id.as_ref().is_some_and(|t| !common::exists(&tx, "SELECT 1 FROM tags WHERE id = ?1", t).unwrap_or(false)) {
                    draft.tag_id = None;
                }
                tx.execute(
                    "UPDATE class_notes SET title = ?2, body = ?3, tag_id = ?4, folder_id = ?5, published = 1, draft = NULL, draft_status = NULL,
                            draft_comment = NULL, rev = rev + 1, updated_at = ?6, updated_by = author_id WHERE id = ?1",
                    params![id, draft.title, draft.body, draft.tag_id, draft.folder_id, now()],
                )?;
                settle(&tx, &id, "review")?;
                tell(&tx, &user.id, &id, &note.group_id, &draft.title, "approved", comment.as_deref(), None, To::One(&note.author_id))?;
                let action = if note.published { "updated" } else { "published" };
                tell(&tx, &user.id, &id, &note.group_id, &draft.title, action, None, None, To::Everyone)?;
                // L'autore ha gia' saputo dell'approvazione: non serve dirglielo due volte.
                tx.execute(
                    "DELETE FROM inbox WHERE kind = 'note' AND read_at IS NULL AND user_id = ?2 AND json_extract(diff, '$.note.id') = ?1 AND json_extract(diff, '$.action') = ?3",
                    params![id, note.author_id, action],
                )?;
            } else {
                tx.execute("UPDATE class_notes SET draft_status = 'changes', draft_comment = ?2, rev = rev + 1 WHERE id = ?1", params![id, comment])?;
                settle(&tx, &id, "review")?;
                tell(&tx, &user.id, &id, &note.group_id, &draft.title, "changes", comment.as_deref(), None, To::One(&note.author_id))?;
            }
            common::audit(&tx, &user.id, if req.approve { "note_approved" } else { "note_changes" }, Some(&id))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let (note, reviewer) = visible(&tx, &user, &id)?;
            if !reviewer && (note.author_id != user.id || note.published) {
                return Err(ApiError::Forbidden("una nota pubblicata la eliminano i rappresentanti e i nerd"));
            }
            let title = note.draft.as_ref().map_or(&note.content.title, |d| &d.title).clone();
            tx.execute("DELETE FROM inbox WHERE kind = 'note' AND json_extract(diff, '$.note.id') = ?1", params![id])?;
            tx.execute("DELETE FROM class_notes WHERE id = ?1", params![id])?;
            if note.author_id != user.id {
                tell(&tx, &user.id, &id, &note.group_id, &title, "deleted", None, None, To::One(&note.author_id))?;
            }
            common::audit(&tx, &user.id, "note_deleted", Some(&id))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FolderReq {
    group_id: String,
    #[serde(default)]
    tag_id: Option<String>,
    #[serde(default)]
    parent_id: Option<String>,
    name: String,
}

const BAD_FOLDER: &str = "il nome della cartella deve avere da 1 a 60 caratteri";

async fn create_folder(State(st): State<AppState>, user: AuthUser, Json(mut req): Json<FolderReq>) -> Result<Json<Value>, ApiError> {
    let name = common::required_text(&req.name, MAX_FOLDER_NAME, BAD_FOLDER)?;
    let id = st
        .db
        .run(move |c| {
            require_group(c, &user, &req.group_id)?;
            if !reviews(c, &user, &req.group_id)? {
                return Err(ApiError::Forbidden("le cartelle le gestiscono i rappresentanti e i nerd"));
            }
            if c.query_row("SELECT COUNT(*) FROM note_folders WHERE group_id = ?1", params![req.group_id], |r| r.get::<_, i64>(0))? >= MAX_FOLDERS {
                return Err(ApiError::BadRequest("troppe cartelle"));
            }
            if let Some(parent) = &req.parent_id {
                req.tag_id = c
                    .query_row("SELECT tag_id FROM note_folders WHERE id = ?1 AND group_id = ?2", params![parent, req.group_id], |r| r.get(0))
                    .optional()?
                    .ok_or(ApiError::BadRequest("la cartella non esiste"))?;
                let depth: i64 = c.query_row(
                    "WITH RECURSIVE su(id, n) AS (SELECT ?1, 1 UNION ALL SELECT f.parent_id, n + 1 FROM note_folders f JOIN su ON f.id = su.id WHERE f.parent_id IS NOT NULL)
                     SELECT MAX(n) FROM su",
                    params![parent],
                    |r| r.get(0),
                )?;
                if depth >= MAX_DEPTH {
                    return Err(ApiError::BadRequest("troppe cartelle una dentro l'altra"));
                }
            } else if let Some(tag) = &req.tag_id {
                if !common::exists(c, "SELECT 1 FROM tags WHERE id = ?1", tag)? {
                    return Err(ApiError::BadRequest("la materia non esiste"));
                }
            }
            let id = auth::random_hex(16);
            c.execute(
                "INSERT INTO note_folders (id, group_id, tag_id, parent_id, name, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, req.group_id, req.tag_id, req.parent_id, name, now()],
            )?;
            Ok(id)
        })
        .await?;
    Ok(Json(json!({ "id": id })))
}

/// La cartella, se chi chiede la puo' gestire: gruppo e cartella che la contiene.
fn managed_folder(c: &Connection, u: &AuthUser, id: &str) -> Result<(String, Option<String>), ApiError> {
    let (group, parent): (String, Option<String>) = c
        .query_row("SELECT group_id, parent_id FROM note_folders WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or(ApiError::NotFound)?;
    require_group(c, u, &group)?;
    if !reviews(c, u, &group)? {
        return Err(ApiError::Forbidden("le cartelle le gestiscono i rappresentanti e i nerd"));
    }
    Ok((group, parent))
}

#[derive(Deserialize)]
struct RenameReq {
    name: String,
}

async fn rename_folder(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<RenameReq>) -> Result<Json<Value>, ApiError> {
    let name = common::required_text(&req.name, MAX_FOLDER_NAME, BAD_FOLDER)?;
    st.db
        .run(move |c| {
            managed_folder(c, &user, &id)?;
            c.execute("UPDATE note_folders SET name = ?2 WHERE id = ?1", params![id, name])?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Note e sottocartelle salgono di un livello: eliminare una cartella non cancella appunti.
async fn delete_folder(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let (_, parent) = managed_folder(&tx, &user, &id)?;
            tx.execute("UPDATE class_notes SET folder_id = ?2 WHERE folder_id = ?1", params![id, parent])?;
            tx.execute("UPDATE note_folders SET parent_id = ?2 WHERE parent_id = ?1", params![id, parent])?;
            tx.execute("DELETE FROM note_folders WHERE id = ?1", params![id])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Chi apre una nota ha visto le sue novita'. Le richieste da approvare restano finche' non si decide.
async fn mark_read(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            c.execute(
                "UPDATE inbox SET read_at = ?3 WHERE user_id = ?1 AND kind = 'note' AND read_at IS NULL
                    AND json_extract(diff, '$.note.id') = ?2 AND json_extract(diff, '$.action') NOT IN ('review', 'link')",
                params![user.id, id, now()],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn personal(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let notes = st
        .db
        .run(move |c| {
            let mut stmt = c.prepare("SELECT id, payload, rev, updated_at FROM personal_notes WHERE user_id = ?1 ORDER BY updated_at DESC")?;
            let found = stmt.query_map(params![user.id], |r| {
                Ok(json!({ "id": r.get::<_, String>(0)?, "payload": r.get::<_, String>(1)?, "rev": r.get::<_, i64>(2)?, "updated_at": r.get::<_, i64>(3)? }))
            })?;
            Ok(found.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    Ok(Json(json!({ "notes": notes })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersonalReq {
    payload: String,
    /// La revisione da cui parte la modifica; 0 per una nota nuova.
    rev: i64,
    /// Gli allegati che la nota usa: il testo e' cifrato, quindi li dichiara il dispositivo.
    #[serde(default)]
    files: Vec<String>,
}

const MAX_NOTE_FILES: usize = 200;

/// L'id lo sceglie il dispositivo: una nota scritta senza rete si puo' rimandare senza doppioni.
async fn save_personal(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<PersonalReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !common::valid_id(&id) || !auth::valid_b64(&req.payload, None, MAX_PAYLOAD) || req.files.len() > MAX_NOTE_FILES || !req.files.iter().all(|f| common::valid_id(f)) {
        return Err(ApiError::BadRequest("nota non valida o troppo lunga"));
    }
    if !st.limiter.hit(&format!("personal:{}", user.id), MAX_PERSONAL as u32 + WRITES_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let rev = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let current: Option<(i64, String)> = tx
                .query_row("SELECT rev, payload FROM personal_notes WHERE user_id = ?1 AND id = ?2", params![user.id, id], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let rev = match current {
                // La stessa richiesta arrivata due volte.
                Some((rev, payload)) if payload == req.payload => rev,
                Some((rev, _)) if rev == req.rev => {
                    tx.execute(
                        "UPDATE personal_notes SET payload = ?3, rev = rev + 1, updated_at = ?4, files = ?5 WHERE user_id = ?1 AND id = ?2",
                        params![user.id, id, req.payload, now(), req.files.join(" ")],
                    )?;
                    rev + 1
                }
                None if req.rev == 0 => {
                    if tx.query_row("SELECT COUNT(*) FROM personal_notes WHERE user_id = ?1", params![user.id], |r| r.get::<_, i64>(0))? >= MAX_PERSONAL {
                        return Err(ApiError::BadRequest("hai troppe note personali"));
                    }
                    tx.execute("INSERT INTO personal_notes (user_id, id, payload, updated_at, files) VALUES (?1, ?2, ?3, ?4, ?5)", params![user.id, id, req.payload, now(), req.files.join(" ")])?;
                    1
                }
                _ => return Err(ApiError::Conflict(STALE)),
            };
            tx.commit()?;
            Ok(rev)
        })
        .await?;
    Ok(Json(json!({ "rev": rev })))
}

#[derive(Deserialize)]
struct DeletePersonalReq {
    rev: i64,
}

async fn delete_personal(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<DeletePersonalReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            let current: Option<i64> =
                c.query_row("SELECT rev FROM personal_notes WHERE user_id = ?1 AND id = ?2", params![user.id, id], |r| r.get(0)).optional()?;
            match current {
                // Modificata altrove dopo: non si butta via senza che si veda.
                Some(rev) if rev != req.rev => Err(ApiError::Conflict(STALE)),
                _ => {
                    c.execute("DELETE FROM personal_notes WHERE user_id = ?1 AND id = ?2", params![user.id, id])?;
                    Ok(())
                }
            }
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}
