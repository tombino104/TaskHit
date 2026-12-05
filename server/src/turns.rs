//! Interrogazioni a turno. Un rappresentante apre un giro con una o piu' date; ognuna e' un evento
//! pubblico con un numero di posti. I compagni si prenotano, e vale chi arriva prima.

use crate::{
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    events::{self, Data},
    plugins,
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
use std::collections::HashMap;

const MAX_DATES: usize = 12;
const MAX_SEATS: i64 = 40;
/// Prenotazioni e rinunce che una persona puo' fare in un'ora.
const MAX_PER_HOUR: u32 = 120;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/turns", post(create))
        .route("/turns/events/{id}/book", post(book))
        .route("/turns/events/{id}/leave", post(leave))
        .route("/turns/events/{id}/assign", post(assign))
        .route("/turns/{id}/draw", post(draw))
}

const OFF: &str = "le interrogazioni a turno non sono attive per questa classe";
const NOT_ALLOWED: &str = "solo i rappresentanti del gruppo possono gestire i turni";
const CLOSED: &str = "le prenotazioni sono chiuse";
const FULL: &str = "i posti per questa data sono finiti";

fn may_manage(c: &Connection, u: &AuthUser, group_id: &str) -> Result<bool, ApiError> {
    Ok(u.role == "rappresentante" && common::can_access_group(c, u, group_id)? && !work::is_work_group(c, group_id)?)
}

struct Slot {
    round: String,
    group: String,
    seats: i64,
    closes_at: Option<i64>,
    starts_at: i64,
}

/// La data di un giro, se chi chiede la vede e i turni sono attivi.
fn slot(c: &Connection, u: &AuthUser, event_id: &str) -> Result<Slot, ApiError> {
    let found = c
        .query_row(
            "SELECT s.round_id, e.group_id, s.seats, r.closes_at, e.starts_at FROM turn_slots s
               JOIN turn_rounds r ON r.id = s.round_id JOIN events e ON e.id = s.event_id
              WHERE s.event_id = ?1 AND e.deleted_at IS NULL AND e.publish_at IS NULL",
            params![event_id],
            |r| Ok(Slot { round: r.get(0)?, group: r.get(1)?, seats: r.get(2)?, closes_at: r.get(3)?, starts_at: r.get(4)? }),
        )
        .optional()?
        .ok_or(ApiError::NotFound)?;
    if !common::can_access_group(c, u, &found.group)? {
        return Err(ApiError::NotFound);
    }
    if !plugins::active_for(c, plugins::TURNS, &found.group)? {
        return Err(ApiError::Forbidden(OFF));
    }
    Ok(found)
}

fn open(s: &Slot, at: i64) -> bool {
    s.starts_at > at && s.closes_at.is_none_or(|end| end > at)
}

/// Chi e' prenotato in una data e fa ancora parte del gruppo.
fn booked(c: &Connection, event_id: &str) -> Result<Vec<Value>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT u.id, u.display_name, a.updated_at FROM turn_bookings b
           JOIN users u ON u.id = b.user_id
           JOIN events e ON e.id = b.event_id
           JOIN group_members m ON m.group_id = e.group_id AND m.user_id = u.id
           LEFT JOIN avatars a ON a.user_id = u.id
          WHERE b.event_id = ?1 AND u.disabled = 0 AND u.pending = 0
          ORDER BY b.at, b.rowid",
    )?;
    let found = stmt.query_map(params![event_id], |r| {
        Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "photo": r.get::<_, Option<i64>>(2)? }))
    })?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// I compagni del gruppo che in questo giro non hanno ancora una data.
fn missing(c: &Connection, round: &str, group: &str) -> Result<Vec<(String, String)>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT u.id, u.display_name FROM group_members m JOIN users u ON u.id = m.user_id
          WHERE m.group_id = ?2 AND u.disabled = 0 AND u.pending = 0 AND u.role <> 'admin'
            AND NOT EXISTS (SELECT 1 FROM turn_bookings b WHERE b.round_id = ?1 AND b.user_id = u.id)
          ORDER BY u.display_name COLLATE NOCASE",
    )?;
    let found = stmt.query_map(params![round, group], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// Aggiunge a ogni evento di un giro il blocco `turns`, se i turni sono attivi per il suo gruppo.
pub fn attach(c: &Connection, u: &AuthUser, list: &mut [Value]) -> Result<(), ApiError> {
    type Row = (String, String, i64, String, Option<i64>, i64);
    let rows: Vec<Row> = c
        .prepare(
            "SELECT s.event_id, s.round_id, s.seats, e.group_id, r.closes_at, e.starts_at FROM turn_slots s
               JOIN turn_rounds r ON r.id = s.round_id JOIN events e ON e.id = s.event_id
               JOIN group_members m ON m.group_id = e.group_id AND m.user_id = ?1
              WHERE e.deleted_at IS NULL AND e.publish_at IS NULL
              ORDER BY e.starts_at, s.rowid",
        )?
        .query_map(params![u.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<_, _>>()?;
    let mut active: HashMap<String, bool> = HashMap::new();
    let mut names: HashMap<String, Vec<Value>> = HashMap::new();
    for (event, _, _, group, _, _) in &rows {
        if !active.contains_key(group) {
            active.insert(group.clone(), plugins::active_for(c, plugins::TURNS, group)?);
        }
        names.insert(event.clone(), booked(c, event)?);
    }
    let mut blocks: HashMap<&str, Value> = HashMap::new();
    for (event, round, seats, group, closes_at, _) in &rows {
        if !active[group] {
            continue;
        }
        let dates: Vec<Value> = rows
            .iter()
            .filter(|r| r.1 == *round)
            .map(|r| json!({ "event_id": r.0, "starts_at": r.5, "seats": r.2, "taken": names[&r.0].len() }))
            .collect();
        let mine: Option<String> = c
            .query_row("SELECT event_id FROM turn_bookings WHERE round_id = ?1 AND user_id = ?2", params![round, u.id], |r| r.get(0))
            .optional()?;
        let manage = may_manage(c, u, group)?;
        let left: Vec<Value> = if manage { missing(c, round, group)?.into_iter().map(|(id, name)| json!({ "id": id, "name": name })).collect() } else { vec![] };
        blocks.insert(event, json!({ "round_id": round, "seats": seats, "closes_at": closes_at, "booked": names[event], "mine": mine, "dates": dates, "can_manage": manage, "missing": left }));
    }
    for item in list {
        if let Some(block) = item["id"].as_str().and_then(|id| blocks.remove(id)) {
            item["turns"] = block;
        }
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DateReq {
    starts_at: i64,
    seats: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateReq {
    group_id: String,
    title: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    tag_id: Option<String>,
    #[serde(default)]
    label_id: Option<String>,
    #[serde(default)]
    closes_at: Option<i64>,
    dates: Vec<DateReq>,
}

async fn create(State(st): State<AppState>, user: AuthUser, Json(mut req): Json<CreateReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let at = now();
    if req.dates.is_empty() || req.dates.len() > MAX_DATES {
        return Err(ApiError::BadRequest("i turni hanno da 1 a 12 date"));
    }
    req.dates.sort_by_key(|d| d.starts_at);
    if req.dates.windows(2).any(|w| w[0].starts_at == w[1].starts_at) {
        return Err(ApiError::BadRequest("due date uguali"));
    }
    if req.dates.iter().any(|d| !(1..=MAX_SEATS).contains(&d.seats)) {
        return Err(ApiError::BadRequest("i posti per data vanno da 1 a 40"));
    }
    if req.dates[0].starts_at <= at || req.closes_at.is_some_and(|end| end <= at) {
        return Err(ApiError::BadRequest("date e chiusura devono essere nel futuro"));
    }
    let ids = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            if !may_manage(&tx, &user, &req.group_id)? {
                return Err(ApiError::Forbidden(NOT_ALLOWED));
            }
            if !plugins::active_for(&tx, plugins::TURNS, &req.group_id)? {
                return Err(ApiError::Forbidden(OFF));
            }
            let round = auth::random_hex(16);
            tx.execute("INSERT INTO turn_rounds (id, group_id, closes_at, created_at) VALUES (?1, ?2, ?3, ?4)", params![round, req.group_id, req.closes_at, at])?;
            let mut ids = vec![];
            let mut first = None;
            for date in &req.dates {
                let data = events::clean(&tx, Data {
                    group_id: req.group_id.clone(),
                    title: req.title.clone(),
                    description: req.description.clone(),
                    tag_id: req.tag_id.clone(),
                    label_id: req.label_id.clone(),
                    sub_kind: None,
                    subject_id: None,
                    starts_at: date.starts_at,
                    ends_at: None,
                    // Il promemoria del giorno prima arriva solo a chi si e' prenotato.
                    alerts: vec!["g1".into()],
                    links: vec![],
                })?;
                let id = auth::random_hex(16);
                events::insert_silent(&tx, &id, &data, &user.id)?;
                tx.execute("INSERT INTO turn_slots (event_id, round_id, seats) VALUES (?1, ?2, ?3)", params![id, round, date.seats])?;
                first.get_or_insert((id.clone(), data));
                ids.push(id);
            }
            // Un giro e' una notizia sola, non una per data.
            if let Some((id, data)) = first {
                let payload = json!({ "event": events::snapshot(&data), "changes": null, "approver": null, "turns": ids.len() }).to_string();
                tx.execute(
                    "INSERT INTO inbox (id, user_id, kind, event_id, actor_id, diff, created_at)
                     SELECT lower(hex(randomblob(16))), u.id, 'added', ?1, ?2, ?3, ?4 FROM users u
                       JOIN group_members m ON m.user_id = u.id
                      WHERE m.group_id = ?5 AND u.disabled = 0 AND u.pending = 0 AND u.id <> ?2",
                    params![id, user.id, payload, at, req.group_id],
                )?;
            }
            common::audit(&tx, &user.id, "turns_created", Some(&round))?;
            tx.commit()?;
            Ok(ids)
        })
        .await?;
    Ok(Json(json!({ "event_ids": ids })))
}

/// Mette una persona in una data, togliendola dalle altre dello stesso giro.
fn put_in(c: &Connection, round: &str, user: &str, event: &str) -> Result<(), ApiError> {
    c.execute(
        "INSERT INTO turn_bookings (round_id, user_id, event_id, at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(round_id, user_id) DO UPDATE SET event_id = excluded.event_id, at = excluded.at WHERE event_id <> excluded.event_id",
        params![round, user, event, now()],
    )?;
    Ok(())
}

async fn book(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !st.limiter.hit(&format!("turns:{}", user.id), MAX_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let s = slot(&tx, &user, &id)?;
            if !open(&s, now()) {
                return Err(ApiError::Conflict(CLOSED));
            }
            let names = booked(&tx, &id)?;
            if !names.iter().any(|p| p["id"] == user.id.as_str()) {
                if names.len() as i64 >= s.seats {
                    return Err(ApiError::Conflict(FULL));
                }
                put_in(&tx, &s.round, &user.id, &id)?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn leave(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !st.limiter.hit(&format!("turns:{}", user.id), MAX_PER_HOUR, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    st.db
        .run(move |c| {
            let s = slot(c, &user, &id)?;
            if !open(&s, now()) {
                return Err(ApiError::Conflict(CLOSED));
            }
            c.execute("DELETE FROM turn_bookings WHERE event_id = ?1 AND user_id = ?2", params![id, user.id])?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssignReq {
    user_id: String,
    assigned: bool,
}

/// Il rappresentante corregge i nomi: anche a prenotazioni chiuse e oltre i posti.
async fn assign(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<AssignReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let s = slot(&tx, &user, &id)?;
            if !may_manage(&tx, &user, &s.group)? {
                return Err(ApiError::Forbidden(NOT_ALLOWED));
            }
            if req.assigned {
                let member = tx
                    .prepare("SELECT 1 FROM group_members m JOIN users u ON u.id = m.user_id
                               WHERE m.group_id = ?1 AND u.id = ?2 AND u.role <> 'admin' AND u.disabled = 0 AND u.pending = 0")?
                    .exists(params![s.group, req.user_id])?;
                if !member {
                    return Err(ApiError::BadRequest("l'alunno scelto non fa parte del gruppo"));
                }
                put_in(&tx, &s.round, &req.user_id, &id)?;
            } else {
                tx.execute("DELETE FROM turn_bookings WHERE event_id = ?1 AND user_id = ?2", params![id, req.user_id])?;
            }
            common::audit(&tx, &user.id, "turns_assigned", Some(&s.round))?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

/// Chi non ha scelto finisce a sorte nei posti ancora liberi delle date che devono venire.
async fn draw(State(st): State<AppState>, user: AuthUser, Path(round): Path<String>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    let (drawn, left) = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            let group: String = tx
                .query_row("SELECT group_id FROM turn_rounds WHERE id = ?1", params![round], |r| r.get(0))
                .optional()?
                .ok_or(ApiError::NotFound)?;
            if !may_manage(&tx, &user, &group)? {
                return Err(ApiError::Forbidden(NOT_ALLOWED));
            }
            if !plugins::active_for(&tx, plugins::TURNS, &group)? {
                return Err(ApiError::Forbidden(OFF));
            }
            let dates: Vec<(String, i64)> = tx
                .prepare("SELECT s.event_id, s.seats FROM turn_slots s JOIN events e ON e.id = s.event_id
                           WHERE s.round_id = ?1 AND e.deleted_at IS NULL AND e.starts_at > ?2")?
                .query_map(params![round, now()], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<Result<_, _>>()?;
            let mut free = vec![];
            for (event, seats) in dates {
                for _ in booked(&tx, &event)?.len() as i64..seats {
                    free.push(event.clone());
                }
            }
            free.sort_by_cached_key(|_| auth::random_hex(8));
            let mut people = missing(&tx, &round, &group)?;
            people.sort_by_cached_key(|_| auth::random_hex(8));
            let drawn = people.len().min(free.len());
            for ((who, _), event) in people.iter().zip(&free) {
                put_in(&tx, &round, who, event)?;
            }
            common::audit(&tx, &user.id, "turns_drawn", Some(&round))?;
            tx.commit()?;
            Ok((drawn, people.len() - drawn))
        })
        .await?;
    Ok(Json(json!({ "drawn": drawn, "left": left })))
}
