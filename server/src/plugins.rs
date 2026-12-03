//! Plugin a tre livelli: l'admin decide quali sono a disposizione sul server, i rappresentanti
//! quali usa la loro classe, e ognuno puo' nascondere per se' solo quelli personali.

use crate::{
    auth::AuthUser,
    common,
    error::ApiError,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::put,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};

pub const TURNS: &'static str = "turni";

struct Plugin {
    id: &'static str,
    /// Se la classe lo ha acceso anche senza che nessuno abbia deciso.
    on_in_class: bool,
    /// Riguarda solo chi guarda: si puo' nascondere per se'.
    personal: bool,
}

const PLUGINS: [Plugin; 2] = [
    Plugin { id: "grafico", on_in_class: true, personal: true },
    Plugin { id: TURNS, on_in_class: false, personal: false },
];

pub fn routes() -> Router<AppState> {
    Router::new().route("/plugins/{id}", put(save))
}

fn state(c: &Connection, plugin: &str, scope: &str, owner: &str, otherwise: bool) -> Result<bool, ApiError> {
    Ok(c.query_row(
        "SELECT enabled FROM plugin_state WHERE plugin_id = ?1 AND scope = ?2 AND user_id = ?3",
        params![plugin, scope, owner],
        |r| r.get::<_, bool>(0),
    )
    .optional()?
    .unwrap_or(otherwise))
}

/// Se un gruppo puo' usare il plugin: disponibile sul server e acceso nella sua classe.
pub fn active_for(c: &Connection, plugin: &str, group_id: &str) -> Result<bool, ApiError> {
    let Some(p) = PLUGINS.iter().find(|p| p.id == plugin) else { return Ok(false) };
    let class: Option<String> = c
        .query_row("SELECT CASE WHEN kind = 'classe' THEN id ELSE parent_id END FROM groups WHERE id = ?1", params![group_id], |r| r.get(0))
        .optional()?
        .flatten();
    let Some(class) = class else { return Ok(false) };
    Ok(state(c, plugin, "instance", "", true)? && state(c, plugin, "class", &class, p.on_in_class)?)
}

/// Lo stato di ogni plugin per chi guarda; `classes` sono le sue classi che lo hanno acceso.
pub fn overview(c: &Connection, user: &AuthUser) -> Result<Map<String, Value>, ApiError> {
    let classes: Vec<String> = c
        .prepare("SELECT g.id FROM groups g JOIN group_members m ON m.group_id = g.id WHERE m.user_id = ?1 AND g.kind = 'classe'")?
        .query_map(params![user.id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut out = Map::new();
    for p in &PLUGINS {
        let mut on = vec![];
        for class in &classes {
            if state(c, p.id, "class", class, p.on_in_class)? {
                on.push(class.clone());
            }
        }
        out.insert(
            p.id.into(),
            json!({ "instance": state(c, p.id, "instance", "", true)?, "classes": on,
                    "user": !p.personal || state(c, p.id, "user", &user.id, true)? }),
        );
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveReq {
    scope: String,
    enabled: bool,
    /// Solo con scope "class".
    group_id: Option<String>,
}

async fn save(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<SaveReq>) -> Result<Json<Value>, ApiError> {
    let plugin = PLUGINS.iter().find(|p| p.id == id).ok_or(ApiError::NotFound)?;
    match req.scope.as_str() {
        "user" if !plugin.personal => return Err(ApiError::BadRequest("questo plugin riguarda tutta la classe: non si nasconde per sé")),
        "user" => {}
        "instance" => common::require_admin(&user)?,
        "class" => common::require_representative(&user)?,
        _ => return Err(ApiError::BadRequest("ambito non valido")),
    }
    st.db
        .run(move |c| {
            let owner = match req.scope.as_str() {
                "user" => user.id.clone(),
                "instance" => String::new(),
                _ => {
                    let class = req.group_id.clone().ok_or(ApiError::BadRequest("manca la classe"))?;
                    let mine = common::can_access_group(c, &user, &class)?
                        && common::exists(c, "SELECT 1 FROM groups WHERE id = ?1 AND kind = 'classe'", &class)?;
                    if !mine {
                        return Err(ApiError::Forbidden("si decide solo per la propria classe"));
                    }
                    if req.enabled && !state(c, &id, "instance", "", true)? {
                        return Err(ApiError::Conflict("l'amministratore non ha messo a disposizione questo plugin"));
                    }
                    class
                }
            };
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO plugin_state (plugin_id, scope, user_id, enabled) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(plugin_id, scope, user_id) DO UPDATE SET enabled = excluded.enabled",
                params![id, req.scope, owner, req.enabled],
            )?;
            if req.scope != "user" {
                common::audit(&tx, &user.id, "plugin_changed", Some(&format!("{id} {} {}", req.scope, req.enabled)))?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}
