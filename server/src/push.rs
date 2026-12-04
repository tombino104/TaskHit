//! Notifiche push (Web Push): iscrizioni, preferenze, promemoria e invio.
//!
//! Il contenuto e' cifrato per il singolo dispositivo (RFC 8291): il servizio di notifiche di
//! Google, Apple o Mozilla non lo legge. Il server si presenta con una chiave propria (VAPID, RFC 8292),
//! generata al primo uso e tenuta nel database, cosi' viaggia con i backup.
//! Degli eventi privati il server conosce solo l'ora del promemoria, mai il contenuto.

use crate::{
    announcements,
    auth::{self, AuthUser},
    common::{self, now},
    error::ApiError,
    state::AppState,
};
use aes_gcm::{Aes128Gcm, KeyInit, aead::Aead};
use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use chrono::{Datelike, Days, NaiveTime, TimeZone, Timelike};
use chrono_tz::Tz;
use hmac::{Hmac, Mac};
use p256::{
    PublicKey, SecretKey,
    ecdsa::{Signature, SigningKey, signature::Signer},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::Sha256;
use std::{collections::BTreeMap, time::Duration};

/// Solo i servizi di notifica dei browser: l'indirizzo lo manda il dispositivo, e senza un elenco
/// chiunque abbia un account potrebbe far chiamare al server indirizzi a piacere.
const SERVICES: [&str; 2] = ["fcm.googleapis.com", "android.googleapis.com"];
const SERVICE_DOMAINS: [&str; 3] = [".push.services.mozilla.com", ".push.apple.com", ".notify.windows.com"];
const MAX_SUBSCRIPTIONS: i64 = 10;
const MAX_REMINDERS: usize = 8;
/// Oltre questo ritardo una notizia o un promemoria non servono piu' (server spento, backup ripristinato).
const NEWS_LIFE: i64 = 86_400;
const REMINDER_LIFE: i64 = 6 * 3_600;
/// Piu' novita' di cosi' insieme (per esempio al mattino) diventano una notifica sola.
const MAX_SEPARATE: usize = 3;
/// «Non disturbare»: dalle 22 alle 7, ora dell'istanza.
const QUIET_FROM: u32 = 22;
const QUIET_TO: u32 = 7;
const PARALLEL: usize = 8;
/// Quante notifiche partono in un giro: il resto aspetta il successivo, dieci secondi dopo.
const PER_ROUND: i64 = 80;
/// Attese prima di riprovare una consegna non riuscita; finite queste, una volta l'ora fino alla scadenza.
const RETRY_AFTER: [i64; 3] = [60, 5 * 60, 15 * 60];
const SUBJECT: &'static str = "https://example.com/taskhit";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/push", get(status))
        .route("/push/subscription", put(subscribe))
        .route("/push/subscription/delete", post(unsubscribe))
        .route("/push/prefs", put(save_prefs))
        .route("/push/test", post(test))
        .route("/events/{id}/reminders", put(save_reminders))
}

// --- Cifratura e firma ------------------------------------------------------------------------

fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = <Hmac<Sha256> as hmac::KeyInit>::new_from_slice(key).expect("HMAC accetta ogni lunghezza");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

fn public_bytes(key: &SecretKey) -> Vec<u8> {
    key.public_key().to_sec1_bytes().to_vec()
}

fn random_secret() -> SecretKey {
    loop {
        let mut b = [0u8; 32];
        rand::fill(&mut b[..]);
        // Quasi ogni sequenza di 32 byte e' una chiave valida.
        if let Ok(k) = SecretKey::from_slice(&b) {
            return k;
        }
    }
}

/// Corpo `aes128gcm` di un messaggio Web Push (RFC 8291 e 8188), in un solo blocco.
fn encrypt_with(sender: &SecretKey, salt: &[u8; 16], receiver: &[u8], auth_secret: &[u8], text: &[u8]) -> Option<Vec<u8>> {
    let their = PublicKey::from_sec1_bytes(receiver).ok()?;
    let shared = p256::ecdh::diffie_hellman(sender.to_nonzero_scalar(), their.as_affine());
    let ours = public_bytes(sender);
    let first = hmac(auth_secret, &[shared.raw_secret_bytes().as_slice()]);
    let ikm = hmac(&first, &[b"WebPush: info\0", receiver, &ours, &[1]]);
    let prk = hmac(salt, &[&ikm]);
    let key = hmac(&prk, &[b"Content-Encoding: aes128gcm\0", &[1]]);
    let nonce = hmac(&prk, &[b"Content-Encoding: nonce\0", &[1]]);
    let cipher = Aes128Gcm::new_from_slice(&key[..16]).ok()?;
    let mut plain = text.to_vec();
    plain.push(2); // ultimo (e unico) blocco
    let sealed = cipher.encrypt(&<[u8; 12]>::try_from(&nonce[..12]).ok()?.into(), plain.as_slice()).ok()?;
    let mut out = salt.to_vec();
    out.extend_from_slice(&4096u32.to_be_bytes());
    out.push(ours.len() as u8);
    out.extend_from_slice(&ours);
    out.extend_from_slice(&sealed);
    Some(out)
}

/// La chiave del server, creata la prima volta che serve.
fn vapid_key(c: &Connection) -> Result<SecretKey, ApiError> {
    let fresh = B64.encode(random_secret().to_bytes());
    c.execute("INSERT OR IGNORE INTO settings (key, value) VALUES ('vapid_key', ?1)", params![fresh])?;
    let stored: String = c.query_row("SELECT value FROM settings WHERE key = 'vapid_key'", [], |r| r.get(0))?;
    B64.decode(stored)
        .ok()
        .and_then(|b| SecretKey::from_slice(&b).ok())
        .ok_or_else(|| ApiError::Internal("chiave delle notifiche non valida".into()))
}

/// Intestazione `Authorization` per un servizio: un gettone firmato che vale 12 ore (RFC 8292).
fn authorization(key: &SecretKey, endpoint: &str, subject: &str, at: i64) -> String {
    let origin = endpoint.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
    let head = B64.encode(r#"{"typ":"JWT","alg":"ES256"}"#);
    let claims = B64.encode(json!({ "aud": origin, "exp": at + 12 * 3_600, "sub": subject }).to_string());
    let signed = format!("{head}.{claims}");
    let signature: Signature = SigningKey::from(key).sign(signed.as_bytes());
    format!("vapid t={signed}.{}, k={}", B64.encode(signature.to_bytes()), B64.encode(public_bytes(key)))
}

// --- Invio -------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Target {
    pub id: String,
    pub endpoint: String,
    p256dh: String,
    auth: String,
    pub lang: String,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub title: String,
    pub body: String,
    /// Pagina da aprire toccando la notifica.
    pub url: String,
    /// Notifiche con la stessa etichetta si sostituiscono.
    pub tag: String,
    /// Suona anche di notte a chi ha chiesto di non essere disturbato.
    pub urgent: bool,
}

#[derive(Debug)]
pub struct Delivery {
    pub target: Target,
    pub message: Message,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Outcome {
    Sent,
    /// L'iscrizione non esiste piu': si cancella.
    Gone,
    /// Il servizio l'ha rifiutata: riprovare non servirebbe.
    Rejected,
    /// Il servizio non ha risposto o e' in difficolta': si riprova.
    Failed,
}

fn outcome_of(status: u16) -> Outcome {
    match status {
        200..=299 => Outcome::Sent,
        404 | 410 => Outcome::Gone,
        408 | 429 | 500..=599 => Outcome::Failed,
        _ => Outcome::Rejected,
    }
}

fn deliver(key: &SecretKey, subject: &str, d: &Delivery) -> Outcome {
    let (Ok(receiver), Ok(secret)) = (B64.decode(&d.target.p256dh), B64.decode(&d.target.auth)) else { return Outcome::Gone };
    let text = json!({ "title": d.message.title, "body": d.message.body, "url": d.message.url, "tag": d.message.tag }).to_string();
    let mut salt = [0u8; 16];
    rand::fill(&mut salt[..]);
    let Some(body) = encrypt_with(&random_secret(), &salt, &receiver, &secret, text.as_bytes()) else { return Outcome::Gone };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let sent = agent
        .post(&d.target.endpoint)
        .header("authorization", authorization(key, &d.target.endpoint, subject, now()))
        .header("content-encoding", "aes128gcm")
        .header("content-type", "application/octet-stream")
        .header("ttl", "86400")
        .header("urgency", "high")
        .send(&body[..]);
    match sent.map(|r| r.status().as_u16()) {
        Ok(status) => {
            let outcome = outcome_of(status);
            if matches!(outcome, Outcome::Failed | Outcome::Rejected) {
                tracing::warn!("il servizio di notifiche ha risposto {status}");
            }
            outcome
        }
        Err(e) => {
            tracing::warn!("servizio di notifiche non raggiungibile: {e}");
            Outcome::Failed
        }
    }
}

/// Manda le notifiche e aggiorna le iscrizioni secondo l'esito.
async fn send_all(st: &AppState, deliveries: Vec<Delivery>) -> Result<Vec<Outcome>, ApiError> {
    if deliveries.is_empty() {
        return Ok(vec![]);
    }
    let key = st.db.run(|c| vapid_key(c)).await?;
    let subject = st.cfg.server.public_url.clone().filter(|u| u.starts_with("https://")).unwrap_or_else(|| SUBJECT.into());
    let mut results = vec![];
    let mut queue = deliveries.into_iter().peekable();
    while queue.peek().is_some() {
        let batch: Vec<_> = queue
            .by_ref()
            .take(PARALLEL)
            .map(|d| {
                let (key, subject) = (key.clone(), subject.clone());
                tokio::task::spawn_blocking(move || (deliver(&key, &subject, &d), d.target.id))
            })
            .collect();
        for task in batch {
            results.push(task.await.map_err(ApiError::internal)?);
        }
    }
    let outcomes = results.iter().map(|(o, _)| *o).collect();
    st.db
        .run(move |c| {
            for (outcome, id) in results {
                match outcome {
                    Outcome::Sent => c.execute("UPDATE push_subscriptions SET last_ok_at = ?2 WHERE id = ?1", params![id, now()])?,
                    Outcome::Gone => c.execute("DELETE FROM push_subscriptions WHERE id = ?1", params![id])?,
                    Outcome::Rejected | Outcome::Failed => 0,
                };
            }
            Ok(())
        })
        .await?;
    Ok(outcomes)
}

/// Un giro: raccoglie cio' che e' maturato, lo mette in attesa di consegna e spedisce.
pub async fn run_due(st: &AppState) -> Result<(), ApiError> {
    let at = now();
    let (ids, due): (Vec<i64>, Vec<Delivery>) = st
        .db
        .run(move |c| {
            let tx = c.transaction()?;
            for d in collect_due(&tx, at)? {
                queue(&tx, &d.target.id, &d.message, at)?;
            }
            let waiting = take_due(&tx, at)?;
            tx.commit()?;
            Ok(waiting)
        })
        .await?
        .into_iter()
        .unzip();
    let outcomes = send_all(st, due).await?;
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            for (id, outcome) in ids.into_iter().zip(outcomes) {
                settle(&tx, id, outcome, now())?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(())
}

// --- In attesa di consegna ---------------------------------------------------------------------

fn queue(c: &Connection, subscription: &str, m: &Message, at: i64) -> Result<(), ApiError> {
    let life = if m.tag.starts_with("avviso-") || m.tag.starts_with("turni-") { REMINDER_LIFE } else { NEWS_LIFE };
    c.execute(
        "INSERT OR REPLACE INTO push_outbox (subscription_id, title, body, url, tag, urgent, next_at, expires_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![subscription, m.title, m.body, m.url, m.tag, m.urgent, at, at + life],
    )?;
    Ok(())
}

/// Mette in coda un messaggio per tutti i dispositivi di una persona.
pub fn notify(c: &Connection, user: &str, message: impl Fn(&str) -> Message, at: i64) -> Result<(), ApiError> {
    for target in targets(c, user, at)? {
        queue(c, &target.id, &message(&target.lang), at)?;
    }
    Ok(())
}

/// Toglie dalla coda i messaggi con questa etichetta, non ancora partiti.
pub fn withdraw(c: &Connection, tag: &str) -> Result<(), ApiError> {
    c.execute("DELETE FROM push_outbox WHERE tag = ?1", params![tag])?;
    Ok(())
}

/// Cio' che e' ora di spedire, dopo aver buttato quello che non serve piu'.
fn take_due(c: &Connection, at: i64) -> Result<Vec<(i64, Delivery)>, ApiError> {
    // Scaduti, notizie nel frattempo lette o ritirate, promemoria di eventi cancellati.
    c.execute(
        "DELETE FROM push_outbox WHERE expires_at <= ?1
            OR ((tag LIKE 'avviso-%' OR tag LIKE 'turni-%')
                AND NOT EXISTS (SELECT 1 FROM events e WHERE '/#/evento/' || e.id = push_outbox.url AND e.deleted_at IS NULL))
            OR (tag NOT LIKE 'avviso-%' AND tag NOT LIKE 'turni-%' AND tag NOT LIKE 'nome-%' AND tag <> 'riepilogo'
                AND NOT EXISTS (SELECT 1 FROM inbox i WHERE i.id = push_outbox.tag AND i.read_at IS NULL))",
        params![at],
    )?;
    let night = is_night(at, timezone(c)?);
    let mut stmt = c.prepare(
        "SELECT o.id, p.id, p.endpoint, p.p256dh, p.auth, p.lang, o.title, o.body, o.url, o.tag, o.urgent
           FROM push_outbox o
           JOIN push_subscriptions p ON p.id = o.subscription_id
           JOIN sessions s ON s.id = p.session_id JOIN users u ON u.id = p.user_id
           LEFT JOIN push_prefs f ON f.user_id = p.user_id
          WHERE o.next_at <= ?1 AND s.expires_at > ?1 AND u.disabled = 0 AND u.pending = 0
            AND (o.urgent OR NOT ?2 OR NOT ifnull(f.quiet, 1))
          ORDER BY o.attempts, o.id LIMIT ?3",
    )?;
    let found = stmt.query_map(params![at, night, PER_ROUND], |r| {
        let target = Target { id: r.get(1)?, endpoint: r.get(2)?, p256dh: r.get(3)?, auth: r.get(4)?, lang: r.get(5)? };
        let message = Message { title: r.get(6)?, body: r.get(7)?, url: r.get(8)?, tag: r.get(9)?, urgent: r.get(10)? };
        Ok((r.get(0)?, Delivery { target, message }))
    })?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn settle(c: &Connection, id: i64, outcome: Outcome, at: i64) -> Result<(), ApiError> {
    if outcome != Outcome::Failed {
        c.execute("DELETE FROM push_outbox WHERE id = ?1", params![id])?;
        return Ok(());
    }
    let Some(done) = c.query_row("SELECT attempts FROM push_outbox WHERE id = ?1", params![id], |r| r.get::<_, i64>(0)).optional()? else { return Ok(()) };
    let wait = usize::try_from(done).ok().and_then(|i| RETRY_AFTER.get(i).copied()).unwrap_or(3_600);
    c.execute("UPDATE push_outbox SET attempts = attempts + 1, next_at = ?2 WHERE id = ?1", params![id, at + wait])?;
    Ok(())
}

fn is_night(at: i64, tz: Tz) -> bool {
    tz.timestamp_opt(at, 0).single().is_some_and(|d| d.hour() >= QUIET_FROM || d.hour() < QUIET_TO)
}

// --- Cosa spedire ------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
struct Prefs {
    added: bool,
    changed: bool,
    reminders: bool,
    proposals: bool,
    announcements: bool,
    quiet: bool,
}

fn prefs(c: &Connection, user: &str) -> Result<Prefs, ApiError> {
    Ok(c.query_row("SELECT added, changed, reminders, proposals, announcements, quiet FROM push_prefs WHERE user_id = ?1", params![user], |r| {
        Ok(Prefs { added: r.get(0)?, changed: r.get(1)?, reminders: r.get(2)?, proposals: r.get(3)?, announcements: r.get(4)?, quiet: r.get(5)? })
    })
    .optional()?
    .unwrap_or(Prefs { added: true, changed: true, reminders: true, proposals: true, announcements: true, quiet: true }))
}

/// I dispositivi di un utente che puo' ancora entrare.
fn targets(c: &Connection, user: &str, at: i64) -> Result<Vec<Target>, ApiError> {
    let mut stmt = c.prepare(
        "SELECT p.id, p.endpoint, p.p256dh, p.auth, p.lang FROM push_subscriptions p
           JOIN sessions s ON s.id = p.session_id JOIN users u ON u.id = p.user_id
          WHERE p.user_id = ?1 AND s.expires_at > ?2 AND u.disabled = 0 AND u.pending = 0",
    )?;
    let found = stmt.query_map(params![user, at], |r| Ok(Target { id: r.get(0)?, endpoint: r.get(1)?, p256dh: r.get(2)?, auth: r.get(3)?, lang: r.get(4)? }))?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn timezone(c: &Connection) -> Result<Tz, ApiError> {
    let name: Option<String> = c.query_row("SELECT value FROM settings WHERE key = 'timezone'", [], |r| r.get(0)).optional()?;
    Ok(name.and_then(|n| n.parse().ok()).unwrap_or(chrono_tz::Europe::Rome))
}

fn english(lang: &str) -> bool {
    lang != "it"
}

/// "gio 3 dic, 08:00"; a mezzanotte (eventi di giorni interi) solo il giorno.
fn date_text(at: i64, tz: Tz, lang: &str) -> String {
    const IT_DAYS: [&str; 7] = ["lun", "mar", "mer", "gio", "ven", "sab", "dom"];
    const EN_DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const IT_MONTHS: [&str; 12] = ["gen", "feb", "mar", "apr", "mag", "giu", "lug", "ago", "set", "ott", "nov", "dic"];
    const EN_MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some(d) = tz.timestamp_opt(at, 0).single() else { return String::new() };
    let (days, months) = if english(lang) { (EN_DAYS, EN_MONTHS) } else { (IT_DAYS, IT_MONTHS) };
    let day = format!("{} {} {}", days[d.weekday().num_days_from_monday() as usize], d.day(), months[d.month0() as usize]);
    if d.hour() == 0 && d.minute() == 0 { day } else { format!("{day}, {:02}:{:02}", d.hour(), d.minute()) }
}

/// "Verifica capitolo 3 · Matematica · gio 3 dic, 08:00"
fn event_line(c: &Connection, title: &str, tag: Option<&str>, starts_at: i64, tz: Tz, lang: &str) -> Result<String, ApiError> {
    let subject: Option<String> = match tag {
        Some(id) => c.query_row("SELECT name FROM tags WHERE id = ?1", params![id], |r| r.get(0)).optional()?,
        None => None,
    };
    let date = date_text(starts_at, tz, lang);
    Ok([Some(title.to_owned()), subject, Some(date)].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "))
}

struct News {
    id: String,
    kind: String,
    event_id: Option<String>,
    payload: Value,
    actor: Option<String>,
    /// Solo per gli annunci.
    announcement: Option<Announcement>,
}

struct Announcement {
    /// Il testo con i nomi al posto delle menzioni.
    text: String,
    group_id: String,
    important: bool,
    /// Chi riceve la notifica e' tra le persone menzionate.
    mentioned: bool,
}

fn announcement_for(c: &Connection, id: &str, user: &str) -> Result<Option<Announcement>, ApiError> {
    let found: Option<(String, String, bool)> = c
        .query_row("SELECT body, group_id, important FROM announcements WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .optional()?;
    let Some((body, group_id, important)) = found else { return Ok(None) };
    let mentions = announcements::mentions_of(c, id)?;
    let mentioned = mentions.iter().any(|(who, _)| who == user);
    Ok(Some(Announcement { text: announcements::readable(&body, &mentions), group_id, important, mentioned }))
}

/// Una riga sola, accorciata: le notifiche mostrano poco testo.
fn excerpt(text: &str) -> String {
    const MAX: usize = 180;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= MAX { line } else { format!("{}…", line.chars().take(MAX).collect::<String>().trim_end()) }
}

fn announcement_message(n: &News, a: &Announcement, lang: &str) -> Message {
    let title = match (a.important, a.mentioned, english(lang)) {
        (true, _, false) => "Annuncio importante",
        (true, _, true) => "Important announcement",
        (false, true, false) => "Ti hanno menzionato",
        (false, true, true) => "You were mentioned",
        (false, false, false) => "Nuovo annuncio",
        (false, false, true) => "New announcement",
    };
    let body = match &n.actor {
        Some(author) => format!("{author}: {}", excerpt(&a.text)),
        None => excerpt(&a.text),
    };
    Message { title: title.into(), body, url: "/#/inbox/annunci".into(), tag: n.id.clone(), urgent: a.important }
}

fn news_message(c: &Connection, n: &News, tz: Tz, lang: &str) -> Result<Message, ApiError> {
    if let Some(a) = &n.announcement {
        return Ok(announcement_message(n, a, lang));
    }
    let en = english(lang);
    if n.kind == "note" {
        return Ok(note_message(n, en));
    }
    let event = &n.payload["event"];
    let line = event_line(c, event["title"].as_str().unwrap_or(""), event["tag_id"].as_str(), event["starts_at"].as_i64().unwrap_or(0), tz, lang)?;
    let page = n.event_id.as_deref().map(|id| format!("/#/evento/{id}"));
    let (title, body, url) = match n.kind.as_str() {
        "added" if n.payload["turns"].is_number() => (if en { "Oral test slots are open" } else { "Turni di interrogazione aperti" }, line, page),
        "added" => (if en { "New event" } else { "Nuovo evento" }, line, page),
        "modified" => (if en { "Event changed" } else { "Evento modificato" }, line, page),
        "deleted" => (if en { "Event deleted" } else { "Evento eliminato" }, line, None),
        "proposal" => {
            let body = match &n.actor {
                Some(a) => format!("{a}: {line}"),
                None => line,
            };
            (if en { "Waiting for your approval" } else { "Richiesta da approvare" }, body, Some("/#/approvazioni".into()))
        }
        _ => {
            let approved = n.payload["outcome"] == "approved";
            let title = match (approved, en) {
                (true, false) => "Proposta approvata",
                (false, false) => "Proposta rifiutata",
                (true, true) => "Proposal approved",
                (false, true) => "Proposal rejected",
            };
            (title, line, page.filter(|_| approved))
        }
    };
    Ok(Message { title: title.into(), body, url: url.unwrap_or_else(|| "/#/inbox".into()), tag: n.id.clone(), urgent: false })
}

fn note_message(n: &News, en: bool) -> Message {
    let (it_title, en_title) = match n.payload["action"].as_str().unwrap_or("") {
        "review" => ("Nota da approvare", "Note waiting for approval"),
        "published" => ("Nuova nota", "New note"),
        "updated" => ("Nota aggiornata", "Note updated"),
        "approved" => ("Nota approvata", "Note approved"),
        "changes" => ("Modifiche richieste alla nota", "Changes requested on your note"),
        "link" => ("Richiesta di collegare appunti", "Request to link notes"),
        "linked" => ("Appunti collegati all'evento", "Notes linked to the event"),
        "refused" => ("Collegamento non accettato", "Link request declined"),
        _ => ("Nota eliminata", "Note deleted"),
    };
    let title = n.payload["note"]["title"].as_str().unwrap_or("");
    let body = match &n.actor {
        Some(a) => format!("{a}: {}", excerpt(title)),
        None => excerpt(title),
    };
    // I collegamenti portano all'evento.
    let url = match (n.payload["action"].as_str(), n.payload["event"]["id"].as_str(), n.payload["note"]["id"].as_str()) {
        (Some("deleted"), _, _) => "/#/inbox".to_owned(),
        (_, Some(event), _) => format!("/#/evento/{event}"),
        (_, None, Some(id)) => format!("/#/nota/{id}"),
        (_, None, None) => "/#/inbox".to_owned(),
    };
    Message { title: (if en { en_title } else { it_title }).into(), body, url, tag: n.id.clone(), urgent: false }
}

/// Le voci dell'Inbox ancora da notificare. Chi non vuole essere disturbato le riceve al mattino.
fn collect_news(c: &Connection, at: i64, tz: Tz, out: &mut Vec<Delivery>) -> Result<(), ApiError> {
    c.execute("UPDATE inbox SET pushed_at = ?1 WHERE pushed_at IS NULL AND created_at < ?2", params![at, at - NEWS_LIFE])?;
    let mut stmt = c.prepare(
        "SELECT i.user_id, i.id, i.kind, i.event_id, i.diff, a.display_name, i.read_at IS NOT NULL
           FROM inbox i LEFT JOIN users a ON a.id = i.actor_id WHERE i.pushed_at IS NULL ORDER BY i.created_at, i.rowid",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let payload: Option<String> = r.get(4)?;
            let news = News {
                id: r.get(1)?,
                kind: r.get(2)?,
                event_id: r.get(3)?,
                payload: payload.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null),
                actor: r.get(5)?,
                announcement: None,
            };
            Ok((r.get::<_, String>(0)?, news, r.get::<_, bool>(6)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let quiet_now = is_night(at, tz);
    let mark = |id: &str| c.execute("UPDATE inbox SET pushed_at = ?2 WHERE id = ?1", params![id, at]);

    let mut per_user: BTreeMap<String, Vec<News>> = BTreeMap::new();
    for (user, mut news, read) in rows {
        let want = prefs(c, &user)?;
        if news.kind == "announcement" {
            news.announcement = announcement_for(c, news.payload["announcement_id"].as_str().unwrap_or(""), &user)?;
        }
        // Gli annunci importanti arrivano sempre e subito; una menzione arriva anche con gli annunci spenti.
        let urgent = news.announcement.as_ref().is_some_and(|a| a.important);
        let wanted = match news.kind.as_str() {
            "added" => want.added,
            "modified" | "deleted" => want.changed,
            "announcement" => news.announcement.as_ref().is_some_and(|a| a.important || a.mentioned || want.announcements),
            "note" => match news.payload["action"].as_str() {
                Some("published") => want.added,
                Some("updated") | Some("deleted") => want.changed,
                _ => want.proposals,
            },
            _ => want.proposals,
        };
        // Chi nel frattempo e' uscito dal gruppo non ne riceve le notizie.
        let group = match &news.announcement {
            Some(a) => a.group_id.as_str(),
            None => news.payload["event"]["group_id"].as_str().or_else(|| news.payload["note"]["group_id"].as_str()).unwrap_or(""),
        };
        let member = news.kind == "decision"
            || c.prepare("SELECT 1 FROM group_members WHERE user_id = ?1 AND group_id = ?2")?.exists(params![user, group])?;
        if read || !wanted || !member {
            mark(&news.id)?;
        } else if urgent || !(want.quiet && quiet_now) {
            per_user.entry(user).or_default().push(news);
        }
    }
    for (user, list) in per_user {
        for n in &list {
            mark(&n.id)?;
        }
        // Quelli importanti non finiscono mai in un riepilogo.
        let (urgent, list): (Vec<News>, Vec<News>) = list.into_iter().partition(|n| n.announcement.as_ref().is_some_and(|a| a.important));
        for target in targets(c, &user, at)? {
            for n in &urgent {
                out.push(Delivery { message: news_message(c, n, tz, &target.lang)?, target: target.clone() });
            }
            if list.len() > MAX_SEPARATE {
                let (title, body) = if english(&target.lang) {
                    ("Calendar updates", format!("{} new items in your inbox.", list.len()))
                } else {
                    ("Novità sul calendario", format!("Ci sono {} novità nell'Inbox.", list.len()))
                };
                let message = Message { title: title.into(), body, url: "/#/inbox".into(), tag: "riepilogo".into(), urgent: false };
                out.push(Delivery { target, message });
            } else {
                for n in &list {
                    out.push(Delivery { message: news_message(c, n, tz, &target.lang)?, target: target.clone() });
                }
            }
        }
    }
    Ok(())
}

/// Quando suona un avviso: la sera prima alle 19, gli altri all'ora dell'evento ma mai di notte.
fn fire_at(starts_at: i64, alert: &str, tz: Tz) -> Option<i64> {
    let start = tz.timestamp_opt(starts_at, 0).single()?;
    let (days, time) = match alert {
        "sera" => (1, NaiveTime::from_hms_opt(19, 0, 0)?),
        _ => {
            let days = match alert {
                "g1" => 1,
                "g2" => 2,
                "sett" => 7,
                _ => return None,
            };
            let time = start.time().clamp(NaiveTime::from_hms_opt(7, 0, 0)?, NaiveTime::from_hms_opt(21, 0, 0)?);
            (days, time)
        }
    };
    let day = start.date_naive().checked_sub_days(Days::new(days))?;
    tz.from_local_datetime(&day.and_time(time)).earliest().map(|d| d.timestamp())
}

/// Chi viene rinominato deve sapere che la prossima volta entra con il nome nuovo.
pub fn renamed_message(user: &str, full: &str, lang: &str) -> Message {
    let (title, body) = if english(lang) {
        ("Your name was changed", format!("From now on you sign in as {full}, with the same password."))
    } else {
        ("Il tuo nome è cambiato", format!("Da ora entri come {full}, con la password di sempre."))
    };
    Message { title: title.into(), body, url: "/#/oggi".into(), tag: format!("nome-{user}"), urgent: false }
}

fn reminder_message(body: String, event: &str, at: i64, lang: &str) -> Message {
    let title = if english(lang) { "Reminder" } else { "Promemoria" };
    Message { title: title.into(), body, url: format!("/#/evento/{event}"), tag: format!("avviso-{event}-{at}"), urgent: true }
}

fn collect_public_reminders(c: &Connection, at: i64, tz: Tz, out: &mut Vec<Delivery>) -> Result<(), ApiError> {
    let mut stmt = c.prepare(
        "SELECT id, group_id, title, tag_id, subject_id, starts_at, alerts, updated_at FROM events
          WHERE visibility = 'public' AND deleted_at IS NULL AND publish_at IS NULL AND alerts <> '' AND starts_at > ?1 AND starts_at < ?2",
    )?;
    type Row = (String, String, String, Option<String>, Option<String>, i64, String, i64);
    let events = stmt
        .query_map(params![at, at + 9 * 86_400], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?))
        })?
        .collect::<Result<Vec<Row>, _>>()?;
    for (id, group, title, tag, subject, starts_at, alerts, updated_at) in events {
        // Un avviso la cui ora era gia' passata quando l'evento e' stato salvato non suona.
        let due: Vec<i64> = alerts
            .split(',')
            .filter_map(|a| fire_at(starts_at, a, tz))
            .filter(|&f| f <= at && f > at - REMINDER_LIFE && f >= updated_at)
            .collect();
        if due.is_empty() {
            continue;
        }
        // La data di un giro di turni avvisa solo chi si e' prenotato.
        let turn = c.prepare("SELECT 1 FROM turn_slots WHERE event_id = ?1")?.exists(params![id])?;
        // Un evento che riguarda una persona avvisa solo lei.
        let users = c
            .prepare(
                "SELECT m.user_id FROM group_members m JOIN users u ON u.id = m.user_id
                  WHERE m.group_id = ?1 AND u.disabled = 0 AND u.pending = 0 AND (?2 IS NULL OR m.user_id = ?2)
                    AND (NOT ?3 OR EXISTS (SELECT 1 FROM turn_bookings b WHERE b.event_id = ?4 AND b.user_id = m.user_id))",
            )?
            .query_map(params![group, subject, turn, id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for fire in due {
            for user in &users {
                let new = c.execute(
                    "INSERT OR IGNORE INTO reminders (id, event_id, user_id, fire_at, sent_at) VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3, ?4)",
                    params![id, user, fire, at],
                )?;
                if new == 0 || !prefs(c, user)?.reminders {
                    continue;
                }
                for target in targets(c, user, at)? {
                    let line = event_line(c, &title, tag.as_deref(), starts_at, tz, &target.lang)?;
                    out.push(Delivery { message: reminder_message(line, &id, fire, &target.lang), target });
                }
            }
        }
    }
    Ok(())
}

fn collect_private_reminders(c: &Connection, at: i64, out: &mut Vec<Delivery>) -> Result<(), ApiError> {
    let due = c
        .prepare(
            "SELECT r.id, r.event_id, r.user_id, r.fire_at, e.deleted_at IS NULL FROM reminders r JOIN events e ON e.id = r.event_id
              WHERE r.sent_at IS NULL AND r.fire_at <= ?1",
        )?
        .query_map(params![at], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, bool>(4)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    for (id, event, user, fire, alive) in due {
        c.execute("UPDATE reminders SET sent_at = ?2 WHERE id = ?1", params![id, at])?;
        if !alive || fire <= at - REMINDER_LIFE || !prefs(c, &user)?.reminders {
            continue;
        }
        for target in targets(c, &user, at)? {
            let body = if english(&target.lang) { "You have a private event coming up." } else { "Hai un impegno privato in arrivo." };
            out.push(Delivery { message: reminder_message(body.into(), &event, fire, &target.lang), target });
        }
    }
    Ok(())
}

/// Il giorno prima che si chiudano le prenotazioni, un promemoria a chi non ha ancora scelto.
fn collect_turn_reminders(c: &Connection, at: i64, tz: Tz, out: &mut Vec<Delivery>) -> Result<(), ApiError> {
    type Row = (String, String, String, String, Option<String>, i64);
    let rounds = c
        .prepare(
            "SELECT r.id, r.group_id, e.id, e.title, e.tag_id, r.closes_at FROM turn_rounds r
               JOIN turn_slots s ON s.round_id = r.id JOIN events e ON e.id = s.event_id
              WHERE r.reminded_at IS NULL AND r.closes_at > ?1 AND r.closes_at <= ?1 + 86400
                AND r.created_at <= r.closes_at - 86400 AND e.deleted_at IS NULL
              GROUP BY r.id",
        )?
        .query_map(params![at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?
        .collect::<Result<Vec<Row>, _>>()?;
    for (round, group, event, title, tag, closes_at) in rounds {
        c.execute("UPDATE turn_rounds SET reminded_at = ?2 WHERE id = ?1", params![round, at])?;
        if !crate::plugins::active_for(c, crate::plugins::TURNS, &group)? {
            continue;
        }
        let users = c
            .prepare(
                "SELECT u.id FROM group_members m JOIN users u ON u.id = m.user_id
                  WHERE m.group_id = ?1 AND u.disabled = 0 AND u.pending = 0
                    AND NOT EXISTS (SELECT 1 FROM turn_bookings b WHERE b.round_id = ?2 AND b.user_id = u.id)",
            )?
            .query_map(params![group, round], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for user in users {
            if !prefs(c, &user)?.reminders {
                continue;
            }
            for target in targets(c, &user, at)? {
                let line = event_line(c, &title, tag.as_deref(), closes_at, tz, &target.lang)?;
                let title = if english(&target.lang) { "Pick your slot: closing soon" } else { "Scegli il turno: sta per chiudere" };
                let message = Message { title: title.into(), body: line, url: format!("/#/evento/{event}"), tag: format!("turni-{round}"), urgent: true };
                out.push(Delivery { message, target });
            }
        }
    }
    Ok(())
}

/// Tutto cio' che va spedito ora. Segna come gia' trattato quello che restituisce.
pub fn collect_due(c: &Connection, at: i64) -> Result<Vec<Delivery>, ApiError> {
    let tz = timezone(c)?;
    let mut out = vec![];
    collect_news(c, at, tz, &mut out)?;
    collect_public_reminders(c, at, tz, &mut out)?;
    collect_private_reminders(c, at, &mut out)?;
    collect_turn_reminders(c, at, tz, &mut out)?;
    Ok(out)
}

// --- API ---------------------------------------------------------------------------------------

async fn status(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    let res = st
        .db
        .run(move |c| {
            let key = vapid_key(c)?;
            let p = prefs(c, &user.id)?;
            let wanted: bool = c.query_row("SELECT wanted FROM push_prefs WHERE user_id = ?1", params![user.id], |r| r.get(0)).optional()?.unwrap_or(false);
            let here: Option<String> = c
                .query_row("SELECT endpoint FROM push_subscriptions WHERE session_id = ?1", params![user.session_id], |r| r.get(0))
                .optional()?;
            Ok(json!({
                "key": B64.encode(public_bytes(&key)), "endpoint": here, "wanted": wanted,
                "prefs": { "added": p.added, "changed": p.changed, "reminders": p.reminders, "proposals": p.proposals, "announcements": p.announcements, "quiet": p.quiet },
            }))
        })
        .await?;
    Ok(Json(res))
}

fn allowed_endpoint(endpoint: &str) -> bool {
    let Some(rest) = endpoint.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    let plain = !host.is_empty() && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    endpoint.len() <= 1000
        && plain
        && endpoint.bytes().all(|b| b.is_ascii_graphic())
        && (SERVICES.contains(&host) || SERVICE_DOMAINS.iter().any(|d| host.ends_with(d)))
}

#[derive(Deserialize)]
struct SubscribeReq {
    endpoint: String,
    p256dh: String,
    auth: String,
    lang: String,
}

async fn subscribe(State(st): State<AppState>, user: AuthUser, Json(req): Json<SubscribeReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if !allowed_endpoint(&req.endpoint) {
        return Err(ApiError::BadRequest("questo browser usa un servizio di notifiche non riconosciuto"));
    }
    let receiver = B64.decode(&req.p256dh).ok().filter(|b| b.len() == 65 && PublicKey::from_sec1_bytes(b).is_ok());
    if receiver.is_none() || !auth::valid_b64(&req.auth, Some(16), 32) {
        return Err(ApiError::BadRequest("chiavi delle notifiche non valide"));
    }
    let lang = if req.lang == "it" { "it" } else { "en" };
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            // Un dispositivo ha una sola iscrizione, di chi vi e' entrato per ultimo.
            tx.execute("DELETE FROM push_subscriptions WHERE endpoint = ?1 OR session_id = ?2", params![req.endpoint, user.session_id])?;
            tx.execute(
                "INSERT INTO push_subscriptions (id, user_id, session_id, endpoint, p256dh, auth, lang, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![auth::random_hex(16), user.id, user.session_id, req.endpoint, req.p256dh, req.auth, lang, now()],
            )?;
            tx.execute(
                "DELETE FROM push_subscriptions WHERE user_id = ?1 AND id NOT IN
                   (SELECT id FROM push_subscriptions WHERE user_id = ?1 ORDER BY created_at DESC, rowid DESC LIMIT ?2)",
                params![user.id, MAX_SUBSCRIPTIONS],
            )?;
            tx.execute("INSERT INTO push_prefs (user_id, wanted) VALUES (?1, 1) ON CONFLICT(user_id) DO UPDATE SET wanted = 1", params![user.id])?;
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

async fn unsubscribe(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    st.db
        .run(move |c| {
            c.execute("DELETE FROM push_subscriptions WHERE session_id = ?1", params![user.session_id])?;
            // E' la scelta di spegnerle: da qui in poi nessun dispositivo le riattiva da solo.
            c.execute("UPDATE push_prefs SET wanted = 0 WHERE user_id = ?1", params![user.id])?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PrefsReq {
    added: bool,
    changed: bool,
    reminders: bool,
    proposals: bool,
    /// Assente dalle versioni dell'app precedenti agli annunci: resta com'era.
    #[serde(default)]
    announcements: Option<bool>,
    quiet: bool,
}

async fn save_prefs(State(st): State<AppState>, user: AuthUser, Json(p): Json<PrefsReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    st.db
        .run(move |c| {
            c.execute(
                "INSERT INTO push_prefs (user_id, added, changed, reminders, proposals, quiet, announcements) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ifnull(?7, 1))
                 ON CONFLICT(user_id) DO UPDATE SET added = ?2, changed = ?3, reminders = ?4, proposals = ?5, quiet = ?6, announcements = ifnull(?7, announcements)",
                params![user.id, p.added, p.changed, p.reminders, p.proposals, p.quiet, p.announcements],
            )?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

const NOT_SUBSCRIBED: &str = "su questo dispositivo le notifiche non sono attive";
const NOT_DELIVERED: &str = "il servizio di notifiche non ha accettato l'invio: riprova tra poco";

async fn test(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    if !st.limiter.hit(&format!("push-test:{}", user.id), 5, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let session = user.session_id.clone();
    let mine = st
        .db
        .run(move |c| {
            let found = targets(c, &user.id, now())?;
            let wanted: bool = c.query_row("SELECT wanted FROM push_prefs WHERE user_id = ?1", params![user.id], |r| r.get(0)).optional()?.unwrap_or(false);
            let here: Option<String> = c
                .query_row("SELECT id FROM push_subscriptions WHERE session_id = ?1", params![session], |r| r.get(0))
                .optional()?;
            Ok(found.into_iter().find(|t| Some(&t.id) == here.as_ref()))
        })
        .await?
        .ok_or(ApiError::Conflict(NOT_SUBSCRIBED))?;
    let body = if english(&mine.lang) { "Notifications work on this device." } else { "Su questo dispositivo le notifiche funzionano." };
    let message = Message { title: "TaskHit".into(), body: body.into(), url: "/#/oggi".into(), tag: format!("prova-{}", auth::random_hex(4)), urgent: true };
    match send_all(&st, vec![Delivery { target: mine, message }]).await?.first() {
        Some(Outcome::Sent) => Ok(Json(json!({ "ok": true }))),
        _ => Err(ApiError::Conflict(NOT_DELIVERED)),
    }
}

#[derive(Deserialize)]
struct RemindersReq {
    /// Ore (secondi Unix) a cui avvisare: le calcola il dispositivo, l'unico che conosce l'evento.
    times: Vec<i64>,
}

/// Promemoria di un evento privato: sostituisce quelli non ancora suonati.
async fn save_reminders(State(st): State<AppState>, user: AuthUser, Path(id): Path<String>, Json(req): Json<RemindersReq>) -> Result<Json<Value>, ApiError> {
    common::require_class_member(&user)?;
    if req.times.len() > MAX_REMINDERS {
        return Err(ApiError::BadRequest("troppi avvisi"));
    }
    st.db
        .run(move |c| {
            let tx = c.transaction()?;
            let mine = tx
                .prepare("SELECT 1 FROM events WHERE id = ?1 AND owner_id = ?2 AND visibility = 'private' AND deleted_at IS NULL")?
                .exists(params![id, user.id])?;
            if !mine {
                return Err(ApiError::NotFound);
            }
            let at = now();
            tx.execute("DELETE FROM reminders WHERE event_id = ?1 AND sent_at IS NULL", params![id])?;
            for t in req.times.into_iter().filter(|&t| t > at && t < at + 400 * 86_400) {
                tx.execute(
                    "INSERT OR IGNORE INTO reminders (id, event_id, user_id, fire_at) VALUES (lower(hex(randomblob(16))), ?1, ?2, ?3)",
                    params![id, user.id, t],
                )?;
            }
            tx.commit()?;
            Ok(())
        })
        .await?;
    Ok(Json(json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un database con una persona, il suo dispositivo e una notizia nell'Inbox.
    fn with_a_device() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::db::migrate(&mut c).unwrap();
        c.execute_batch(
            "INSERT INTO users (id, username, display_name, role, auth_hash, kdf_salt, wrapped_key, created_at, updated_at)
             VALUES ('u','mario','Mario','alunno','h','s','w',0,0);
             INSERT INTO sessions (id, user_id, created_at, expires_at, last_seen) VALUES ('s','u',0,9999999999,0);
             INSERT INTO push_subscriptions (id, user_id, session_id, endpoint, p256dh, auth, created_at) VALUES ('p','u','s','e','k','a',0);
             INSERT INTO inbox (id, user_id, kind, created_at) VALUES ('n','u','added',0);",
        )
        .unwrap();
        c
    }

    fn news(tag: &str, urgent: bool) -> Message {
        Message { title: "t".into(), body: "b".into(), url: "/#/inbox".into(), tag: tag.into(), urgent }
    }

    fn rome(s: &str) -> i64 {
        chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp()
    }

    #[test]
    fn an_undelivered_notification_is_tried_again() {
        let c = with_a_device();
        let t = rome("2026-12-10T10:00:00+01:00");
        queue(&c, "p", &news("n", false), t).unwrap();
        let (id, _) = take_due(&c, t).unwrap().pop().unwrap();
        settle(&c, id, outcome_of(503), t).unwrap();
        assert!(take_due(&c, t + 30).unwrap().is_empty(), "non subito");
        let (id, d) = take_due(&c, t + 60).unwrap().pop().unwrap();
        assert_eq!(d.message.tag, "n");
        settle(&c, id, outcome_of(429), t + 60).unwrap();
        assert!(take_due(&c, t + 200).unwrap().is_empty(), "l'attesa si allunga");
        let (id, _) = take_due(&c, t + 360).unwrap().pop().unwrap();
        settle(&c, id, outcome_of(201), t + 360).unwrap();
        assert!(take_due(&c, t + 40_000).unwrap().is_empty(), "consegnata una volta sola");
    }

    #[test]
    fn what_is_useless_or_refused_is_dropped() {
        let c = with_a_device();
        let t = rome("2026-12-10T10:00:00+01:00");
        let left = || c.query_row("SELECT COUNT(*) FROM push_outbox", [], |r| r.get::<_, i64>(0)).unwrap();
        queue(&c, "p", &news("n", false), t).unwrap();
        let (id, _) = take_due(&c, t).unwrap().pop().unwrap();
        settle(&c, id, outcome_of(400), t).unwrap();
        assert_eq!(left(), 0, "rifiutata");
        queue(&c, "p", &news("n", false), t).unwrap();
        assert!(take_due(&c, t + NEWS_LIFE).unwrap().is_empty());
        assert_eq!(left(), 0, "scaduta");
        queue(&c, "p", &news("n", false), t).unwrap();
        c.execute("UPDATE inbox SET read_at = ?1", [t]).unwrap();
        assert!(take_due(&c, t).unwrap().is_empty());
        assert_eq!(left(), 0, "letta nel frattempo");
        queue(&c, "p", &Message { url: "/#/evento/sparito".into(), ..news("avviso-sparito-1", true) }, t).unwrap();
        assert!(take_due(&c, t).unwrap().is_empty());
        assert_eq!(left(), 0, "l'evento non c'è più");
    }

    #[test]
    fn a_retry_does_not_ring_at_night() {
        let c = with_a_device();
        let night = rome("2026-12-10T23:00:00+01:00");
        queue(&c, "p", &news("n", false), night).unwrap();
        assert!(take_due(&c, night).unwrap().is_empty());
        assert_eq!(take_due(&c, rome("2026-12-11T07:00:00+01:00")).unwrap().len(), 1);
        queue(&c, "p", &news("n", true), night).unwrap();
        assert_eq!(take_due(&c, night).unwrap().len(), 1, "quelle urgenti sì");
    }

    /// L'esempio completo dell'appendice A della RFC 8291.
    #[test]
    fn encryption_matches_rfc_8291() {
        let d = |s: &str| B64.decode(s).unwrap();
        let sender = SecretKey::from_slice(&d("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let salt: [u8; 16] = d("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let body = encrypt_with(
            &sender,
            &salt,
            &d("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            &d("BTBZMqHH6r4Tts7J_aSIgg"),
            b"When I grow up, I want to be a watermelon",
        )
        .unwrap();
        assert_eq!(
            B64.encode(body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn authorization_is_a_signed_token_for_that_service() {
        use p256::ecdsa::{VerifyingKey, signature::Verifier};
        let key = random_secret();
        let h = authorization(&key, "https://web.push.apple.com/abc/def", "https://esempio.test", 1_000);
        let (token, public) = h.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        let (signed, signature) = token.rsplit_once('.').unwrap();
        let claims: Value = serde_json::from_slice(&B64.decode(signed.split_once('.').unwrap().1).unwrap()).unwrap();
        assert_eq!(claims, json!({ "aud": "https://web.push.apple.com", "exp": 1_000 + 43_200, "sub": "https://esempio.test" }));
        let verifier = VerifyingKey::from_sec1_bytes(&B64.decode(public).unwrap()).unwrap();
        let signature = Signature::from_slice(&B64.decode(signature).unwrap()).unwrap();
        assert!(verifier.verify(signed.as_bytes(), &signature).is_ok());
    }

    #[test]
    fn only_browser_push_services_are_accepted() {
        for ok in ["https://fcm.googleapis.com/fcm/send/x", "https://web.push.apple.com/Q", "https://updates.push.services.mozilla.com/wpush/v2/x", "https://db5p.notify.windows.com/w/?token=x"] {
            assert!(allowed_endpoint(ok), "{ok}");
        }
        for bad in [
            "http://fcm.googleapis.com/x", "https://localhost/x", "https://192.168.1.3/x", "https://fcm.googleapis.com.evil.test/x",
            "https://evil.test/.push.apple.com", "https://evil.test?.push.apple.com", "https://user@fcm.googleapis.com/x",
            "https://fcm.googleapis.com:8443/x", "https://evil.test\\@web.push.apple.com/x",
        ] {
            assert!(!allowed_endpoint(bad), "{bad}");
        }
    }

    #[test]
    fn alerts_never_ring_at_night() {
        let rome = chrono_tz::Europe::Rome;
        let at = |s: &str| chrono::DateTime::parse_from_rfc3339(s).unwrap().timestamp();
        let test = at("2026-12-10T08:00:00+01:00");
        assert_eq!(fire_at(test, "g1", rome), Some(at("2026-12-09T08:00:00+01:00")));
        assert_eq!(fire_at(test, "sera", rome), Some(at("2026-12-09T19:00:00+01:00")));
        assert_eq!(fire_at(test, "sett", rome), Some(at("2026-12-03T08:00:00+01:00")));
        let all_day = at("2026-12-23T00:00:00+01:00");
        assert_eq!(fire_at(all_day, "g2", rome), Some(at("2026-12-21T07:00:00+01:00")));
        assert_eq!(date_text(test, rome, "it"), "gio 10 dic, 08:00");
        assert_eq!(date_text(all_day, rome, "en"), "Wed 23 Dec");
    }
}
