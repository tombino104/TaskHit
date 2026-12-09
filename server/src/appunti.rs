//! Appunti personali su un evento: una nota di testo che vede solo chi la scrive.
//!
//! Il testo e' cifrato sul dispositivo (stessa chiave degli eventi privati); il server non lo legge.

use crate::{
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{Value, json};

const MAX_PAYLOAD_CHARS: usize = 16_000;
const MAX_APPUNTI: i64 = 5_000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/appunti", get(list))
        .route("/appunti/{id}", put(save))
        .route("/appunti/{id}/delete", post(delete))
}

async fn list(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let rows: Vec<Value> = st
        .db
        .run(move |c| {
            let mut s = c.prepare("SELECT event_id, payload FROM event_appunti WHERE user_id = ?1")?;
            let rows = s.query_map(params![user.id], |r| Ok(json!({ "event_id": r.get::<_, String>(0)?, "payload": r.get::<_, String>(1)? })))?;
            let out = rows.collect::<Result<Vec<_>, _>>()?;
            Ok(out)
        })
        .await?;
    Ok(Json(json!({ "appunti": rows })))
}

#[derive(Deserialize)]
struct SaveReq {
    payload: String,
}

async fn save(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<SaveReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !auth::valid_b64(&req.payload, None, MAX_PAYLOAD_CHARS) {
        return Err(ApiError::BadRequest("contenuto cifrato mancante o non valido"));
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            // Un evento privato e' di chi l'ha creato; uno pubblico lo possono leggere tutti, quindi anche annotare.
            let visible = tx
                .prepare("SELECT 1 FROM events WHERE id = ?1 AND deleted_at IS NULL AND (visibility = 'public' OR owner_id = ?2)")?
                .exists(params![id, user.id])?;
            if !visible {
                return Err(ApiError::NotFound);
            }
            let n: i64 = tx.query_row("SELECT COUNT(*) FROM event_appunti WHERE user_id = ?1 AND event_id <> ?2", params![user.id, id], |r| r.get(0))?;
            if n >= MAX_APPUNTI {
                return Err(ApiError::Conflict("hai raggiunto il numero massimo di appunti"));
            }
            tx.execute(
                "INSERT INTO event_appunti (user_id, event_id, payload, updated_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (user_id, event_id) DO UPDATE SET payload = excluded.payload, updated_at = excluded.updated_at",
                params![user.id, id, req.payload, now()],
            )?;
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
            c.execute("DELETE FROM event_appunti WHERE user_id = ?1 AND event_id = ?2", params![user.id, id])?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    fn db() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::db::migrate(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO users (id, username, display_name, role, auth_hash, kdf_salt, wrapped_key, created_at, updated_at)
             VALUES ('u','mario','Mario','alunno','h','s','w',0,0);
             INSERT INTO events (id, visibility, owner_id, payload, created_by, created_at, updated_by, updated_at)
             VALUES ('e','private','u','x','u',0,'u',0);
             INSERT INTO event_appunti (user_id, event_id, payload, updated_at) VALUES ('u','e','abc',0);",
        )
        .unwrap();
        c
    }

    #[test]
    fn appunti_spariscono_con_l_evento() {
        let c = db();
        c.execute("DELETE FROM events WHERE id = 'e'", []).unwrap();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM event_appunti", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }
}
