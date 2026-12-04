//! Cambio e recupero della password.
//!
//! La password protegge la chiave dei dati, che il server conserva solo cifrata: cambiarla significa
//! ricevere dal client la stessa chiave cifrata di nuovo. Chi l'ha dimenticata ha due strade:
//! - la chiave di recupero: il client apre con quella la chiave dei dati e lo dimostra con una prova
//!   derivata dalla chiave stessa; i dati privati restano;
//! - un codice dell'admin, se ha perso anche quella: nasce una chiave dei dati nuova e cio' che era
//!   cifrato con la vecchia viene cancellato.

use crate::{
    api::{hash_blocking, verify_blocking},
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    state::{AppState, ClientIp},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::post,
};
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const RESET_HOURS: i64 = 24;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/keys", post(my_keys))
        .route("/me/password", post(change))
        .route("/me/recovery", post(set_recovery))
        .route("/auth/recover/start", post(recover_start))
        .route("/auth/recover", post(recover))
        .route("/auth/reset", post(reset))
        .route("/users/{id}/reset-code", post(reset_code))
}

pub(crate) fn digest(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

/// Le chiavi di una password nuova, calcolate sul dispositivo.
fn check_keys(auth_key: &str, kdf_salt: &str, wrapped_key: &str) -> Result<(), ApiError> {
    if !auth::valid_b64(auth_key, Some(32), 64) || !auth::valid_b64(kdf_salt, Some(16), 32) || !auth::valid_b64(wrapped_key, None, 512) {
        return Err(ApiError::BadRequest("chiavi non valide"));
    }
    Ok(())
}

fn check_proof(proof: &str) -> Result<(), ApiError> {
    if !auth::valid_b64(proof, Some(32), 64) {
        return Err(ApiError::BadRequest("chiavi non valide"));
    }
    Ok(())
}

/// Chi ha gia' una sessione deve comunque riscrivere la password. Restituisce l'hash appena verificato.
pub(crate) async fn require_password(st: &AppState, user: &AuthUser, auth_key: String) -> Result<String, ApiError> {
    if !st.limiter.hit(&format!("password:{}", user.id), st.cfg.security.login_attempts_per_minute_user, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let uid = user.id.clone();
    let hash: String = st.db.run(move |c| Ok(c.query_row("SELECT auth_hash FROM users WHERE id = ?1", params![uid], |r| r.get(0))?)).await?;
    if !auth::valid_b64(&auth_key, Some(32), 64) || !verify_blocking(st, auth_key, hash.clone()).await? {
        // Non 401: la sessione e' valida, e' sbagliata la password.
        return Err(ApiError::Forbidden("password errata"));
    }
    Ok(hash)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeysReq {
    auth_key: String,
}

/// La chiave dei dati cifrata, che serve al client per cifrarla di nuovo.
async fn my_keys(State(st): State<AppState>, user: AuthUser, Json(req): Json<KeysReq>) -> Result<Json<Value>, ApiError> {
    require_password(&st, &user, req.auth_key).await?;
    let wrapped: String = st.db.run(move |c| Ok(c.query_row("SELECT wrapped_key FROM users WHERE id = ?1", params![user.id], |r| r.get(0))?)).await?;
    Ok(Json(json!({ "wrapped_key": wrapped })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeReq {
    auth_key: String,
    new_auth_key: String,
    kdf_salt: String,
    wrapped_key: String,
    recovery_proof: String,
}

/// Cambia la password. Gli altri dispositivi devono accedere di nuovo.
async fn change(State(st): State<AppState>, user: AuthUser, Json(req): Json<ChangeReq>) -> Result<Json<Value>, ApiError> {
    check_keys(&req.new_auth_key, &req.kdf_salt, &req.wrapped_key)?;
    check_proof(&req.recovery_proof)?;
    let old = require_password(&st, &user, req.auth_key).await?;
    let hash = hash_blocking(&st, req.new_auth_key).await?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            // `auth_hash = ?2`: se nel frattempo la password e' cambiata altrove, non si sovrascrive.
            let changed = tx.execute(
                "UPDATE users SET auth_hash = ?3, kdf_salt = ?4, wrapped_key = ?5, recovery_proof = ?6, reset_code_hash = NULL, reset_expires = NULL, updated_at = ?7
                  WHERE id = ?1 AND auth_hash = ?2",
                params![user.id, old, hash, req.kdf_salt, req.wrapped_key, digest(&req.recovery_proof), now()],
            )?;
            if changed != 1 {
                return Err(ApiError::Conflict("la password è appena cambiata: riprova"));
            }
            tx.execute("DELETE FROM sessions WHERE user_id = ?1 AND id <> ?2", params![user.id, user.session_id])?;
            common::audit(&tx, &user.id, "password_changed", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoveryReq {
    auth_key: String,
    recovery_proof: String,
    /// Presente quando si crea una chiave di recupero nuova; assente quando si registra solo la prova.
    recovery_wrapped_key: Option<String>,
}

async fn set_recovery(State(st): State<AppState>, user: AuthUser, Json(req): Json<RecoveryReq>) -> Result<Json<Value>, ApiError> {
    check_proof(&req.recovery_proof)?;
    if req.recovery_wrapped_key.as_deref().is_some_and(|k| !auth::valid_b64(k, None, 512)) {
        return Err(ApiError::BadRequest("chiavi non valide"));
    }
    require_password(&st, &user, req.auth_key).await?;
    st.db
        .run(move |c| {
            c.execute(
                "UPDATE users SET recovery_proof = ?2, recovery_wrapped_key = COALESCE(?3, recovery_wrapped_key), updated_at = ?4 WHERE id = ?1",
                params![user.id, digest(&req.recovery_proof), req.recovery_wrapped_key, now()],
            )?;
            if req.recovery_wrapped_key.is_some() {
                common::audit(&c, &user.id, "recovery_key_changed", None)?;
            }
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Limiti per chi non ha una sessione: per indirizzo e per nome, come all'accesso.
fn limit_anonymous(st: &AppState, what: &str, ip: &str, username: &str) -> Result<(), ApiError> {
    let sec = &st.cfg.security;
    if !st.limiter.hit(&format!("{what}-ip:{ip}"), sec.login_attempts_per_minute_ip, 60)
        || !st.limiter.hit(&format!("{what}-user:{username}:{ip}"), sec.login_attempts_per_minute_user, 60)
        || !st.limiter.hit(&format!("{what}-user:{username}"), sec.login_attempts_per_minute_user.saturating_mul(10), 60)
    {
        return Err(ApiError::TooManyRequests);
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartReq {
    username: String,
}

/// La chiave dei dati cifrata con la chiave di recupero. Senza quella non serve a nulla;
/// per i nomi che non esistono ne arriva una finta, stabile e della stessa forma.
async fn recover_start(
    State(st): State<AppState>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    Json(req): Json<StartReq>,
) -> Result<Json<Value>, ApiError> {
    let username = auth::normalize_login(&req.username)?;
    limit_anonymous(&st, "recover-start", &ip, &username)?;
    let u = username.clone();
    let real: Option<String> = st
        .db
        .run(move |c| Ok(c.query_row("SELECT recovery_wrapped_key FROM users WHERE username = ?1", params![u], |r| r.get::<_, Option<String>>(0)).optional()?.flatten()))
        .await?;
    let blob = real.unwrap_or_else(|| auth::fake_wrapped_key(&st.server_key, &username));
    Ok(Json(json!({ "recovery_wrapped_key": blob })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoverReq {
    username: String,
    recovery_proof: String,
    auth_key: String,
    kdf_salt: String,
    wrapped_key: String,
}

/// Password nuova con la chiave di recupero. Non apre una sessione e non toglie sospensioni.
async fn recover(
    State(st): State<AppState>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    Json(req): Json<RecoverReq>,
) -> Result<Json<Value>, ApiError> {
    const WRONG: &str = "nome o chiave di recupero non validi";
    let username = auth::normalize_login(&req.username)?;
    limit_anonymous(&st, "recover", &ip, &username)?;
    check_keys(&req.auth_key, &req.kdf_salt, &req.wrapped_key)?;
    check_proof(&req.recovery_proof)?;
    let (u, proof) = (username, digest(&req.recovery_proof));
    // La prova si controlla prima di spendere un calcolo Argon2.
    let (u2, p2) = (u.clone(), proof.clone());
    let id: String = st
        .db
        .run(move |c| {
            c.query_row("SELECT id FROM users WHERE username = ?1 AND recovery_proof = ?2", params![u2, p2], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::Forbidden(WRONG))
        })
        .await?;
    let hash = hash_blocking(&st, req.auth_key).await?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let changed = tx.execute(
                "UPDATE users SET auth_hash = ?3, kdf_salt = ?4, wrapped_key = ?5, reset_code_hash = NULL, reset_expires = NULL, updated_at = ?6
                  WHERE id = ?1 AND recovery_proof = ?2",
                params![id, proof, hash, req.kdf_salt, req.wrapped_key, now()],
            )?;
            if changed != 1 {
                return Err(ApiError::Forbidden(WRONG));
            }
            tx.execute("DELETE FROM sessions WHERE user_id = ?1", params![id])?;
            common::audit(&tx, &id, "password_recovered", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Solo l'admin, e per gli altri: il codice si consegna di persona.
async fn reset_code(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    if id == user.id {
        return Err(ApiError::Forbidden("per la tua password usa «Cambia password» o la chiave di recupero"));
    }
    let code = crate::people::new_code();
    let (stored, expires) = (digest(&code), now() + RESET_HOURS * 3600);
    st.db
        .run(move |c| {
            let changed = c.execute(
                "UPDATE users SET reset_code_hash = ?2, reset_expires = ?3 WHERE id = ?1 AND pending = 0 AND removed_at IS NULL",
                params![id, stored, expires],
            )?;
            if changed != 1 {
                return Err(ApiError::NotFound);
            }
            common::audit(&c, &user.id, "reset_code_created", Some(&id))?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "code": code, "expires_at": expires })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ResetReq {
    username: String,
    code: String,
    auth_key: String,
    kdf_salt: String,
    wrapped_key: String,
    recovery_wrapped_key: String,
    recovery_proof: String,
}

/// Password nuova con il codice dell'admin. Cio' che era cifrato con la vecchia chiave si cancella.
async fn reset(
    State(st): State<AppState>,
    Extension(ClientIp(ip)): Extension<ClientIp>,
    Json(req): Json<ResetReq>,
) -> Result<Json<Value>, ApiError> {
    const WRONG: &str = "nome o codice non validi, oppure codice scaduto";
    let username = auth::normalize_login(&req.username)?;
    limit_anonymous(&st, "reset", &ip, &username)?;
    check_keys(&req.auth_key, &req.kdf_salt, &req.wrapped_key)?;
    check_proof(&req.recovery_proof)?;
    if !auth::valid_b64(&req.recovery_wrapped_key, None, 512) {
        return Err(ApiError::BadRequest("chiavi non valide"));
    }
    let code = digest(&crate::people::normalize_code(&req.code));
    let (u2, c2) = (username, code.clone());
    let id: String = st
        .db
        .run(move |c| {
            c.query_row("SELECT id FROM users WHERE username = ?1 AND reset_code_hash = ?2 AND reset_expires > ?3", params![u2, c2, now()], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::Forbidden(WRONG))
        })
        .await?;
    let hash = hash_blocking(&st, req.auth_key).await?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let changed = tx.execute(
                "UPDATE users SET auth_hash = ?3, kdf_salt = ?4, wrapped_key = ?5, recovery_wrapped_key = ?6, recovery_proof = ?7,
                        profile_blob = NULL, reset_code_hash = NULL, reset_expires = NULL, updated_at = ?8
                  WHERE id = ?1 AND reset_code_hash = ?2",
                params![id, code, hash, req.kdf_salt, req.wrapped_key, req.recovery_wrapped_key, digest(&req.recovery_proof), now()],
            )?;
            if changed != 1 {
                return Err(ApiError::Forbidden(WRONG));
            }
            tx.execute("DELETE FROM events WHERE owner_id = ?1 AND visibility = 'private'", params![id])?;
            tx.execute("DELETE FROM personal_notes WHERE user_id = ?1", params![id])?;
            tx.execute("DELETE FROM files WHERE owner_id = ?1 AND group_id IS NULL", params![id])?;
            tx.execute("DELETE FROM sessions WHERE user_id = ?1", params![id])?;
            common::audit(&tx, &id, "password_reset", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}
