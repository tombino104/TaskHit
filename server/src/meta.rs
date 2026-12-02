//! Dati di contorno (materie, tipi, gruppi, impostazioni, plugin) e profilo personale.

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
    routing::{get, patch, post, put},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};

const SETTINGS: [&str; 4] = ["instance_name", "public_url", "school_year", "timezone"];
const PLUGINS: [&str; 1] = ["grafico"];
pub const NAME_TAKEN: &str = "esiste gia' un account con questo nome: aggiungi per esempio il secondo nome";
const MAX_PROFILE_CHARS: usize = 100_000;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/meta", get(meta))
        .route("/tags", post(create_tag))
        .route("/tags/{id}", patch(update_tag).delete(delete_tag))
        .route("/labels", post(create_label))
        .route("/labels/{id}", patch(update_label).delete(delete_label))
        .route("/settings", put(save_settings))
        .route("/plugins/{id}", put(save_plugin))
        .route("/me", get(me).patch(update_me))
        .route("/admin/status", get(admin_status))
}

fn rows(c: &Connection, sql: &str, f: impl Fn(&rusqlite::Row<'_>) -> rusqlite::Result<Value>) -> Result<Vec<Value>, ApiError> {
    let mut stmt = c.prepare(sql)?;
    Ok(stmt.query_map([], |r| f(r))?.collect::<Result<_, _>>()?)
}

fn plugin_enabled(c: &Connection, plugin: &str, scope: &str, user_id: &str) -> Result<bool, ApiError> {
    Ok(c.query_row(
        "SELECT enabled FROM plugin_state WHERE plugin_id = ?1 AND scope = ?2 AND user_id = ?3",
        params![plugin, scope, user_id],
        |r| r.get::<_, bool>(0),
    )
    .optional()?
    .unwrap_or(true))
}

async fn meta(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    let res = st
        .db
        .run(move |c| {
            let tags = rows(c, "SELECT id, name, color FROM tags ORDER BY sort, name COLLATE NOCASE", |r| {
                Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "color": r.get::<_, String>(2)? }))
            })?;
            let labels = rows(c, "SELECT id, name, subs, personal, hidden, days_off FROM labels ORDER BY sort, name COLLATE NOCASE", |r| {
                let subs: String = r.get(2)?;
                Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?,
                           "subs": subs.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>(), "personal": r.get::<_, bool>(3)?, "hidden": r.get::<_, bool>(4)?, "days_off": r.get::<_, bool>(5)? }))
            })?;

            // Ognuno vede i propri gruppi e i compagni che ne fanno parte. L'admin vede tutti i gruppi
            // e il rappresentante anche quelli interni alla sua classe, per gestirli. L'admin non compare mai tra i membri.
            let managed = if common::require_manager(&user).is_ok() { Some(common::managed_groups(c, &user)?) } else { None };
            let mut stmt = c.prepare(
                "SELECT g.id, g.name, g.kind, g.parent_id,
                        EXISTS (SELECT 1 FROM group_members m WHERE m.group_id = g.id AND m.user_id = ?1),
                        g.created_at, g.expires_at, g.leader_id, g.activity
                   FROM groups g ORDER BY g.kind, g.expires_at IS NOT NULL, g.activity COLLATE NOCASE, g.name COLLATE NOCASE",
            )?;
            type Group = (String, String, String, Option<String>, bool, i64, Option<i64>, Option<String>, Option<String>);
            let found: Vec<Group> = stmt
                .query_map(params![user.id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?))
                })?
                .collect::<Result<_, _>>()?;
            let mut groups = vec![];
            let mut members = c.prepare(
                "SELECT u.id, u.display_name, u.role, a.updated_at FROM group_members m JOIN users u ON u.id = m.user_id
                   LEFT JOIN avatars a ON a.user_id = u.id
                  WHERE m.group_id = ?1 AND u.disabled = 0 AND u.pending = 0 AND u.role <> 'admin' ORDER BY u.display_name COLLATE NOCASE",
            )?;
            let mut pending = 0;
            for (id, name, kind, parent_id, mine, created_at, expires_at, leader_id, activity) in found {
                // I gruppi di lavoro li vedono i membri e i rappresentanti della classe: non l'admin.
                let mut state = Value::Null;
                let manage = expires_at.is_none() && managed.as_ref().is_some_and(|set| common::manages(set, &id));
                if let Some(end) = expires_at {
                    let representative = match &parent_id {
                        Some(class) => work::represents(c, &user, class)?,
                        None => false,
                    };
                    if user.role == "admin" || (!mine && !representative) || work::deletion_time(end) <= now() {
                        continue;
                    }
                    let leads = mine && leader_id.as_deref() == Some(user.id.as_str());
                    state = json!({
                        "activity": activity, "leader_id": leader_id, "created_at": created_at, "expires_at": end,
                        "max_expires_at": work::max_expiry(created_at), "deletes_at": work::deletion_time(end),
                        "closed": end <= now(), "representative": representative, "can_manage": representative || leads,
                    });
                } else if !mine && !manage {
                    continue;
                }
                if manage {
                    pending += c.query_row("SELECT COUNT(*) FROM users WHERE pending = 1 AND pending_group_id = ?1", params![id], |r| r.get::<_, i64>(0))?;
                }
                let list: Vec<Value> = members
                    .query_map(params![id], |r| {
                        Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "role": r.get::<_, String>(2)?, "photo": r.get::<_, Option<i64>>(3)? }))
                    })?
                    .collect::<Result<_, _>>()?;
                groups.push(json!({ "id": id, "name": name, "kind": kind, "parent_id": parent_id, "mine": mine, "manage": manage, "work": state, "members": list }));
            }

            let mut settings = Map::new();
            for key in SETTINGS {
                let v: Option<String> = c.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional()?;
                settings.insert(key.into(), json!(v.unwrap_or_default()));
            }
            let mut plugins = Map::new();
            for p in PLUGINS {
                plugins.insert(p.into(), json!({ "user": plugin_enabled(c, p, "user", &user.id)?, "instance": plugin_enabled(c, p, "instance", "")? }));
            }
            Ok(json!({ "tags": tags, "labels": labels, "groups": groups, "settings": settings, "plugins": plugins, "pending": pending }))
        })
        .await?;
    Ok(Json(res))
}

#[derive(Deserialize)]
struct TagReq {
    name: String,
    color: String,
}

async fn create_tag(State(st): State<AppState>, user: AuthUser, Json(req): Json<TagReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let name = common::required_text(&req.name, 40, "il nome della materia deve avere da 1 a 40 caratteri")?;
    if crate::themes::contrast(&req.color, "#000000").is_none() {
        return Err(ApiError::BadRequest("il colore deve essere #RRGGBB"));
    }
    let id = auth::random_hex(16);
    let tid = id.clone();
    st.db
        .run(move |c| {
            if common::exists(c, "SELECT 1 FROM tags WHERE name = ?1", &name)? {
                return Err(ApiError::Conflict("esiste gia' una materia con questo nome"));
            }
            c.execute("INSERT INTO tags (id, name, color, sort) VALUES (?1, ?2, ?3, 50)", params![tid, name, req.color])?;
            common::log_change(c, "tag", &tid, "upsert", None, None, 1)
        })
        .await?;
    Ok(Json(json!({ "id": id })))
}

#[derive(Deserialize)]
struct LabelReq {
    name: String,
    /// Giorni interi in cui non si mettono verifiche. Se manca, resta com'e'.
    days_off: Option<bool>,
}

async fn create_label(State(st): State<AppState>, user: AuthUser, Json(req): Json<LabelReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let name = common::required_text(&req.name, 40, "il nome del tipo deve avere da 1 a 40 caratteri")?;
    let id = auth::random_hex(16);
    let lid = id.clone();
    st.db
        .run(move |c| {
            if common::exists(c, "SELECT 1 FROM labels WHERE name = ?1", &name)? {
                return Err(ApiError::Conflict("esiste gia' un tipo con questo nome"));
            }
            c.execute("INSERT INTO labels (id, name, sort, days_off) VALUES (?1, ?2, 50, ?3)", params![lid, name, req.days_off.unwrap_or(false)])?;
            common::log_change(c, "label", &lid, "upsert", None, None, 1)
        })
        .await?;
    Ok(Json(json!({ "id": id })))
}

async fn update_tag(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<TagReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let name = common::required_text(&req.name, 40, "il nome della materia deve avere da 1 a 40 caratteri")?;
    if crate::themes::contrast(&req.color, "#000000").is_none() {
        return Err(ApiError::BadRequest("il colore deve essere #RRGGBB"));
    }
    st.db
        .run(move |c| {
            if c.prepare("SELECT 1 FROM tags WHERE name = ?1 AND id <> ?2")?.exists(params![name, id])? {
                return Err(ApiError::Conflict("esiste gia' una materia con questo nome"));
            }
            if c.execute("UPDATE tags SET name = ?2, color = ?3 WHERE id = ?1", params![id, name, req.color])? == 0 {
                return Err(ApiError::NotFound);
            }
            common::log_change(c, "tag", &id, "upsert", None, None, 1)
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Gli eventi restano, senza materia. Anche le proposte in attesa la perdono, per poterle ancora approvare.
async fn delete_tag(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE proposals SET data = json_set(data, '$.tag_id', NULL) WHERE status = 'pending' AND json_extract(data, '$.tag_id') = ?1",
                params![id],
            )?;
            if tx.execute("DELETE FROM tags WHERE id = ?1", params![id])? == 0 {
                return Err(ApiError::NotFound);
            }
            common::log_change(&tx, "tag", &id, "delete", None, None, 1)?;
            common::audit(&tx, &user.id, "tag_deleted", Some(&id))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn update_label(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<LabelReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let name = common::required_text(&req.name, 40, "il nome del tipo deve avere da 1 a 40 caratteri")?;
    st.db
        .run(move |c| {
            if c.prepare("SELECT 1 FROM labels WHERE name = ?1 AND id <> ?2")?.exists(params![name, id])? {
                return Err(ApiError::Conflict("esiste gia' un tipo con questo nome"));
            }
            if c.execute("UPDATE labels SET name = ?2, days_off = coalesce(?3, days_off) WHERE id = ?1 AND hidden = 0", params![id, name, req.days_off])? == 0 {
                return Err(ApiError::NotFound);
            }
            common::log_change(c, "label", &id, "upsert", None, None, 1)
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Come per le materie: gli eventi restano, senza tipo e senza la sua modalita'.
async fn delete_label(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            if !common::exists(&tx, "SELECT 1 FROM labels WHERE id = ?1 AND hidden = 0", &id)? {
                return Err(ApiError::NotFound);
            }
            tx.execute(
                "UPDATE proposals SET data = json_set(data, '$.label_id', NULL, '$.sub_kind', NULL)
                  WHERE status = 'pending' AND json_extract(data, '$.label_id') = ?1",
                params![id],
            )?;
            tx.execute("UPDATE events SET sub_kind = NULL WHERE label_id = ?1", params![id])?;
            tx.execute("DELETE FROM labels WHERE id = ?1", params![id])?;
            common::log_change(&tx, "label", &id, "delete", None, None, 1)?;
            common::audit(&tx, &user.id, "label_deleted", Some(&id))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SettingsReq {
    instance_name: Option<String>,
    public_url: Option<String>,
    school_year: Option<String>,
    timezone: Option<String>,
}

/// Dati dell'istanza mostrati nell'interfaccia. Le impostazioni di sicurezza restano in config.toml.
async fn save_settings(State(st): State<AppState>, user: AuthUser, Json(req): Json<SettingsReq>) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    let mut values = vec![];
    for (key, value) in [
        ("instance_name", req.instance_name),
        ("public_url", req.public_url),
        ("school_year", req.school_year),
        ("timezone", req.timezone),
    ] {
        if let Some(v) = value {
            let v = common::optional_text(Some(v), 200, "valore troppo lungo")?.unwrap_or_default();
            if key == "public_url" && !v.is_empty() && !(v.starts_with("https://") || v.starts_with("http://")) {
                return Err(ApiError::BadRequest("l'indirizzo pubblico deve iniziare con https://"));
            }
            values.push((key, v));
        }
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            for (k, v) in values {
                tx.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v],
                )?;
            }
            common::audit(&tx, &user.id, "settings_changed", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct PluginReq {
    scope: String,
    enabled: bool,
}

async fn save_plugin(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<PluginReq>) -> Result<Json<Value>, ApiError> {
    if !PLUGINS.contains(&id.as_str()) {
        return Err(ApiError::NotFound);
    }
    let owner = match req.scope.as_str() {
        "user" => user.id.clone(),
        "instance" => {
            common::require_manager(&user)?;
            String::new()
        }
        _ => return Err(ApiError::BadRequest("ambito non valido")),
    };
    st.db
        .run(move |c| {
            c.execute(
                "INSERT INTO plugin_state (plugin_id, scope, user_id, enabled) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(plugin_id, scope, user_id) DO UPDATE SET enabled = excluded.enabled",
                params![id, req.scope, owner, req.enabled],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn me(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    let uid = user.id.clone();
    type Own = (Option<String>, Option<String>, Option<String>, Option<String>, Option<i64>, i64, bool, Option<String>);
    let (profile, first, last, rename, photo, sessions, recovery, settings): Own = st
        .db
        .run(move |c| {
            let sessions: i64 = c.query_row("SELECT COUNT(*) FROM sessions WHERE user_id = ?1 AND expires_at > ?2", params![uid, now()], |r| r.get(0))?;
            Ok(c.query_row(
                "SELECT profile_blob, first_name, last_name, rename_request, (SELECT updated_at FROM avatars WHERE user_id = ?1), recovery_proof IS NOT NULL AND recovery_wrapped_key IS NOT NULL, settings FROM users WHERE id = ?1",
                params![uid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, sessions, r.get(5)?, r.get(6)?)),
            )?)
        })
        .await?;
    Ok(Json(json!({
        "id": user.id, "username": user.username, "display_name": user.display_name, "role": user.role,
        "first_name": first, "last_name": last, "photo": photo,
        "rename_request": rename.and_then(|r| serde_json::from_str::<Value>(&r).ok()),
        "profile_blob": profile, "sessions": sessions, "recovery_ready": recovery,
        "settings": settings.and_then(|s| serde_json::from_str::<Value>(&s).ok()).unwrap_or_else(|| json!({})),
    })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MeReq {
    /// Nome e cognome si cambiano insieme: sono anche cio' con cui si entra.
    first_name: Option<String>,
    last_name: Option<String>,
    /// Dati del profilo cifrati sul dispositivo.
    profile_blob: Option<String>,
}

async fn update_me(State(st): State<AppState>, user: AuthUser, Json(req): Json<MeReq>) -> Result<Json<Value>, ApiError> {
    let name = match (&req.first_name, &req.last_name) {
        (None, None) => None,
        (Some(first), Some(last)) => {
            let (first, last) = (auth::clean_name(first)?, auth::clean_name(last)?);
            let full = format!("{first} {last}");
            Some((auth::name_key(&full), full, first, last))
        }
        _ => return Err(ApiError::BadRequest("servono sia il nome sia il cognome")),
    };
    if req.profile_blob.as_deref().is_some_and(|b| !auth::valid_b64(b, None, MAX_PROFILE_CHARS)) {
        return Err(ApiError::BadRequest("profilo cifrato non valido"));
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            if let Some((key, full, first, last)) = &name {
                // Il nome lo cambia chi gestisce la classe. Da soli solo se manca (account vecchi), se e' stato chiesto un cambio, o se si e' admin.
                let (open, same): (bool, bool) = tx.query_row(
                    "SELECT rename_request IS NOT NULL OR first_name IS NULL OR role = 'admin', first_name = ?2 AND last_name = ?3 FROM users WHERE id = ?1",
                    params![user.id, first, last],
                    |r| Ok((r.get(0)?, r.get::<_, Option<bool>>(1)?.unwrap_or(false))),
                )?;
                if same && !tx.query_row("SELECT rename_request IS NOT NULL FROM users WHERE id = ?1", params![user.id], |r| r.get::<_, bool>(0))? {
                    // Stesso nome di prima: niente da cambiare.
                } else if !open {
                    return Err(ApiError::Forbidden("il nome lo cambia un rappresentante: chiedilo a lui"));
                }
                if tx.prepare("SELECT 1 FROM users WHERE username = ?1 AND id <> ?2")?.exists(params![key, user.id])? {
                    return Err(ApiError::Conflict(NAME_TAKEN));
                }
                // Se e' stato chiesto un nome diverso, rimettere lo stesso non basta.
                let asked: bool = tx.query_row("SELECT rename_request IS NOT NULL FROM users WHERE id = ?1", params![user.id], |r| r.get(0))?;
                if asked && *key == user.username {
                    return Err(ApiError::BadRequest("scegli un nome diverso da quello di prima"));
                }
                tx.execute(
                    "UPDATE users SET username = ?2, display_name = ?3, first_name = ?4, last_name = ?5, rename_request = NULL WHERE id = ?1",
                    params![user.id, key, full, first, last],
                )?;
            }
            tx.execute(
                "UPDATE users SET profile_blob = coalesce(?2, profile_blob), updated_at = ?3 WHERE id = ?1",
                params![user.id, req.profile_blob, now()],
            )?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Stato reale della sicurezza, letto dalla configurazione: l'interfaccia lo mostra senza inventarlo.
async fn admin_status(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    let s = &st.cfg.security;
    Ok(Json(json!({
        "encrypted_at_rest": cfg!(feature = "sqlcipher"),
        "login_attempts_per_minute": s.login_attempts_per_minute_user,
        "remote_setup_blocked": !s.allow_remote_setup && !s.client_ip_header.is_empty(),
        "origin_pinned": st.cfg.server.public_url.is_some(),
    })))
}
