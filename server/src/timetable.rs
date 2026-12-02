//! Orario scolastico: una tabella di ore per giorni, che i rappresentanti compilano e tutta la classe legge.

use crate::{
    auth::AuthUser,
    common::{self, now},
    error::ApiError,
    state::AppState,
};
use axum::{
    Json, Router,
    extract::State,
    routing::get,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Da lunedi' a sabato.
const DAYS: usize = 6;
const MAX_ROWS: usize = 14;
const MAX_LABEL: usize = 20;
const MAX_CELL: usize = 60;

pub fn routes() -> Router<AppState> {
    Router::new().route("/timetable", get(read).put(save))
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Row {
    /// L'ora come si legge a sinistra ("1a", "8:00-9:00").
    label: String,
    /// Quando comincia e finisce ("8:00 - 9:05"); puo' mancare.
    #[serde(default)]
    time: String,
    /// Una materia per giorno, da lunedi'; vuota se non c'e' lezione.
    cells: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveReq {
    rows: Vec<Row>,
}

/// Toglie gli spazi in eccesso e scarta quello che non e' un orario sensato; le righe in fondo del tutto vuote spariscono.
fn clean(rows: Vec<Row>) -> Result<Vec<Row>, ApiError> {
    if rows.len() > MAX_ROWS {
        return Err(ApiError::BadRequest("l'orario ha al massimo 14 ore"));
    }
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if row.cells.len() != DAYS {
            return Err(ApiError::BadRequest("ogni ora ha sei giorni, da lunedì a sabato"));
        }
        let label = row.label.trim().to_owned();
        let time = row.time.trim().to_owned();
        let cells: Vec<String> = row.cells.iter().map(|c| c.trim().to_owned()).collect();
        if label.chars().count() > MAX_LABEL || time.chars().count() > MAX_LABEL || cells.iter().any(|c| c.chars().count() > MAX_CELL) {
            return Err(ApiError::BadRequest("testo troppo lungo nell'orario"));
        }
        if label.chars().chain(time.chars()).chain(cells.iter().flat_map(|c| c.chars())).any(char::is_control) {
            return Err(ApiError::BadRequest("caratteri non validi nell'orario"));
        }
        out.push(Row { label, time, cells });
    }
    while out.last().is_some_and(|r| r.label.is_empty() && r.time.is_empty() && r.cells.iter().all(String::is_empty)) {
        out.pop();
    }
    Ok(out)
}

async fn read(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    let found = st
        .db
        .run(|c| {
            Ok(c.query_row("SELECT data, updated_at FROM timetable WHERE id = 1", [], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
                .optional()?)
        })
        .await?;
    let (rows, at) = match found {
        Some((data, at)) => (serde_json::from_str::<Vec<Row>>(&data).unwrap_or_default(), Some(at)),
        None => (vec![], None),
    };
    Ok(Json(json!({ "rows": rows, "updated_at": at, "can_edit": user.role == "rappresentante" })))
}

async fn save(State(st): State<AppState>, user: AuthUser, Json(req): Json<SaveReq>) -> Result<Json<Value>, ApiError> {
    common::require_representative(&user)?;
    if !st.limiter.hit(&format!("timetable:{}", user.id), 60, 3600) {
        return Err(ApiError::TooManyRequests);
    }
    let rows = clean(req.rows)?;
    let data = serde_json::to_string(&rows).map_err(|_| ApiError::BadRequest("orario non valido"))?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            tx.execute(
                "INSERT INTO timetable (id, data, updated_at, updated_by) VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at, updated_by = excluded.updated_by",
                params![data, now(), user.id],
            )?;
            common::audit(&tx, &user.id, "timetable_saved", None)?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(label: &str, cells: [&str; 6]) -> Row {
        Row { label: label.into(), time: String::new(), cells: cells.iter().map(|c| (*c).into()).collect() }
    }

    #[test]
    fn trims_and_drops_empty_rows_at_the_end() {
        let out = clean(vec![row(" 1a ", [" Italiano ", "", "", "", "", ""]), row("", ["", "", "", "", "", ""])]).unwrap();
        assert_eq!(out, vec![row("1a", ["Italiano", "", "", "", "", ""])]);
    }

    #[test]
    fn keeps_the_time_and_accepts_old_rows_without_it() {
        let mut r = row("1a", ["", "", "", "", "", ""]);
        r.time = " 8:00 - 9:05 ".into();
        assert_eq!(clean(vec![r]).unwrap()[0].time, "8:00 - 9:05");
        let old: Row = serde_json::from_str(r#"{"label":"1a","cells":["","","","","",""]}"#).unwrap();
        assert_eq!(old.time, "");
        let mut long = row("1a", ["", "", "", "", "", ""]);
        long.time = "x".repeat(21);
        assert!(clean(vec![long]).is_err());
    }

    #[test]
    fn rejects_wrong_shapes() {
        assert!(clean(vec![Row { label: "1a".into(), time: String::new(), cells: vec!["x".into()] }]).is_err());
        assert!(clean(vec![row(&"x".repeat(21), ["", "", "", "", "", ""])]).is_err());
        assert!(clean(vec![row("1a", ["a\u{0}", "", "", "", "", ""])]).is_err());
        assert!(clean((0..15).map(|_| row("x", ["", "", "", "", "", ""])).collect()).is_err());
    }
}
