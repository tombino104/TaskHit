//! Scaricare solo cio' che e' cambiato.
//!
//! Il dispositivo manda nell'intestazione `x-versione` il segno di quello che ha gia'. Se la risposta
//! sarebbe identica si risponde 204, senza corpo. Per gli eventi, che sono tanti, il server ricorda
//! anche com'erano fatte le ultime liste date a ciascuno e manda solo le differenze.
//! Il segno e' calcolato sulla risposta vera: vale per qualunque motivo la faccia cambiare.

use crate::error::ApiError;
use axum::{
    Json,
    body::{Body, to_bytes},
    extract::Request,
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
};

pub const HEADER: HeaderName = HeaderName::from_static("x-versione");
/// Liste ricordate per persona: all'incirca una per dispositivo in uso.
const PER_USER: usize = 8;

fn digest(bytes: &[u8]) -> String {
    hex::encode(&Sha256::digest(bytes)[..16])
}

fn asked(headers: &HeaderMap) -> Option<String> {
    headers.get(HEADER).map(|v| v.to_str().unwrap_or("").to_owned())
}

fn marked(mut res: Response, version: &str) -> Response {
    if let Ok(v) = HeaderValue::from_str(version) {
        res.headers_mut().insert(HEADER, v);
    }
    res
}

fn unchanged(version: &str) -> Response {
    marked(StatusCode::NO_CONTENT.into_response(), version)
}

/// Per le letture che chiedono la versione: la stessa risposta di prima non si rimanda.
pub async fn only_if_changed(req: Request, next: Next) -> Response {
    let had = asked(req.headers()).filter(|_| req.method() == Method::GET);
    let res = next.run(req).await;
    let Some(had) = had else { return res };
    let json_body = res.headers().get(header::CONTENT_TYPE).is_some_and(|v| v.as_bytes().starts_with(b"application/json"));
    // Chi ha gia' messo la versione (gli eventi) ha fatto da se'.
    if res.status() != StatusCode::OK || !json_body || res.headers().contains_key(HEADER) {
        return res;
    }
    let (mut parts, body) = res.into_parts();
    let Ok(bytes) = to_bytes(body, usize::MAX).await else { return ApiError::Internal("risposta illeggibile".into()).into_response() };
    let version = digest(&bytes);
    if version == had {
        return unchanged(&version);
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    marked(Response::from_parts(parts, Body::from(bytes)), &version)
}

/// id dell'evento -> segno del suo contenuto.
type Marks = Arc<HashMap<String, String>>;

/// Le ultime liste di eventi date a ciascuno. Stanno in memoria: dopo un riavvio la prima volta si
/// rimanda tutto.
#[derive(Default)]
pub struct Snapshots(Mutex<HashMap<String, VecDeque<(String, Marks)>>>);

impl Snapshots {
    /// La risposta con gli eventi: tutta, solo le differenze, oppure niente.
    pub fn events(&self, user: &str, headers: &HeaderMap, events: Vec<Value>) -> Response {
        let Some(had) = asked(headers) else { return Json(json!({ "events": events })).into_response() };
        let mut all = String::new();
        let marks: Vec<(String, String)> = events
            .iter()
            .map(|e| {
                let id = e["id"].as_str().unwrap_or("").to_owned();
                let mark = digest(e.to_string().as_bytes());
                all.push_str(&id);
                all.push_str(&mark);
                (id, mark)
            })
            .collect();
        let version = digest(all.as_bytes());
        let now: Marks = Arc::new(marks.iter().cloned().collect());
        let before = self.remember(user, &had, &version, now.clone());
        if version == had {
            return unchanged(&version);
        }
        let body = match before {
            Some(before) => {
                let changed: Vec<Value> = events.into_iter().zip(&marks).filter(|(_, (id, mark))| before.get(id) != Some(mark)).map(|(e, _)| e).collect();
                let removed: Vec<&String> = before.keys().filter(|id| !now.contains_key(*id)).collect();
                json!({ "changed": changed, "removed": removed })
            }
            None => json!({ "events": events }),
        };
        marked(Json(body).into_response(), &version)
    }

    /// Mette in testa la lista di adesso e restituisce quella che il dispositivo dice di avere.
    fn remember(&self, user: &str, had: &str, version: &str, marks: Marks) -> Option<Marks> {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let list = all.entry(user.to_owned()).or_default();
        let before = list.iter().find(|(v, _)| v == had).map(|(_, m)| m.clone());
        list.retain(|(v, _)| v != version);
        list.push_front((version.to_owned(), marks));
        list.truncate(PER_USER);
        before
    }
}
