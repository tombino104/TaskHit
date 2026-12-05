//! Allegati delle note: immagini, PDF, audio, video, qualunque file.
//!
//! Nome e tipo stanno nel testo della nota; qui ci sono solo i byte. Su disco ogni file e' cifrato con
//! una chiave sua, tenuta nel database. Quelli delle note personali arrivano gia' cifrati dal
//! dispositivo: per il server sono rumore.
//!
//! Un file lo scarica chi l'ha caricato e chi puo' leggere una nota che lo usa. Quando nessuna nota
//! lo usa piu', dopo una settimana sparisce.

use crate::{
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    notes,
    state::AppState,
};
use aes_gcm::{Aes256Gcm, KeyInit, aead::Aead};
use axum::{
    Json, Router,
    body::Bytes,
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, fs, path::Path as FsPath, time::Duration};

pub const MAX_FILE_BYTES: usize = 25 * 1024 * 1024;
/// Quanto puo' aggiungere la cifratura del dispositivo, piu' il margine di quella del server.
const OVERHEAD: usize = 64;
/// Il corpo piu' grande di un caricamento.
pub const MAX_UPLOAD_BYTES: usize = MAX_FILE_BYTES + OVERHEAD;
/// Il file piu' grande che puo' stare sul disco (e quindi in un backup).
pub const MAX_STORED_BYTES: u64 = (MAX_FILE_BYTES + 2 * OVERHEAD) as u64;
const MAX_PER_USER: i64 = 500 * 1024 * 1024;
const MAX_TOTAL: i64 = 5 * 1024 * 1024 * 1024;
const UPLOADS_PER_HOUR: u32 = 300;
/// Quanto resta un file che nessuna nota usa: il tempo di annullare, o di ritrovare la rete.
const UNUSED_FOR: i64 = 7 * 86_400;

const TOO_BIG: &str = "il file è troppo grande (al massimo 25 MB)";
const NO_SPACE: &str = "hai finito lo spazio per gli allegati (500 MB)";
const SERVER_FULL: &str = "sul server è finito lo spazio per gli allegati";

pub fn routes() -> Router<AppState> {
    Router::new().route("/files/{id}", get(download).put(upload))
}

/// Cio' che nel testo di una nota richiama un file.
fn mention(id: &str) -> String {
    format!("allegato:{id}")
}

/// La chiave e' nuova per ogni file e si usa una volta sola: il numero usa-e-getta puo' essere fisso.
fn cipher(key: &[u8]) -> Result<Aes256Gcm, ApiError> {
    Aes256Gcm::new_from_slice(key).map_err(|_| ApiError::Internal("chiave di un allegato non valida".into()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UploadQuery {
    /// Assente per i file delle note personali.
    group_id: Option<String>,
}

/// Lo stesso file puo' gia' essere arrivato: l'id lo sceglie il dispositivo, che puo' rimandare.
fn already(c: &Connection, user: &str, id: &str, group: Option<&str>, size: i64) -> Result<bool, ApiError> {
    let found: Option<(Option<String>, Option<String>, i64)> = c
        .query_row("SELECT owner_id, group_id, size FROM files WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    match found {
        None => Ok(false),
        Some((owner, g, s)) if owner.as_deref() == Some(user) && g.as_deref() == group && s == size => Ok(true),
        Some(_) => Err(ApiError::Conflict("esiste già un altro file con questo identificativo")),
    }
}

fn room(c: &Connection, user: &str, size: i64) -> Result<(), ApiError> {
    let mine: i64 = c.query_row("SELECT coalesce(SUM(size), 0) FROM files WHERE owner_id = ?1", params![user], |r| r.get(0))?;
    if mine + size > MAX_PER_USER {
        return Err(ApiError::BadRequest(NO_SPACE));
    }
    let all: i64 = c.query_row("SELECT coalesce(SUM(size), 0) FROM files", [], |r| r.get(0))?;
    if all + size > MAX_TOTAL {
        return Err(ApiError::BadRequest(SERVER_FULL));
    }
    Ok(())
}

async fn upload(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Query(q): Query<UploadQuery>, bytes: Bytes) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !common::valid_id(&id) || bytes.is_empty() {
        return Err(ApiError::BadRequest("file non valido"));
    }
    if bytes.len() > if q.group_id.is_some() { MAX_FILE_BYTES } else { MAX_UPLOAD_BYTES } {
        return Err(ApiError::BadRequest(TOO_BIG));
    }
    if !st.limiter.hit(&format!("file:{}", user.id), UPLOADS_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let size = bytes.len() as i64;
    let dir = st.cfg.files_dir();
    let part = dir.join(format!(".{}.tmp", auth::random_hex(8)));
    let mut key = [0u8; 32];
    rand::fill(&mut key[..]);
    let sealed_to = part.clone();
    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let sealed = cipher(&key)?.encrypt(&Default::default(), &bytes[..]).map_err(|_| ApiError::Internal("cifratura non riuscita".into()))?;
        write_private(&sealed_to, &sealed).map_err(ApiError::internal)
    })
    .await
    .map_err(ApiError::internal)??;

    let (target, temp) = (dir.join(&id), part.clone());
    let done = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            if let Some(g) = &q.group_id {
                notes::require_group(&tx, &user, g)?;
            }
            if already(&tx, &user.id, &id, q.group_id.as_deref(), size)? {
                return Ok(());
            }
            room(&tx, &user.id, size)?;
            tx.execute(
                "INSERT INTO files (id, owner_id, group_id, size, key, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![id, user.id, q.group_id, size, key.as_slice(), now()],
            )?;
            fs::rename(&temp, &target).map_err(ApiError::internal)?;
            tx.commit()?;
            Ok(())
        })
        .await;
    // Se il file non e' servito (rifiutato, o gia' arrivato) la copia di lavoro si butta.
    let _ = fs::remove_file(&part);
    done?;
    Ok(Json(json!({ "ok": true })))
}

fn write_private(path: &FsPath, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options.open(path)?;
    f.write_all(data)?;
    f.sync_all()
}

/// La chiave del file, solo se questa persona lo puo' avere.
fn readable(c: &Connection, u: &AuthUser, id: &str) -> Result<Vec<u8>, ApiError> {
    let (owner, group, key): (Option<String>, Option<String>, Vec<u8>) = c
        .query_row("SELECT owner_id, group_id, key FROM files WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?
        .ok_or(ApiError::NotFound)?;
    let Some(group) = group else {
        return if owner.as_deref() == Some(u.id.as_str()) { Ok(key) } else { Err(ApiError::NotFound) };
    };
    notes::require_group(c, u, &group)?;
    if owner.as_deref() == Some(u.id.as_str()) {
        return Ok(key);
    }
    let reviewer = notes::reviews(c, u, &group)?;
    let used = c
        .prepare(
            "SELECT 1 FROM class_notes WHERE group_id = ?2 AND (
                (published = 1 AND instr(body, ?1) > 0)
                OR ((author_id = ?3 OR ?4) AND (instr(body, ?1) > 0 OR instr(coalesce(draft, ''), ?1) > 0)))",
        )?
        .exists(params![mention(id), group, u.id, reviewer])?;
    if used { Ok(key) } else { Err(ApiError::NotFound) }
}

async fn download(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Response, ApiError> {
    common::require_class_member(&user)?;
    if !common::valid_id(&id) {
        return Err(ApiError::NotFound);
    }
    let path = st.cfg.files_dir().join(&id);
    let key = st.db.run(move |c| readable(c, &user, &id)).await?;
    let bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, ApiError> {
        let sealed = fs::read(path).map_err(|_| ApiError::NotFound)?;
        cipher(&key)?.decrypt(&Default::default(), &sealed[..]).map_err(|_| ApiError::Internal("un allegato non si decifra".into()))
    })
    .await
    .map_err(ApiError::internal)??;
    // Mai interpretato dal browser: l'app sa dal nome che cos'e'.
    Ok(([(header::CONTENT_TYPE, "application/octet-stream"), (header::CONTENT_DISPOSITION, "attachment")], bytes).into_response())
}

/// Segna i file che nessuna nota usa piu', elimina quelli rimasti cosi' troppo a lungo e toglie dal
/// disco cio' che nel database non c'e'.
pub async fn purge(st: &AppState, at: i64) -> Result<usize, ApiError> {
    // Un backup in corso sta copiando gli allegati che ha elencato: intanto non si toglie nulla.
    let _guard = st.backup_lock.lock().await;
    let keep: HashSet<String> = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE files SET unused_since = CASE WHEN
                    (group_id IS NOT NULL AND EXISTS (SELECT 1 FROM class_notes n WHERE n.group_id = files.group_id
                        AND (instr(n.body, 'allegato:' || files.id) > 0 OR instr(coalesce(n.draft, ''), 'allegato:' || files.id) > 0)))
                    OR (group_id IS NULL AND EXISTS (SELECT 1 FROM personal_notes p WHERE p.user_id = files.owner_id AND instr(p.files, files.id) > 0))
                    THEN NULL ELSE coalesce(unused_since, ?1) END",
                params![at],
            )?;
            tx.execute("DELETE FROM files WHERE unused_since <= ?1", params![at - UNUSED_FOR])?;
            let ids = tx.prepare("SELECT id FROM files")?.query_map([], |r| r.get(0))?.collect::<Result<HashSet<String>, _>>()?;
            tx.commit()?;
            Ok(ids)
        })
        .await?;
    let dir = st.cfg.files_dir();
    tokio::task::spawn_blocking(move || {
        let Ok(entries) = fs::read_dir(dir) else { return 0 };
        let mut removed = 0;
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if keep.contains(&name) {
                continue;
            }
            // Un caricamento in corso ha il file prima della riga: i recenti si lasciano.
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(3600));
            if old && fs::remove_file(e.path()).is_ok() {
                removed += 1;
            }
        }
        removed
    })
    .await
    .map_err(ApiError::internal)
}
