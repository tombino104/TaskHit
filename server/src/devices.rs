//! I dispositivi collegati a un account e le scelte che li accomunano (tema, modalita', lingua).

use crate::{
    auth::AuthUser,
    common::{self, now},
    error::ApiError,
    password,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    routing::{get, post, put},
};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/sessions", get(list))
        .route("/me/sessions/revoke", post(revoke))
        .route("/me/device", put(describe))
        .route("/me/settings", put(save_settings))
}

/// L'identificativo mostrato al client: non e' quello usato per riconoscere la sessione.
fn public_id(session: &str) -> String {
    password::digest(session)[..32].to_owned()
}

async fn list(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    let devices = st
        .db
        .run(move |c| {
            let mut stmt = c.prepare(
                "SELECT s.id, s.created_at, s.last_seen, s.user_agent, s.device,
                        EXISTS (SELECT 1 FROM push_subscriptions p WHERE p.session_id = s.id)
                   FROM sessions s WHERE s.user_id = ?1 AND s.expires_at > ?2
                  ORDER BY s.id = ?3 DESC, s.last_seen DESC, s.created_at DESC",
            )?;
            let rows = stmt.query_map(params![user.id, now(), user.session_id], |r| {
                let id: String = r.get(0)?;
                Ok(json!({
                    "current": id == user.session_id,
                    "id": public_id(&id),
                    "created_at": r.get::<_, i64>(1)?,
                    "last_seen": r.get::<_, i64>(2)?,
                    "user_agent": r.get::<_, Option<String>>(3)?,
                    "device": r.get::<_, Option<String>>(4)?.and_then(|d| serde_json::from_str::<Value>(&d).ok()),
                    "notifications": r.get::<_, bool>(5)?,
                }))
            })?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .await?;
    Ok(Json(json!({ "devices": devices })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RevokeReq {
    /// Chi ha il dispositivo in mano deve comunque conoscere la password.
    auth_key: String,
    /// Il dispositivo da disconnettere; assente = tutti gli altri.
    id: Option<String>,
}

const NOT_HERE: &str = "per uscire da questo dispositivo usa «Esci»";

async fn revoke(State(st): State<AppState>, user: AuthUser, Json(req): Json<RevokeReq>) -> Result<Json<Value>, ApiError> {
    password::require_password(&st, &user, req.auth_key).await?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let others = tx
                .prepare("SELECT id FROM sessions WHERE user_id = ?1 AND id <> ?2")?
                .query_map(params![user.id, user.session_id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?;
            let chosen: Vec<_> = match &req.id {
                None => others,
                Some(id) if *id == public_id(&user.session_id) => return Err(ApiError::BadRequest(NOT_HERE)),
                Some(id) => {
                    let found: Vec<_> = others.into_iter().filter(|s| public_id(s) == *id).collect();
                    if found.is_empty() {
                        return Err(ApiError::NotFound);
                    }
                    found
                }
            };
            for session in chosen {
                // Con la sessione cade anche l'iscrizione alle notifiche.
                tx.execute("DELETE FROM sessions WHERE id = ?1", params![session])?;
            }
            common::audit(&tx, &user.id, "sessions_revoked", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Device {
    /// "telefono", "tablet" o "computer".
    kind: String,
    /// "iphone", "ipad", "android", "mac", "windows", "chromeos", "linux" o "altro".
    system: String,
    /// Il modello, quando il browser lo dice.
    #[serde(default)]
    model: String,
    #[serde(default)]
    browser: String,
    /// Aperta come app installata.
    #[serde(default)]
    installed: bool,
}

const BAD_DEVICE: &str = "descrizione del dispositivo non valida";

async fn describe(State(st): State<AppState>, user: AuthUser, Json(d): Json<Device>) -> Result<Json<Value>, ApiError> {
    let short = |s: &str| s.chars().count() <= 60 && !s.chars().any(char::is_control);
    if !["telefono", "tablet", "computer"].contains(&d.kind.as_str())
        || !["iphone", "ipad", "android", "mac", "windows", "chromeos", "linux", "altro"].contains(&d.system.as_str())
        || !short(&d.model)
        || !short(&d.browser)
    {
        return Err(ApiError::BadRequest(BAD_DEVICE));
    }
    let text = json!(d).to_string();
    st.db
        .run(move |c| {
            c.execute("UPDATE sessions SET device = ?2 WHERE id = ?1", params![user.session_id, text])?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Solo le voci presenti cambiano.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    theme: Option<String>,
    mode: Option<String>,
    language: Option<String>,
    /// Come si disegna il grafico della settimana.
    chart: Option<String>,
    /// La versione di cui la persona ha gia' letto le novita'.
    news: Option<String>,
    /// Ciò che la persona non vuole vedere nel calendario.
    filters: Option<Filters>,
    /// Se in home si vedono anche gli eventi dei giorni dopo oggi.
    upcoming: Option<bool>,
    /// Se sul computer gli eventi della home stanno sotto la giornata, invece che di lato.
    events_below: Option<bool>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Filters {
    /// Tipi di evento nascosti.
    tipi: Vec<String>,
    /// Materie nascoste.
    materie: Vec<String>,
    visibilita: String,
}

const BAD_SETTINGS: &str = "impostazioni non valide";

async fn save_settings(State(st): State<AppState>, user: AuthUser, Json(req): Json<Settings>) -> Result<Json<Value>, ApiError> {
    // Identificativi di file (temi e lingue): corti e senza caratteri strani.
    let plain = |s: &str| (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if req.theme.as_deref().is_some_and(|t| !plain(t))
        || req.language.as_deref().is_some_and(|l| !plain(l))
        || req.news.as_deref().is_some_and(|v| !(1..=16).contains(&v.len()) || !v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
        || req.chart.as_deref().is_some_and(|g| !["linea", "blocchi"].contains(&g))
        || req.mode.as_deref().is_some_and(|m| !["chiaro", "scuro", "sistema", "orari"].contains(&m))
        || req.filters.as_ref().is_some_and(|f| {
            !["tutti", "pubblici", "privati"].contains(&f.visibilita.as_str())
                || [&f.tipi, &f.materie].iter().any(|l| l.len() > 500 || !l.iter().all(|id| plain(id)))
        })
    {
        return Err(ApiError::BadRequest(BAD_SETTINGS));
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let stored: Option<String> = tx.query_row("SELECT settings FROM users WHERE id = ?1", params![user.id], |r| r.get(0))?;
            let mut all: Map<String, Value> = stored.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
            for (key, value) in [("theme", req.theme), ("mode", req.mode), ("language", req.language), ("chart", req.chart), ("news", req.news)] {
                if let Some(v) = value {
                    all.insert(key.into(), Value::String(v));
                }
            }
            for (key, value) in [("upcoming", req.upcoming), ("events_below", req.events_below)] {
                if let Some(v) = value {
                    all.insert(key.into(), Value::Bool(v));
                }
            }
            if let Some(f) = req.filters {
                all.insert("filters".into(), json!(f));
            }
            tx.execute("UPDATE users SET settings = ?2 WHERE id = ?1", params![user.id, Value::Object(all).to_string()])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}
