//! Backup e ripristino.
//!
//! Un backup e' un archivio tar con una copia coerente del database, la chiave che lo apre (se
//! cifrato), i temi e le lingue. Chi ha il file ha i dati: gli eventi privati restano comunque
//! cifrati dal dispositivo di chi li ha scritti.
//!
//! Gli allegati delle note non stanno dentro ogni archivio: ognuno e' conservato una volta sola nella
//! sottocartella `allegati`, finche' almeno un backup lo richiama. L'archivio ne porta l'elenco; chi
//! lo scarica «completo» li riceve dentro, e quel file basta a se stesso.
//!
//! L'elenco dei backup e' il contenuto della cartella, non una tabella: sopravvive a un ripristino
//! e a una reinstallazione.

use crate::{
    api,
    auth::{self, AuthUser},
    common::{self, now},
    config::Config,
    db::{self, Db},
    error::ApiError,
    files,
    state::{AppState, ClientIp},
};
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    body::{Body, Bytes},
    extract::{Path as UrlPath, Query, Request, State},
    http::{HeaderValue, header},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use chrono::{DateTime, Datelike, Duration as Days, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use http_body_util::{BodyExt, channel::{Channel, Sender}};
use rusqlite::{Connection, OptionalExtension, backup::StepResult, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Dimensione massima di un archivio caricato: il database e' di pochi MB, il resto sono allegati
/// (solo in un archivio completo).
pub const MAX_UPLOAD_BYTES: usize = 6 * 1024 * 1024 * 1024;
/// La parte di un archivio che si legge in memoria: database, chiave, temi.
const MAX_DATABASE_BYTES: u64 = 256 * 1024 * 1024;
/// 2: l'archivio elenca gli allegati, che possono stare fuori. Senza allegati resta 1.
const FORMAT: u32 = 2;
/// La sottocartella comune degli allegati, nei backup e nella cartella delle copie.
const POOL: &'static str = "allegati";
const MAX_KEEP: u32 = 90;
const MAX_THEME_BYTES: u64 = 64 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/backups", get(overview).post(run_now))
        .route("/backups/settings", put(save_settings))
        .route("/backups/{name}", get(download))
        .route("/backups/{name}/delete", post(delete))
        .route("/backups/{name}/restore", post(restore_stored))
}

/// Le sole rotte che accettano file grandi.
pub fn upload_routes() -> Router<AppState> {
    Router::new().route("/backups/upload", post(upload)).route("/setup/restore", post(restore_at_setup))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Auto,
    Manuale,
    Caricato,
    /// Copia fatta da sola subito prima di un ripristino.
    Sicurezza,
}

impl Kind {
    fn tag(self) -> &'static str {
        match self { Kind::Auto => "auto", Kind::Manuale => "manuale", Kind::Caricato => "caricato", Kind::Sicurezza => "sicurezza" }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub name: String,
    pub kind: Kind,
    pub created_at: i64,
    /// Il solo archivio.
    pub size: u64,
    /// Gli allegati che l'archivio richiama senza contenerli, e quanto pesano.
    pub attachments: u64,
    pub attachments_size: u64,
}

/// `GGMMAAAA-HHMM-tipo.tar` (ora del server; se due cadono nello stesso minuto, `-2`, `-3`...).
/// Restano valide anche le copie vecchie `taskhit-AAAAMMGG-HHMMSS-tipo-xxxx.tar` (ora UTC).
/// Qualsiasi altro nome viene ignorato, quindi un nome arrivato da fuori non puo' uscire dalla cartella.
fn parse_name(name: &str, tz: Tz) -> Option<(Kind, i64)> {
    let kind_of = |tag: &str| [Kind::Auto, Kind::Manuale, Kind::Caricato, Kind::Sicurezza].into_iter().find(|k| k.tag() == tag);
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(rest) = name.strip_prefix("taskhit-").and_then(|r| r.strip_suffix(".tar")) {
        let mut parts = rest.split('-');
        let (day, time, tag, id) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() || id.len() != 4 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let at = NaiveDateTime::parse_from_str(&format!("{day}{time}"), "%Y%m%d%H%M%S").ok()?;
        return Some((kind_of(tag)?, at.and_utc().timestamp()));
    }
    let mut parts = name.strip_suffix(".tar")?.split('-');
    let (day, time, tag) = (parts.next()?, parts.next()?, parts.next()?);
    if let Some(n) = parts.next() {
        if parts.next().is_some() || n.is_empty() || n.len() > 3 || !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    if !digits(day, 8) || !digits(time, 4) {
        return None;
    }
    let local = NaiveDateTime::parse_from_str(&format!("{day}{time}"), "%d%m%Y%H%M").ok()?;
    let at = tz.from_local_datetime(&local).earliest()?;
    Some((kind_of(tag)?, at.timestamp()))
}

/// Un nome libero nella cartella.
fn new_name(dir: &Path, kind: Kind, at: i64, tz: Tz) -> String {
    let when = DateTime::<Utc>::from_timestamp(at, 0).unwrap_or_default().with_timezone(&tz);
    let base = format!("{}-{}", when.format("%d%m%Y-%H%M"), kind.tag());
    let mut name = format!("{base}.tar");
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{base}-{n}.tar");
        n += 1;
    }
    name
}

/// Dal piu' recente al piu' vecchio.
pub fn list(dir: &Path, tz: Tz) -> Vec<Item> {
    let Ok(entries) = fs::read_dir(dir) else { return vec![] };
    let mut items: Vec<Item> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let (kind, created_at) = parse_name(&name, tz)?;
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some(Item { name, kind, created_at, size: meta.len(), attachments: 0, attachments_size: 0 })
        })
        .collect();
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| b.name.cmp(&a.name)));
    items
}

fn prune(dir: &Path, keep: u32, tz: Tz) {
    for old in list(dir, tz).into_iter().skip(keep as usize) {
        if let Err(e) = fs::remove_file(dir.join(&old.name)) {
            tracing::warn!("impossibile eliminare il backup {}: {e}", old.name);
        }
    }
    sweep(dir, tz);
}

// --- Allegati --------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Attachment {
    /// Identificativo e impronta della chiave: lo stesso id ricaricato e' un file diverso.
    name: String,
    size: u64,
}

fn pool_name(id: &str, key: &[u8]) -> String {
    format!("{id}-{}", &hex::encode(Sha256::digest(key))[..16])
}

/// L'identificativo dentro un nome della cartella comune. Rifiuta tutto il resto, percorsi compresi.
fn pool_id(name: &str) -> Option<&str> {
    let (id, tag) = name.split_once('-')?;
    (common::valid_id(id) && tag.len() == 16 && tag.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// Mette `from` anche in `to`, senza occupare altro spazio se il disco lo permette. Gli allegati non
/// si riscrivono mai (si sostituiscono): condividerli e' sicuro.
fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    let tmp = to.with_file_name(format!(".{}.tmp", auth::random_hex(8)));
    let done = fs::hard_link(from, &tmp).or_else(|_| fs::copy(from, &tmp).map(drop)).and_then(|()| fs::rename(&tmp, to));
    // Se `to` era gia' lo stesso file, rinominare non fa nulla e il provvisorio resta.
    let _ = fs::remove_file(&tmp);
    done
}

/// Il manifesto e' la prima voce: si legge senza scorrere l'archivio.
fn read_manifest(path: &Path) -> Option<Manifest> {
    let mut archive = tar::Archive::new(fs::File::open(path).ok()?);
    let mut first = archive.entries().ok()?.next()?.ok()?;
    if first.path().ok()?.as_ref() != Path::new("manifest.json") || first.size() > MAX_DATABASE_BYTES {
        return None;
    }
    let mut data = vec![];
    first.read_to_end(&mut data).ok()?;
    serde_json::from_slice(&data).ok()
}

/// Toglie dalla cartella comune cio' che nessun backup rimasto richiama. Nel dubbio non tocca nulla.
fn sweep(dir: &Path, tz: Tz) {
    let Ok(entries) = fs::read_dir(dir.join(POOL)) else { return };
    let mut wanted = HashSet::new();
    for item in list(dir, tz) {
        let Some(manifest) = read_manifest(&dir.join(&item.name)) else {
            tracing::warn!("il backup {} non si legge: gli allegati conservati restano tutti", item.name);
            return;
        };
        wanted.extend(manifest.attachments.into_iter().map(|a| a.name));
    }
    for e in entries.flatten() {
        if !e.file_name().into_string().is_ok_and(|n| wanted.contains(&n)) {
            let _ = fs::remove_file(e.path());
        }
    }
}

fn with_attachments(dir: &Path, mut item: Item) -> Item {
    if let Some(m) = read_manifest(&dir.join(&item.name)) {
        item.attachments = m.attachments.len() as u64;
        item.attachments_size = m.attachments.iter().map(|a| a.size).sum();
    }
    item
}

// --- Impostazioni e calendario ---------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    /// Giorni della settimana, 1 = lunedi' ... 7 = domenica.
    pub days: Vec<u8>,
    /// "HH:MM" nel fuso orario dell'istanza.
    pub time: String,
    /// Quanti backup conservare.
    pub keep: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: true, days: (1..=7).collect(), time: "03:00".into(), keep: 14 }
    }
}

impl Settings {
    fn checked(mut self) -> Result<Self, ApiError> {
        self.days.sort_unstable();
        self.days.dedup();
        if self.days.is_empty() || self.days.iter().any(|d| !(1..=7).contains(d)) {
            return Err(ApiError::BadRequest("scegli almeno un giorno"));
        }
        if self.time.len() != 5 || NaiveTime::parse_from_str(&self.time, "%H:%M").is_err() {
            return Err(ApiError::BadRequest("orario non valido (usa HH:MM)"));
        }
        if !(1..=MAX_KEEP).contains(&self.keep) {
            return Err(ApiError::BadRequest("si possono conservare da 1 a 90 backup"));
        }
        Ok(self)
    }

    /// Le occorrenze programmate intorno a `now`: l'ultima passata e la prossima.
    pub fn occurrences(&self, tz: Tz, now: i64) -> (Option<i64>, Option<i64>) {
        let (Ok(time), Some(here)) = (NaiveTime::parse_from_str(&self.time, "%H:%M"), DateTime::<Utc>::from_timestamp(now, 0)) else {
            return (None, None);
        };
        let today = here.with_timezone(&tz).date_naive();
        let (mut last, mut next) = (None, None);
        for offset in -8..=8 {
            let day = today + Days::days(offset);
            if !self.days.contains(&(day.weekday().number_from_monday() as u8)) {
                continue;
            }
            let local = day.and_time(time);
            // Con l'ora legale un orario puo' non esistere: si passa all'ora successiva.
            let Some(at) = tz.from_local_datetime(&local).earliest().or_else(|| tz.from_local_datetime(&(local + Days::hours(1))).earliest()) else {
                continue;
            };
            let at = at.timestamp();
            if at <= now {
                last = Some(at);
            } else if next.is_none() {
                next = Some(at);
            }
        }
        (last, next)
    }
}

fn setting(c: &Connection, key: &str) -> Result<Option<String>, ApiError> {
    Ok(c.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| r.get(0)).optional()?)
}

fn put_setting(c: &Connection, key: &str, value: &str) -> Result<(), ApiError> {
    c.execute("INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value])?;
    Ok(())
}

struct Schedule {
    settings: Settings,
    tz: Tz,
    users: i64,
    last_error: Option<String>,
}

async fn schedule(db: &Db) -> Result<Schedule, ApiError> {
    db.run(|c| {
        let settings = setting(c, "backup")?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let tz = setting(c, "timezone")?.and_then(|s| s.parse().ok()).unwrap_or(chrono_tz::Europe::Rome);
        let users = c.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
        let last_error = setting(c, "backup_last_error")?.filter(|s| !s.is_empty());
        Ok(Schedule { settings, tz, users, last_error })
    })
    .await
}

// --- Creazione -------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct Manifest {
    app: String,
    format: u32,
    version: String,
    schema: usize,
    encrypted: bool,
    created_at: i64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    attachments: Vec<Attachment>,
}

/// Rimuove le cartelle di lavoro rimaste da un arresto improvviso: possono contenere la chiave.
pub fn clean_leftovers(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(data_dir) else { return };
    for e in entries.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(".lavoro-")) {
        let _ = fs::remove_dir_all(e.path());
    }
}

/// Cartella di lavoro privata, rimossa in ogni caso.
struct Staging(PathBuf);

impl Staging {
    fn new(cfg: &Config) -> anyhow::Result<Self> {
        let dir = cfg.paths.data_dir.join(format!(".lavoro-{}", auth::random_hex(8)));
        private_dir(&dir)?;
        Ok(Staging(dir))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn private_dir(dir: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(dir).with_context(|| format!("creazione di {}", dir.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Scrive in un file provvisorio e poi rinomina: un backup a meta' non compare mai nell'elenco.
fn write_file(dir: &Path, name: &str, fill: impl FnOnce(&mut fs::File) -> anyhow::Result<()>) -> anyhow::Result<()> {
    private_dir(dir)?;
    let tmp = dir.join(format!(".{name}.tmp"));
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut f = options.open(&tmp)?;
        fill(&mut f)?;
        f.sync_all()?;
        fs::rename(&tmp, dir.join(name))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn append<W: Write>(tar: &mut tar::Builder<W>, name: &str, data: &[u8]) -> std::io::Result<()> {
    append_from(tar, name, data.len() as u64, data)
}

fn append_from<W: Write>(tar: &mut tar::Builder<W>, name: &str, size: u64, data: impl Read) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(0o600);
    header.set_mtime(now() as u64);
    tar.append_data(&mut header, name, data)
}

/// Crea un archivio. Il database e' copiato con `VACUUM INTO`: coerente anche mentre l'app lavora.
/// Chi chiama tiene `backup_lock`, cosi' nel frattempo la pulizia non toglie allegati.
async fn create(st: &AppState, kind: Kind) -> Result<Item, ApiError> {
    let staging = Staging::new(&st.cfg)?;
    let snapshot = staging.0.join("taskhit.db");
    let target = snapshot.to_str().context("percorso non valido")?.to_owned();
    // Nello stesso turno sul database: l'elenco degli allegati e' quello della copia.
    let listed: Vec<(String, Vec<u8>)> = st
        .db
        .run(move |c| {
            c.execute("VACUUM INTO ?1", params![target])?;
            Ok(c.prepare("SELECT id, key FROM files ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?)
        })
        .await?;

    let tz = schedule(&st.db).await?.tz;
    let cfg = st.cfg.clone();
    let (item, kept) = tokio::task::spawn_blocking(move || -> anyhow::Result<(Item, Vec<Attachment>)> {
        let _staging = staging;
        let dir = cfg.backups_dir();
        private_dir(&dir)?;
        let attachments = keep_attachments(&cfg, &listed)?;
        let created_at = now();
        let name = new_name(&dir, kind, created_at, tz);
        let manifest = Manifest {
            app: "taskhit".into(),
            format: if attachments.is_empty() { 1 } else { FORMAT },
            version: env!("CARGO_PKG_VERSION").into(),
            schema: db::SCHEMA_VERSION,
            encrypted: cfg!(feature = "sqlcipher"),
            created_at,
            attachments,
        };
        write_file(&dir, &name, |file| {
            let mut tar = tar::Builder::new(file);
            append(&mut tar, "manifest.json", &serde_json::to_vec(&manifest)?)?;
            append(&mut tar, "taskhit.db", &fs::read(&snapshot)?)?;
            if manifest.encrypted {
                append(&mut tar, "db.key", &fs::read(cfg.secrets_dir().join("db.key"))?)?;
            }
            for (folder, dir, max) in extra_dirs(&cfg) {
                let Ok(files) = fs::read_dir(dir) else { continue };
                for f in files.flatten() {
                    let Ok(file_name) = f.file_name().into_string() else { continue };
                    if safe_json_name(&file_name) && f.metadata().is_ok_and(|m| m.is_file() && m.len() <= max) {
                        append(&mut tar, &format!("{folder}/{file_name}"), &fs::read(f.path())?)?;
                    }
                }
            }
            tar.finish()?;
            Ok(())
        })?;
        let size = fs::metadata(dir.join(&name))?.len();
        let item = Item { name, kind, created_at, size, attachments: 0, attachments_size: 0 };
        Ok((with_attachments(&dir, item), manifest.attachments))
    })
    .await
    .map_err(ApiError::internal)??;

    copy_outside(&st.cfg, &item.name, kept).await;
    Ok(item)
}

/// Porta nella cartella comune gli allegati che ancora non ci sono, e ne fa l'elenco.
fn keep_attachments(cfg: &Config, listed: &[(String, Vec<u8>)]) -> anyhow::Result<Vec<Attachment>> {
    let pool = cfg.backups_dir().join(POOL);
    let mut kept = vec![];
    for (id, key) in listed {
        let name = pool_name(id, key);
        let target = pool.join(&name);
        if !target.is_file() {
            let source = cfg.files_dir().join(id);
            // Puo' mancare dopo il ripristino di un archivio con i soli dati.
            if !source.is_file() {
                tracing::warn!("l'allegato {id} non e' sul disco: il backup non lo comprende");
                continue;
            }
            private_dir(&pool)?;
            place(&source, &target).with_context(|| format!("copia dell'allegato {id}"))?;
        }
        kept.push(Attachment { size: fs::metadata(&target)?.len(), name });
    }
    Ok(kept)
}

/// Seconda copia in una cartella scelta da chi gestisce il server (su Umbrel: una cartella di Files),
/// che resta anche se l'app viene disinstallata. Se la cartella non c'e', non succede nulla.
async fn copy_outside(cfg: &Config, name: &str, attachments: Vec<Attachment>) {
    let Some(copy_dir) = cfg.paths.backup_copy_dir.clone().filter(|d| d.is_dir()) else { return };
    let source = cfg.backups_dir().join(name);
    let pool = cfg.backups_dir().join(POOL);
    let name = name.to_owned();
    let done = tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        // Prima gli allegati che li' ancora mancano: se l'archivio c'e', ci sono anche loro.
        if !attachments.is_empty() {
            let there = copy_dir.join(POOL);
            fs::create_dir_all(&there)?;
            for a in &attachments {
                let target = there.join(&a.name);
                if fs::metadata(&target).is_ok_and(|m| m.len() == a.size) {
                    continue;
                }
                let tmp = there.join(format!(".{}.tmp", a.name));
                fs::copy(pool.join(&a.name), &tmp)?;
                fs::rename(&tmp, target)?;
            }
        }
        let tmp = copy_dir.join(format!(".{name}.tmp"));
        fs::copy(&source, &tmp)?;
        fs::rename(&tmp, copy_dir.join(&name))
    })
    .await;
    match done {
        Ok(Ok(())) => {}
        Ok(Err(e)) => tracing::warn!("copia esterna del backup non riuscita: {e}"),
        Err(e) => tracing::warn!("copia esterna del backup non riuscita: {e}"),
    }
}

/// La cartella esterna non viene mai sfoltita da qui: quei file sono di chi gestisce il server.
fn copy_status(cfg: &Config, newest: Option<&Item>) -> Value {
    let dir = cfg.paths.backup_copy_dir.as_ref().filter(|d| d.is_dir());
    json!({
        "active": dir.is_some(),
        "latest_copied": dir.zip(newest).is_some_and(|(d, i)| d.join(&i.name).is_file()),
    })
}

/// Esegue il backup automatico se l'ultimo orario programmato non ha ancora il suo.
/// Vale anche dopo un periodo a server spento.
pub async fn run_due(st: &AppState) -> Result<Option<Item>, ApiError> {
    let _guard = st.backup_lock.lock().await;
    let plan = schedule(&st.db).await?;
    if !plan.settings.enabled || plan.users == 0 {
        return Ok(None);
    }
    let Some(due) = plan.settings.occurrences(plan.tz, now()).0 else { return Ok(None) };
    if list(&st.cfg.backups_dir(), plan.tz).iter().any(|i| i.kind == Kind::Auto && i.created_at >= due) {
        return Ok(None);
    }
    match create(st, Kind::Auto).await {
        Ok(item) => {
            prune(&st.cfg.backups_dir(), plan.settings.keep, plan.tz);
            st.db.run(|c| put_setting(c, "backup_last_error", "")).await?;
            Ok(Some(item))
        }
        Err(e) => {
            let message = "L'ultimo backup automatico non è riuscito: controlla spazio su disco e log del server.";
            st.db.run(move |c| put_setting(c, "backup_last_error", message)).await?;
            Err(e)
        }
    }
}

// --- Ripristino ------------------------------------------------------------------------------

/// Le cartelle di file `.json` che il backup si porta dietro, con la dimensione massima di ciascuno.
fn extra_dirs(cfg: &Config) -> [(&'static str, PathBuf, u64); 2] {
    [("themes", cfg.themes_dir(), MAX_THEME_BYTES), ("languages", cfg.languages_dir(), crate::languages::MAX_FILE_BYTES)]
}

fn safe_json_name(name: &str) -> bool {
    name.len() <= 80
        && name.ends_with(".json")
        && !name.starts_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// Un archivio controllato e pronto: il database e' gia' aperto e portato allo schema attuale.
struct Opened {
    source: Connection,
    /// Temi e lingue: cartella di destinazione, nome del file e contenuto.
    files: Vec<(PathBuf, String, Vec<u8>)>,
    manifest: Manifest,
    /// Dove prendere gli allegati: identificativo e file di origine.
    attachments: Vec<(String, PathBuf)>,
    /// Richiamati dall'archivio ma introvabili.
    missing: u64,
    staging: Staging,
}

const NOT_A_BACKUP: ApiError = ApiError::BadRequest("il file non è un backup di TaskHit valido");

/// Legge solo le voci previste, senza mai estrarre percorsi presi dall'archivio.
fn open_archive(cfg: &Config, path: &Path) -> Result<Opened, ApiError> {
    let staging = Staging::new(cfg)?;
    let extracted = staging.0.join("allegati");
    private_dir(&extracted)?;
    let (mut manifest, mut database, mut key, mut files, mut inside) = (None, None, None, vec![], HashMap::new());
    let mut archive = tar::Archive::new(fs::File::open(path).map_err(ApiError::internal)?);
    for entry in archive.entries().map_err(|_| NOT_A_BACKUP)? {
        let mut entry = entry.map_err(|_| NOT_A_BACKUP)?;
        if !entry.header().entry_type().is_file() {
            return Err(NOT_A_BACKUP);
        }
        let name = entry.path().map_err(|_| NOT_A_BACKUP)?.to_string_lossy().into_owned();
        if let Some(id) = name.strip_prefix("allegati/") {
            if !common::valid_id(id) || entry.size() > files::MAX_STORED_BYTES {
                return Err(NOT_A_BACKUP);
            }
            let target = extracted.join(id);
            let mut out = fs::File::create(&target).map_err(ApiError::internal)?;
            std::io::copy(&mut entry, &mut out).map_err(|_| NOT_A_BACKUP)?;
            inside.insert(id.to_owned(), target);
            continue;
        }
        if entry.size() > MAX_DATABASE_BYTES {
            return Err(NOT_A_BACKUP);
        }
        let mut data = vec![];
        entry.read_to_end(&mut data).map_err(|_| NOT_A_BACKUP)?;
        match name.as_str() {
            "manifest.json" => manifest = serde_json::from_slice::<Manifest>(&data).ok(),
            "taskhit.db" => database = Some(data),
            "db.key" => key = Some(data),
            other => {
                for (folder, dir, max) in extra_dirs(&cfg) {
                    let name = other.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/')).filter(|n| safe_json_name(n));
                    if let Some(name) = name {
                        if data.len() as u64 <= max && files.len() < 200 {
                            files.push((dir, name.to_owned(), std::mem::take(&mut data)));
                        }
                    }
                }
            }
        }
    }
    let (Some(manifest), Some(database)) = (manifest, database) else { return Err(NOT_A_BACKUP) };
    if manifest.app != "taskhit" {
        return Err(NOT_A_BACKUP);
    }
    if manifest.format > FORMAT || manifest.schema > db::SCHEMA_VERSION {
        return Err(ApiError::BadRequest("il backup viene da una versione più recente di TaskHit: aggiorna prima l'app"));
    }
    if manifest.encrypted != cfg!(feature = "sqlcipher") {
        return Err(ApiError::BadRequest("il backup viene da un'installazione con un tipo di cifratura diverso"));
    }
    let key: Option<[u8; 32]> = if manifest.encrypted {
        let text = key.and_then(|k| String::from_utf8(k).ok()).ok_or(NOT_A_BACKUP)?;
        Some(hex::decode(text.trim()).ok().and_then(|b| b.try_into().ok()).ok_or(NOT_A_BACKUP)?)
    } else {
        None
    };

    let path = staging.0.join("taskhit.db");
    fs::File::create(&path).and_then(|mut f| f.write_all(&database)).map_err(ApiError::internal)?;
    let mut source = Connection::open(&path)?;
    db::apply_key(&source, key.as_ref()).map_err(|_| NOT_A_BACKUP)?;
    let sound: String = source.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(|_| NOT_A_BACKUP)?;
    let schema: i64 = source.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|_| NOT_A_BACKUP)?;
    if sound != "ok" || schema < 1 || schema as usize > db::SCHEMA_VERSION {
        return Err(NOT_A_BACKUP);
    }
    db::migrate(&mut source).map_err(|_| NOT_A_BACKUP)?;

    // Gli allegati richiamati e non contenuti si cercano nella cartella comune, poi in quella delle copie.
    let pools: Vec<PathBuf> = [Some(cfg.backups_dir()), cfg.paths.backup_copy_dir.clone()].into_iter().flatten().map(|d| d.join(POOL)).collect();
    let mut missing = 0;
    let mut outside = vec![];
    for a in &manifest.attachments {
        let id = pool_id(&a.name).ok_or(NOT_A_BACKUP)?;
        if inside.contains_key(id) {
            continue;
        }
        match pools.iter().map(|p| p.join(&a.name)).find(|p| fs::metadata(p).is_ok_and(|m| m.is_file() && m.len() == a.size)) {
            Some(found) => outside.push((id.to_owned(), found)),
            None => missing += 1,
        }
    }
    let attachments = inside.into_iter().chain(outside).collect();
    let admins: i64 = source
        .query_row("SELECT COUNT(*) FROM users WHERE role = 'admin' AND disabled = 0 AND pending = 0", [], |r| r.get(0))
        .map_err(|_| NOT_A_BACKUP)?;
    if admins == 0 {
        return Err(ApiError::BadRequest("il backup non contiene un amministratore: non si può ripristinare"));
    }
    Ok(Opened { source, files, manifest, attachments, missing, staging })
}

/// Sostituisce il contenuto del database con quello del backup, in un'unica transazione.
/// La chiave del database di questa installazione resta la stessa. Tutti dovranno accedere di nuovo.
async fn apply(st: &AppState, opened: Opened, only_if_empty: bool) -> Result<(), ApiError> {
    let themes_dir = st.cfg.themes_dir();
    let files_dir = st.cfg.files_dir();
    st.db
        .run(move |live| {
            if only_if_empty {
                // Stesso blocco della copia: nel frattempo nessuno puo' aver creato un admin.
                let n: i64 = live.query_row("SELECT COUNT(*) FROM users", [], |r| r.get(0))?;
                if n > 0 {
                    return Err(ApiError::Conflict("la configurazione iniziale è già stata completata"));
                }
            }
            {
                let copy = rusqlite::backup::Backup::new(&opened.source, live)?;
                if copy.step(-1)? != StepResult::Done {
                    return Err(ApiError::Internal("ripristino non completato".into()));
                }
            }
            live.execute("DELETE FROM sessions", [])?;
            live.execute("INSERT INTO audit_log (at, action) VALUES (?1, 'backup_restored')", params![now()])?;
            private_dir(&files_dir)?;
            for (id, from) in &opened.attachments {
                place(from, &files_dir.join(id)).map_err(ApiError::internal)?;
            }
            for (dir, name, data) in &opened.files {
                fs::create_dir_all(dir).map_err(ApiError::internal)?;
                fs::write(dir.join(name), data).map_err(ApiError::internal)?;
            }
            // Un backup vecchio puo' riportare temi nel formato precedente.
            crate::themes::prepare_dir(&themes_dir).map_err(ApiError::internal)?;
            Ok(())
        })
        .await
}

async fn open_blocking(st: &AppState, path: PathBuf) -> Result<Opened, ApiError> {
    let cfg = st.cfg.clone();
    tokio::task::spawn_blocking(move || open_archive(&cfg, &path)).await.map_err(ApiError::internal)?
}

/// Scrive su disco, un pezzo alla volta, l'archivio che sta arrivando.
async fn receive(st: &AppState, mut body: Body) -> Result<(Staging, PathBuf, u64), ApiError> {
    const BROKEN: ApiError = ApiError::BadRequest("file troppo grande o incompleto");
    let staging = Staging::new(&st.cfg)?;
    let path = staging.0.join("arrivato.tar");
    let mut options = tokio::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&path).await.map_err(ApiError::internal)?;
    let mut size = 0u64;
    while let Some(frame) = body.frame().await {
        let Ok(data) = frame.map_err(|_| BROKEN)?.into_data() else { continue };
        size += data.len() as u64;
        if size > MAX_UPLOAD_BYTES as u64 {
            return Err(BROKEN);
        }
        file.write_all(&data).await.map_err(ApiError::internal)?;
    }
    file.sync_all().await.map_err(ApiError::internal)?;
    Ok((staging, path, size))
}

// --- API -------------------------------------------------------------------------------------

async fn overview(State(st): State<AppState>, user: AuthUser) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    let plan = schedule(&st.db).await?;
    let dir = st.cfg.backups_dir();
    let items: Vec<Item> = list(&dir, plan.tz).into_iter().map(|i| with_attachments(&dir, i)).collect();
    let next = plan.settings.enabled.then(|| plan.settings.occurrences(plan.tz, now()).1).flatten();
    Ok(Json(json!({
        "settings": plan.settings,
        "timezone": plan.tz.name(),
        "next": next,
        "error": plan.last_error,
        "copy": copy_status(&st.cfg, items.first()),
        "items": items,
        "dir": st.cfg.backups_dir().display().to_string(),
    })))
}

async fn save_settings(State(st): State<AppState>, user: AuthUser, Json(req): Json<Settings>) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    let settings = req.checked()?;
    let text = serde_json::to_string(&settings).map_err(ApiError::internal)?;
    let _guard = st.backup_lock.lock().await;
    st.db
        .run(move |c| {
            put_setting(c, "backup", &text)?;
            common::audit(c, &user.id, "backup_settings_changed", None)
        })
        .await?;
    // Niente eliminazioni qui: un limite abbassato per sbaglio vale solo dal prossimo backup.
    Ok(Json(json!({ "ok": true })))
}

async fn run_now(State(st): State<AppState>, user: AuthUser) -> Result<Json<Item>, ApiError> {
    common::require_admin(&user)?;
    if !st.limiter.hit(&format!("backup:{}", user.id), 6, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let _guard = st.backup_lock.lock().await;
    let item = create(&st, Kind::Manuale).await?;
    let plan = schedule(&st.db).await?;
    prune(&st.cfg.backups_dir(), plan.settings.keep, plan.tz);
    st.db.run(move |c| { put_setting(c, "backup_last_error", "")?; common::audit(c, &user.id, "backup_created", None) }).await?;
    Ok(Json(item))
}

fn stored(st: &AppState, name: &str) -> Result<PathBuf, ApiError> {
    parse_name(name, Tz::UTC).ok_or(ApiError::NotFound)?;
    let path = st.cfg.backups_dir().join(name);
    if path.is_file() { Ok(path) } else { Err(ApiError::NotFound) }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadQuery {
    /// L'archivio com'e', senza gli allegati.
    #[serde(default)]
    solo_dati: bool,
}

async fn download(State(st): State<AppState>, user: AuthUser, UrlPath(name): UrlPath<String>, Query(q): Query<DownloadQuery>) -> Result<Response, ApiError> {
    common::require_admin(&user)?;
    let path = stored(&st, &name)?;
    let listed = read_manifest(&path).map(|m| m.attachments).unwrap_or_default();
    let (body, filename) = if q.solo_dati || listed.is_empty() {
        // A pezzi: un archivio vecchio, con gli allegati dentro, puo' essere piu' grande della memoria.
        let file = ServeFile::new(path).oneshot(Request::new(Body::empty())).await.map_err(ApiError::internal)?;
        let filename = if listed.is_empty() { name } else { name.replace(".tar", "-solo-dati.tar") };
        (file.map(Body::new).into_response(), filename)
    } else {
        (complete(&st, path, listed).await?.into_response(), name)
    };
    st.db.run(move |c| common::audit(c, &user.id, "backup_downloaded", None)).await?;
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")).map_err(ApiError::internal)?;
    let mut res = body;
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/x-tar"));
    res.headers_mut().insert(header::CONTENT_DISPOSITION, disposition);
    Ok(res)
}

/// Scrive dentro una risposta, un pezzo alla volta, da un thread che puo' aspettare.
struct Pipe {
    tx: Sender<Bytes, std::io::Error>,
    runtime: tokio::runtime::Handle,
    buffer: Vec<u8>,
}

impl Write for Pipe {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(data);
        if self.buffer.len() >= 64 * 1024 {
            self.flush()?;
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let data = Bytes::from(std::mem::take(&mut self.buffer));
        self.runtime.block_on(self.tx.send_data(data)).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
}

/// L'archivio con i suoi allegati dentro, composto mentre parte: non occupa spazio sul disco.
async fn complete(st: &AppState, path: PathBuf, listed: Vec<Attachment>) -> Result<Body, ApiError> {
    const INCOMPLETE: ApiError = ApiError::Conflict("a questo backup mancano degli allegati: puoi scaricare solo i dati");
    // Messi da parte subito: se intanto il backup viene eliminato, lo scaricamento va avanti.
    let staging = {
        let _guard = st.backup_lock.lock().await;
        let staging = Staging::new(&st.cfg)?;
        let pool = st.cfg.backups_dir().join(POOL);
        let (to, listed) = (staging.0.clone(), listed.clone());
        tokio::task::spawn_blocking(move || {
            place(&path, &to.join("dati.tar")).map_err(ApiError::internal)?;
            listed.iter().try_for_each(|a| {
                pool_id(&a.name).ok_or(INCOMPLETE)?;
                place(&pool.join(&a.name), &to.join(&a.name)).map_err(|_| INCOMPLETE)
            })
        })
        .await
        .map_err(ApiError::internal)??;
        staging
    };
    let (tx, body) = Channel::<Bytes, std::io::Error>::new(4);
    let mut pipe = Pipe { tx, runtime: tokio::runtime::Handle::current(), buffer: vec![] };
    tokio::task::spawn_blocking(move || {
        let done = write_complete(&mut pipe, &staging.0, &listed).and_then(|()| pipe.flush());
        if let Err(e) = done {
            tracing::warn!("scaricamento di un backup interrotto: {e}");
            // Chi scarica deve vedere un errore, non un file che sembra intero.
            pipe.tx.abort(e);
        }
    });
    Ok(Body::new(body))
}

fn write_complete(to: &mut Pipe, from: &Path, listed: &[Attachment]) -> std::io::Result<()> {
    let mut tar = tar::Builder::new(to);
    for entry in tar::Archive::new(fs::File::open(from.join("dati.tar"))?).entries()? {
        let entry = entry?;
        let header = entry.header().clone();
        tar.append(&header, entry)?;
    }
    for a in listed {
        let file = fs::File::open(from.join(&a.name))?;
        let id = pool_id(&a.name).ok_or(std::io::ErrorKind::InvalidData)?;
        append_from(&mut tar, &format!("allegati/{id}"), a.size, file.take(a.size))?;
    }
    tar.finish()
}

async fn delete(State(st): State<AppState>, user: AuthUser, UrlPath(name): UrlPath<String>) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    let _guard = st.backup_lock.lock().await;
    fs::remove_file(stored(&st, &name)?).map_err(ApiError::internal)?;
    let tz = schedule(&st.db).await?.tz;
    sweep(&st.cfg.backups_dir(), tz);
    st.db.run(move |c| common::audit(c, &user.id, "backup_deleted", None)).await?;
    Ok(Json(json!({ "ok": true })))
}

/// Aggiunge all'elenco un backup salvato altrove, dopo averlo controllato. Non ripristina nulla.
async fn upload(State(st): State<AppState>, user: AuthUser, body: Body) -> Result<Json<Item>, ApiError> {
    common::require_admin(&user)?;
    if !st.limiter.hit(&format!("backup:{}", user.id), 6, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let (_staging, path, _) = receive(&st, body).await?;
    let _guard = st.backup_lock.lock().await;
    let opened = open_blocking(&st, path.clone()).await?;
    let created_at = now();
    let tz = schedule(&st.db).await?.tz;
    let dir = st.cfg.backups_dir();
    private_dir(&dir)?;
    let name = new_name(&dir, Kind::Caricato, created_at, tz);
    let (cfg, to) = (st.cfg.clone(), name.clone());
    tokio::task::spawn_blocking(move || store_upload(&cfg, opened, &path, &to)).await.map_err(ApiError::internal)??;
    let size = fs::metadata(dir.join(&name)).map_err(ApiError::internal)?.len();
    st.db.run(move |c| common::audit(c, &user.id, "backup_uploaded", None)).await?;
    Ok(Json(with_attachments(&dir, Item { name, kind: Kind::Caricato, created_at, size, attachments: 0, attachments_size: 0 })))
}

/// Un archivio completo, arrivato da fuori, si conserva come gli altri: gli allegati nella cartella
/// comune e una volta sola. Uno senza allegati dentro resta com'e'.
fn store_upload(cfg: &Config, opened: Opened, path: &Path, name: &str) -> Result<(), ApiError> {
    let dir = cfg.backups_dir();
    let extracted = opened.staging.0.join("allegati");
    let inside: Vec<&(String, PathBuf)> = opened.attachments.iter().filter(|(_, from)| from.starts_with(&extracted)).collect();
    if inside.is_empty() {
        return fs::rename(path, dir.join(name)).map_err(ApiError::internal);
    }
    let mut manifest = opened.manifest;
    let pool = dir.join(POOL);
    private_dir(&pool)?;
    for (id, from) in inside {
        let key: Option<Vec<u8>> = opened.source.query_row("SELECT key FROM files WHERE id = ?1", params![id], |r| r.get(0)).optional()?;
        // Un file che il database non conosce non servirebbe a nessuno.
        let Some(key) = key else { continue };
        let kept = pool_name(id, &key);
        let target = pool.join(&kept);
        if !target.is_file() {
            place(from, &target).map_err(ApiError::internal)?;
        }
        if !manifest.attachments.iter().any(|a| a.name == kept) {
            manifest.attachments.push(Attachment { size: fs::metadata(&target).map_err(ApiError::internal)?.len(), name: kept });
        }
    }
    if !manifest.attachments.is_empty() {
        manifest.format = FORMAT;
    }
    write_file(&dir, name, |file| {
        let mut tar = tar::Builder::new(file);
        append(&mut tar, "manifest.json", &serde_json::to_vec(&manifest)?)?;
        for entry in tar::Archive::new(fs::File::open(path)?).entries()? {
            let entry = entry?;
            let skip = entry.path().is_ok_and(|p| p.starts_with("allegati") || p.as_ref() == Path::new("manifest.json"));
            if !skip {
                let header = entry.header().clone();
                tar.append(&header, entry)?;
            }
        }
        tar.finish()?;
        Ok(())
    })?;
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RestoreReq {
    /// Prova che chi chiede il ripristino conosce la password, non solo che ha una sessione aperta.
    auth_key: String,
}

async fn restore_stored(State(st): State<AppState>, user: AuthUser, UrlPath(name): UrlPath<String>, Json(req): Json<RestoreReq>) -> Result<Json<Value>, ApiError> {
    common::require_admin(&user)?;
    if !st.limiter.hit(&format!("restore:{}", user.id), st.cfg.security.login_attempts_per_minute_user, 60) {
        return Err(ApiError::TooManyRequests);
    }
    let uid = user.id.clone();
    let hash: String = st.db.run(move |c| Ok(c.query_row("SELECT auth_hash FROM users WHERE id = ?1", params![uid], |r| r.get(0))?)).await?;
    if !auth::valid_b64(&req.auth_key, Some(32), 64) || !api::verify_blocking(&st, req.auth_key, hash).await? {
        // Non 401: la sessione e' valida, e' sbagliata la password.
        return Err(ApiError::Forbidden("password errata"));
    }
    let _guard = st.backup_lock.lock().await;
    let opened = open_blocking(&st, stored(&st, &name)?).await?;
    let safety = create(&st, Kind::Sicurezza).await?;
    let missing = opened.missing;
    apply(&st, opened, false).await?;
    tracing::info!("ripristinato il backup {name}; copia di sicurezza: {}", safety.name);
    Ok(Json(json!({ "ok": true, "safety": safety.name, "missing": missing })))
}

/// Ripristino su un'installazione nuova, al posto della creazione del primo admin.
async fn restore_at_setup(State(st): State<AppState>, Extension(ClientIp(ip)): Extension<ClientIp>, req: Request) -> Result<Json<Value>, ApiError> {
    api::check_setup_allowed(&st, &ip, req.headers())?;
    if api::user_count(&st).await? > 0 {
        return Err(ApiError::Conflict("la configurazione iniziale è già stata completata"));
    }
    let (_staging, path, _) = receive(&st, req.into_body()).await?;
    let _guard = st.backup_lock.lock().await;
    let opened = open_blocking(&st, path).await?;
    let missing = opened.missing;
    apply(&st, opened, true).await?;
    Ok(Json(json!({ "ok": true, "missing": missing })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text).unwrap().timestamp()
    }

    #[test]
    fn scheduled_times_follow_the_instance_timezone() {
        let s = Settings::default();
        // Novembre: Roma e' UTC+1.
        let (last, next) = s.occurrences(chrono_tz::Europe::Rome, at("2026-11-26T12:00:00Z"));
        assert_eq!(last, Some(at("2026-11-26T02:00:00Z")));
        assert_eq!(next, Some(at("2026-11-27T02:00:00Z")));
    }

    #[test]
    fn only_chosen_weekdays_count_and_skipped_hour_is_handled() {
        // Il 28 marzo 2027 e' domenica e a Roma le 02:30 non esistono.
        let s = Settings { days: vec![7], time: "02:30".into(), ..Settings::default() };
        let (last, next) = s.occurrences(chrono_tz::Europe::Rome, at("2027-03-27T12:00:00Z"));
        assert_eq!(last, Some(at("2027-03-21T01:30:00Z")));
        assert_eq!(next, Some(at("2027-03-28T01:30:00Z")));
    }

    #[test]
    fn only_well_formed_names_are_accepted() {
        let rome = chrono_tz::Europe::Rome;
        assert!(parse_name("taskhit-20261126-030000-auto-1a2b.tar", rome).is_some());
        let (kind, at) = parse_name("26112026-0930-manuale.tar", rome).unwrap();
        assert_eq!((kind, at), (Kind::Manuale, 1_795_681_800)); // 08:30 UTC
        assert!(parse_name("26112026-0930-manuale-2.tar", rome).is_some());
        for bad in ["../secrets/db.key", "taskhit-20261126-030000-auto-1a2b.tar.tmp", "taskhit-20261126-030000-altro-1a2b.tar", "taskhit-x-y-auto-1a2b.tar",
                    "26112026-0930-altro.tar", "26112026-0930-auto.tar.tmp", "26112026-0930-auto-x.tar", "2611-0930-auto.tar", "../26112026-0930-auto.tar"] {
            assert!(parse_name(bad, rome).is_none(), "{bad}");
        }
    }
}
