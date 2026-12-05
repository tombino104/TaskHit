use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use std::path::PathBuf;
use taskhit_server::{auth, backup, build_state, config::Config, push, router, state::AppState, themes, work};
use tower::ServiceExt;

fn app(tweak: impl FnOnce(&mut Config)) -> (Router, PathBuf) {
    let (state, dir) = state(tweak);
    (router(state), dir)
}

fn state(tweak: impl FnOnce(&mut Config)) -> (AppState, PathBuf) {
    let dir = std::env::temp_dir().join(format!("taskhit-test-{}", auth::random_hex(8)));
    let mut cfg = Config::default();
    cfg.paths.data_dir = dir.clone();
    cfg.paths.web_dir = dir.join("web");
    cfg.security.cookie_secure = false;
    tweak(&mut cfg);
    (build_state(cfg).expect("stato"), dir)
}

fn key(byte: u8) -> String { B64.encode([byte; 32]) }

async fn send(app: &Router, method: Method, uri: &str, body: Option<Value>, extra: &[(&str, &str)]) -> (StatusCode, HeaderMap, Value) {
    let mut req = Request::builder().method(method).uri(uri).header(header::HOST, "localhost");
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    let req = match body {
        Some(b) => req.header(header::CONTENT_TYPE, "application/json").body(Body::from(b.to_string())).unwrap(),
        None => req.body(Body::empty()).unwrap(),
    };
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, json)
}

fn setup_body(username: &str, auth_byte: u8) -> Value {
    json!({
        "first_name": username,
        "last_name": "Prova",
        "auth_key": key(auth_byte),
        "kdf_salt": B64.encode([9u8; 16]),
        "wrapped_key": B64.encode([5u8; 60]),
    })
}

fn cookie_of(headers: &HeaderMap) -> String {
    let raw = headers.get(header::SET_COOKIE).expect("Set-Cookie").to_str().unwrap();
    raw.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn setup_login_me_logout() {
    let (app, _dir) = app(|_| {});
    let (s, _, body) = send(&app, Method::GET, "/api/setup/status", None, &[]).await;
    assert_eq!((s, body["needs_setup"].clone()), (StatusCode::OK, json!(true)));

    let (s, h, body) = send(&app, Method::POST, "/api/setup", Some(setup_body("Lorenzo", 1)), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["user"]["role"], "admin");
    assert_eq!(body["user"]["username"], "lorenzo prova", "nome e cognome diventano la chiave d'accesso");
    let set_cookie = h.get(header::SET_COOKIE).unwrap().to_str().unwrap().to_owned();
    assert!(set_cookie.contains("HttpOnly") && set_cookie.contains("SameSite=Strict"), "{set_cookie}");

    // Il setup funziona una volta sola.
    let (s, _, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("altro", 2)), &[]).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (_, _, body) = send(&app, Method::GET, "/api/setup/status", None, &[]).await;
    assert_eq!(body["needs_setup"], json!(false));

    // La sessione creata dal setup vale.
    let (s, _, me) = send(&app, Method::GET, "/api/me", None, &[("cookie", &cookie_of(&h))]).await;
    assert_eq!((s, me["display_name"].clone()), (StatusCode::OK, json!("Lorenzo Prova")));

    // Login: chiave sbagliata, poi giusta.
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(2)})), &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, h2, body) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"LORENZO   Pròva","auth_key":key(1)})), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    assert_eq!(body["wrapped_key"], B64.encode([5u8; 60]));
    assert_eq!(body["kdf_salt"], B64.encode([9u8; 16]));
    let cookie = cookie_of(&h2);

    let (s, _, _) = send(&app, Method::GET, "/api/me", None, &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "senza cookie non si entra");
    let (s, _, _) = send(&app, Method::POST, "/api/auth/logout", Some(json!({})), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _, _) = send(&app, Method::GET, "/api/me", None, &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "dopo il logout il cookie non vale piu'");
}

#[tokio::test]
async fn setup_refused_through_tunnel_by_default() {
    let (app, _dir) = app(|_| {});
    let (s, _, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[("cf-connecting-ip", "203.0.113.9")]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    assert_eq!(s, StatusCode::OK, "dalla rete locale (senza intestazione Cloudflare) funziona");

    let (app2, _d2) = self::app(|c| c.security.allow_remote_setup = true);
    let (s, _, _) = send(&app2, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[("cf-connecting-ip", "203.0.113.9")]).await;
    assert_eq!(s, StatusCode::OK, "con allow_remote_setup il tunnel e' ammesso");
}

#[tokio::test]
async fn prelogin_does_not_reveal_which_users_exist() {
    let (app, _dir) = app(|_| {});
    send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let (s, _, real) = send(&app, Method::POST, "/api/auth/prelogin", Some(json!({"username":"lorenzo prova"})), &[]).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(real["kdf_salt"], B64.encode([9u8; 16]));
    let (_, _, a) = send(&app, Method::POST, "/api/auth/prelogin", Some(json!({"username":"fantasma prova"})), &[]).await;
    let (_, _, b) = send(&app, Method::POST, "/api/auth/prelogin", Some(json!({"username":"fantasma prova"})), &[]).await;
    assert_eq!(a["kdf_salt"], b["kdf_salt"], "il salt finto deve essere stabile");
    assert_ne!(a["kdf_salt"], real["kdf_salt"]);
    assert_eq!(B64.decode(a["kdf_salt"].as_str().unwrap()).unwrap().len(), 16, "stessa forma di un salt vero");
    // Errore identico per utente inesistente e password sbagliata.
    let (s1, _, e1) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"fantasma prova","auth_key":key(1)})), &[]).await;
    let (s2, _, e2) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(3)})), &[]).await;
    assert_eq!((s1, e1), (s2, e2));
}

#[tokio::test]
async fn login_attempts_are_rate_limited_per_user() {
    let (app, _dir) = app(|_| {});
    send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let mut last = StatusCode::OK;
    for _ in 0..6 {
        // IP diversi: il limite per nome utente scatta comunque.
        let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(7)})), &[]).await;
        last = s;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    // Anche la password giusta e' bloccata durante la pausa: un attaccante non puo' sfruttarla per indovinare.
    let (s, h, _) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(1)})), &[]).await;
    assert_eq!(s, StatusCode::TOO_MANY_REQUESTS);
    assert!(h.contains_key(header::RETRY_AFTER));
}

#[tokio::test]
async fn a_stranger_cannot_lock_out_a_classmate() {
    let (app, _dir) = app(|_| {});
    send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let login = async |auth: String, ip: &str| {
        send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":auth})), &[("cf-connecting-ip", ip)]).await.0
    };
    for _ in 0..8 {
        login(key(7), "203.0.113.50").await;
    }
    assert_eq!(login(key(7), "203.0.113.50").await, StatusCode::TOO_MANY_REQUESTS, "chi insiste viene fermato");
    assert_eq!(login(key(1), "198.51.100.77").await, StatusCode::OK, "la persona vera, da un altro indirizzo, entra");
}

#[tokio::test]
async fn per_ip_limit_applies_to_the_whole_api() {
    let (app, _dir) = app(|c| c.security.api_requests_per_minute = 5);
    let mut statuses = vec![];
    for _ in 0..7 {
        let (s, _, _) = send(&app, Method::GET, "/api/health", None, &[("cf-connecting-ip", "198.51.100.4")]).await;
        statuses.push(s);
    }
    assert_eq!(&statuses[..5], &[StatusCode::OK; 5]);
    assert_eq!(statuses[6], StatusCode::TOO_MANY_REQUESTS);
    let (s, _, _) = send(&app, Method::GET, "/api/health", None, &[("cf-connecting-ip", "198.51.100.5")]).await;
    assert_eq!(s, StatusCode::OK, "un altro IP non e' toccato");
}

#[tokio::test]
async fn a_whole_class_behind_one_address_is_not_locked_out() {
    let (app, _dir) = app(|_| {});
    send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let login = async |name: String, auth: String| {
        send(&app, Method::POST, "/api/auth/login", Some(json!({"username":name,"auth_key":auth})), &[("cf-connecting-ip", "203.0.113.20")]).await.0
    };
    // Uno smemorato viene fermato...
    for _ in 0..10 {
        login("fantasma prova".into(), key(7)).await;
    }
    // ...e dallo stesso indirizzo i compagni sbagliano ed entrano lo stesso.
    for n in ["anna", "bruno", "carla", "dario"] {
        assert_eq!(login(format!("{n} prova"), key(7)).await, StatusCode::UNAUTHORIZED);
    }
    assert_eq!(login("lorenzo prova".into(), key(1)).await, StatusCode::OK);
    for _ in 0..600 {
        let (s, _, _) = send(&app, Method::GET, "/api/health", None, &[("cf-connecting-ip", "203.0.113.20")]).await;
        assert_eq!(s, StatusCode::OK);
    }
}

#[tokio::test]
async fn each_session_has_its_own_limit() {
    let (app, _dir) = app(|c| c.security.session_requests_per_minute = 3);
    let (_, h, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let first = cookie_of(&h);
    let (_, h, _) = send(&app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(1)})), &[]).await;
    let second = cookie_of(&h);
    let me = async |cookie: &str| send(&app, Method::GET, "/api/me", None, &[("cookie", cookie)]).await.0;
    for _ in 0..3 {
        assert_eq!(me(&first).await, StatusCode::OK);
    }
    assert_eq!(me(&first).await, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(me(&second).await, StatusCode::OK, "l'altra sessione non e' toccata");
    assert_eq!(me("th_session=inventato").await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn rejects_cross_origin_writes_and_oversized_bodies() {
    let (app, _dir) = app(|_| {});
    let body = json!({"username":"lorenzo prova","auth_key":key(1)});
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(body.clone()), &[("origin", "https://evil.example")]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(body.clone()), &[("sec-fetch-site", "cross-site")]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(body), &[("origin", "http://localhost")]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "stessa origine: arriva al login");

    let big = json!({"username":"lorenzo prova","auth_key":"x".repeat(300_000)});
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(big), &[]).await;
    assert_eq!(s, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn public_url_pins_the_allowed_origin() {
    let (app, _dir) = app(|c| c.server.public_url = Some("https://taskhit.example".into()));
    let body = json!({"username":"lorenzo prova","auth_key":key(1)});
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(body.clone()), &[("origin", "http://localhost")]).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "con public_url vale solo quella origine");
    let (s, _, _) = send(&app, Method::POST, "/api/auth/login", Some(body), &[("origin", "https://taskhit.example")]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn api_hardening_headers_and_unknown_routes() {
    let (app, _dir) = app(|c| c.security.cookie_secure = true);
    let (s, h, body) = send(&app, Method::GET, "/api/health", None, &[]).await;
    assert_eq!((s, body["status"].clone()), (StatusCode::OK, json!("ok")));
    let get = |n: &str| h.get(n).map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default();
    assert!(get("content-security-policy").contains("default-src 'self'"));
    assert!(get("content-security-policy").contains("frame-ancestors 'none'"));
    // Argon2id nel browser e' WebAssembly: va consentito, senza aprire all'eval di JavaScript.
    assert!(get("content-security-policy").contains("script-src 'self' 'wasm-unsafe-eval';"));
    assert!(!get("content-security-policy").contains(" 'unsafe-eval'"));
    assert_eq!(get("x-content-type-options"), "nosniff");
    assert_eq!(get("cache-control"), "no-store");
    assert!(get("strict-transport-security").starts_with("max-age="));

    // Il service worker non va tenuto in cache da nessuno, altrimenti gli aggiornamenti tardano.
    for file in ["/sw.js", "/sw-aggiorna.js"] {
        let (_, h, _) = send(&app, Method::GET, file, None, &[]).await;
        assert_eq!(h.get("cache-control").unwrap(), "no-store", "{file}");
    }

    let (s, _, body) = send(&app, Method::GET, "/api/inesistente", None, &[]).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    assert!(body["error"].is_string(), "le API sconosciute non finiscono nell'interfaccia web");

    // Con HTTPS il cookie ha il prefisso __Host- e l'attributo Secure.
    let (_, h, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    let c = h.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(c.starts_with("__Host-th_session=") && c.contains("; Secure"), "{c}");
}

#[tokio::test]
async fn setup_rejects_malformed_keys() {
    let (app, _dir) = app(|_| {});
    for (field, bad) in [("auth_key", json!("corta")), ("kdf_salt", json!(B64.encode([1u8; 8]))), ("wrapped_key", json!("***")), ("first_name", json!("x<y"))] {
        let mut body = setup_body("lorenzo", 1);
        body[field] = bad;
        let (s, _, _) = send(&app, Method::POST, "/api/setup", Some(body), &[]).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "campo {field}");
    }
    let (_, _, st) = send(&app, Method::GET, "/api/setup/status", None, &[]).await;
    assert_eq!(st["needs_setup"], json!(true), "nessun utente creato dai tentativi falliti");
}

#[tokio::test]
async fn themes_are_seeded_validated_and_filtered() {
    let (app, dir) = app(|_| {});
    let (s, _, list) = send(&app, Method::GET, "/api/themes", None, &[]).await;
    assert_eq!(s, StatusCode::OK);
    let ids: Vec<_> = list["themes"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(ids, ["carta", "glicine", "lavagna", "quaderno"]);
    for t in list["themes"].as_array().unwrap() {
        assert!(t["chiaro"]["sfondo"].is_string() && t["scuro"]["sfondo"].is_string(), "{t}");
    }
    assert!(list["invalid"].as_array().unwrap().is_empty());

    // Un tema nuovo = un solo file nella cartella.
    let themes_dir = dir.join("themes");
    let good = std::fs::read_to_string(themes_dir.join("carta.json")).unwrap().replace("Carta", "Sabbia").replace("#F1F0EB", "#EFE6D2").replace("#6B6B73", "#5E5E66");
    std::fs::write(themes_dir.join("sabbia.json"), good).unwrap();
    // Contrasto illeggibile, nome file non valido, font con caratteri pericolosi.
    let low = std::fs::read_to_string(themes_dir.join("carta.json")).unwrap().replace("#17171B", "#E0E0DA");
    std::fs::write(themes_dir.join("illeggibile.json"), low).unwrap();
    std::fs::write(themes_dir.join("Nome Brutto.json"), "{}").unwrap();
    let evil = std::fs::read_to_string(themes_dir.join("carta.json")).unwrap().replace("Geist Mono", "x\"; } body { display:none");
    std::fs::write(themes_dir.join("font-strano.json"), evil).unwrap();
    // Solo chiaro (formato precedente) e solo una delle due sezioni.
    std::fs::write(themes_dir.join("solo-chiaro.json"), include_str!("../themes-precedenti/carta.json")).unwrap();
    let mut half: serde_json::Value = serde_json::from_str(include_str!("../themes-default/carta.json")).unwrap();
    half.as_object_mut().unwrap().remove("scuro");
    std::fs::write(themes_dir.join("a-meta.json"), half.to_string()).unwrap();

    let (_, _, list) = send(&app, Method::GET, "/api/themes", None, &[]).await;
    let ids: Vec<_> = list["themes"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_owned()).collect();
    assert!(ids.contains(&"sabbia".to_owned()), "{ids:?}");
    assert!(!ids.contains(&"illeggibile".to_owned()) && !ids.contains(&"font-strano".to_owned()));
    let invalid: Vec<_> = list["invalid"].as_array().unwrap().iter().map(|i| i["file"].as_str().unwrap().to_owned()).collect();
    assert_eq!(invalid.len(), 5, "{invalid:?}");
}

#[test]
fn old_default_themes_are_upgraded_without_losing_edits() {
    let dir = std::env::temp_dir().join(format!("taskhit-temi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("carta.json"), include_str!("../themes-precedenti/carta.json")).unwrap();
    std::fs::write(dir.join("notte.json"), include_str!("../themes-precedenti/notte.json")).unwrap();
    let edited = include_str!("../themes-precedenti/lavagna.json").replace("Lavagna", "La mia lavagna");
    std::fs::write(dir.join("lavagna.json"), &edited).unwrap();

    themes::prepare_dir(&dir).unwrap();
    themes::prepare_dir(&dir).unwrap(); // ripeterlo non cambia nulla

    let list = themes::load_dir(&dir);
    let ids: Vec<_> = list.themes.iter().map(|t| t.id.as_str()).collect();
    // «quaderno» era stato tolto dall'admin: non ricompare. «glicine» è nuovo e arriva.
    assert_eq!(ids, ["carta", "glicine", "lavagna"]);

    // Cancellato dall'admin, al riavvio resta cancellato.
    std::fs::remove_file(dir.join("glicine.json")).unwrap();
    themes::prepare_dir(&dir).unwrap();
    assert!(!dir.join("glicine.json").exists());
    assert!(list.invalid.is_empty(), "{:?}", list.invalid);
    assert!(!dir.join("notte.json").exists());
    assert_eq!(std::fs::read_to_string(dir.join("lavagna.json.vecchio")).unwrap(), edited);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn default_themes_gain_the_new_colour_unless_edited() {
    let dir = std::env::temp_dir().join(format!("taskhit-colore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let togli = |body: &str, chiave: &str| body.lines().filter(|l| !l.contains(chiave)).collect::<Vec<_>>().join("\n").replace("\",\n  }", "\"\n  }");
    let senza = |body: &str| togli(&togli(body, "\"corsi\""), "\"nuovo\"");
    let carta = include_str!("../themes-default/carta.json");
    std::fs::write(dir.join("carta.json"), senza(carta)).unwrap();
    let mio = senza(include_str!("../themes-default/lavagna.json")).replace("Lavagna", "La mia lavagna");
    std::fs::write(dir.join("lavagna.json"), &mio).unwrap();
    std::fs::write(dir.join("buio.json"), carta.replace("#8F9EFF", "#401000")).unwrap();
    let glicine = include_str!("../themes-default/glicine.json");
    std::fs::write(dir.join("glicine.json"), togli(glicine, "\"corsi\"").replace("#C78BE8", "#5FCFAE").replace("#E0B6F7", "#A4E8D2")).unwrap();

    // Chi ha gia' "nuovo" ma non ancora "corsi".
    let quaderno = include_str!("../themes-default/quaderno.json");
    std::fs::write(dir.join("quaderno.json"), togli(quaderno, "\"corsi\"")).unwrap();
    std::fs::write(dir.join("fioco.json"), carta.replace("#B4530F", "#E8E4DC")).unwrap();

    themes::prepare_dir(&dir).unwrap();

    assert_eq!(std::fs::read_to_string(dir.join("quaderno.json")).unwrap(), quaderno);
    assert_eq!(std::fs::read_to_string(dir.join("carta.json")).unwrap(), carta);
    assert_eq!(std::fs::read_to_string(dir.join("glicine.json")).unwrap(), glicine);
    assert_eq!(std::fs::read_to_string(dir.join("lavagna.json")).unwrap(), mio);
    let list = themes::load_dir(&dir);
    assert!(list.themes.iter().any(|t| t.id == "lavagna"), "senza il colore il tema resta valido");
    assert_eq!(list.invalid.iter().map(|i| i.file.as_str()).collect::<Vec<_>>(), ["buio.json", "fioco.json"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn languages_are_listed_and_folder_files_add_or_override() {
    let (app, dir) = app(|_| {});
    let (s, _, list) = send(&app, Method::GET, "/api/languages", None, &[]).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(list["languages"], serde_json::json!([{ "id": "en", "nome": "English" }]));

    let folder = dir.join("languages");
    std::fs::write(folder.join("fr.json"), r#"{ "nome": "Français", "testi": { "Salva": "Enregistrer" } }"#).unwrap();
    // Un file con la stessa sigla ritocca solo i testi che contiene.
    std::fs::write(folder.join("en.json"), r#"{ "nome": "English", "testi": { "Salva": "Keep" } }"#).unwrap();
    std::fs::write(folder.join("de.json"), "non e' json").unwrap();
    std::fs::write(folder.join("Brutto Nome.json"), r#"{ "nome": "x", "testi": {} }"#).unwrap();

    let (_, _, list) = send(&app, Method::GET, "/api/languages", None, &[]).await;
    let ids: Vec<_> = list["languages"].as_array().unwrap().iter().map(|l| l["id"].as_str().unwrap().to_owned()).collect();
    assert_eq!(ids, ["en", "fr"]);
    assert_eq!(list["invalid"].as_array().unwrap().len(), 2);
    let (_, _, en) = send(&app, Method::GET, "/api/languages/en", None, &[]).await;
    assert_eq!((en["testi"]["Salva"].as_str(), en["testi"]["Annulla"].as_str()), (Some("Keep"), Some("Cancel")));
    let (s, _, _) = send(&app, Method::GET, "/api/languages/de", None, &[]).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&app, Method::GET, "/api/languages/..%2Fsecrets", None, &[]).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[test]
fn contrast_matches_wcag_reference_values() {
    assert!((themes::contrast("#000000", "#FFFFFF").unwrap() - 21.0).abs() < 0.01);
    assert!((themes::contrast("#777777", "#FFFFFF").unwrap() - 4.48).abs() < 0.05);
    assert!(themes::contrast("rosso", "#FFFFFF").is_none());
}

#[tokio::test]
async fn data_survives_restart_and_migrations_are_idempotent() {
    let dir = std::env::temp_dir().join(format!("taskhit-test-{}", auth::random_hex(8)));
    let make = || {
        let mut cfg = Config::default();
        cfg.paths.data_dir = dir.clone();
        cfg.security.cookie_secure = false;
        router(build_state(cfg).unwrap())
    };
    let first = make();
    send(&first, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    drop(first);
    let second = make(); // secondo avvio sulla stessa cartella: stesse chiavi, stesso database
    let (_, _, st) = send(&second, Method::GET, "/api/setup/status", None, &[]).await;
    assert_eq!(st["needs_setup"], json!(false));
    let (s, _, _) = send(&second, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(1)})), &[]).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn web_fallback_serves_app_routes_but_404s_missing_files() {
    let (app, dir) = app(|_| {});
    let web = dir.join("web");
    std::fs::create_dir_all(web.join("assets")).unwrap();
    std::fs::write(web.join("index.html"), "<!doctype html><title>TaskHit</title>").unwrap();
    std::fs::write(web.join("assets/app.js"), "console.log(1)").unwrap();

    let get = |uri: &'static str| {
        let app = app.clone();
        async move {
            let res = app.oneshot(Request::builder().uri(uri).header(header::HOST, "localhost").body(Body::empty()).unwrap()).await.unwrap();
            let (s, h) = (res.status(), res.headers().clone());
            let body = String::from_utf8_lossy(&res.into_body().collect().await.unwrap().to_bytes()).into_owned();
            (s, h, body)
        }
    };
    let (s, _, b) = get("/").await;
    assert!(s == StatusCode::OK && b.contains("TaskHit"));
    let (s, h, b) = get("/calendario/2026-11").await;
    assert!(s == StatusCode::OK && b.contains("TaskHit"), "le rotte dell'app ricadono su index.html");
    assert!(h[header::CONTENT_TYPE].to_str().unwrap().starts_with("text/html"));
    let (s, _, b) = get("/assets/app.js").await;
    assert!(s == StatusCode::OK && b.contains("console.log"));
    let (s, _, _) = get("/assets/mancante.js").await;
    assert_eq!(s, StatusCode::NOT_FOUND, "un asset mancante non deve diventare HTML");
    let (s, _, b) = get("/assets/%2e%2e/%2e%2e/etc/passwd").await;
    assert!(!b.contains("root:"), "nessuna uscita dalla cartella web ({s})");
}

// --- Calendario, ruoli, proposte, inviti ---

/// Admin + una classe + un utente per ogni ruolo indicato; restituisce i cookie.
struct Classe {
    state: AppState,
    app: Router,
    admin: String,
    group: String,
}

impl Classe {
    async fn nuova() -> Self {
        Self::con(|_| {}).await
    }

    async fn con(cambia: impl FnOnce(&mut Config)) -> Self {
        let (state, _dir) = state(|c| {
            c.security.api_requests_per_minute = 10_000;
            c.security.login_attempts_per_minute_ip = 1_000;
            c.security.login_attempts_per_minute_user = 50;
            cambia(c);
        });
        let app = router(state.clone());
        let (_, h, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("admin", 1)), &[]).await;
        let admin = cookie_of(&h);
        let (s, _, g) = send(&app, Method::POST, "/api/groups", Some(json!({"name":"4B","kind":"classe"})), &[("cookie", &admin)]).await;
        assert_eq!(s, StatusCode::OK, "{g}");
        Self { state, app, admin, group: g["id"].as_str().unwrap().to_owned() }
    }

    async fn get(&self, uri: &str, cookie: &str) -> (StatusCode, Value) {
        let (s, _, b) = send(&self.app, Method::GET, uri, None, &[("cookie", cookie)]).await;
        (s, b)
    }

    async fn post(&self, uri: &str, body: Value, cookie: &str) -> (StatusCode, Value) {
        let (s, _, b) = send(&self.app, Method::POST, uri, Some(body), &[("cookie", cookie)]).await;
        (s, b)
    }

    /// Entra con un codice invito, viene accettato, riceve il ruolo. Restituisce (id, cookie).
    async fn iscrivi(&self, username: &str, role: &str, byte: u8) -> (String, String) {
        let (_, inv) = self.post("/api/invites", json!({"group_id": self.group}), &self.admin).await;
        let mut body = setup_body(username, byte);
        body["code"] = inv["code"].clone();
        let (s, _, b) = send(&self.app, Method::POST, "/api/join", Some(body), &[]).await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let (_, list) = self.get("/api/users", &self.admin).await;
        let id = list["pending"][0]["id"].as_str().unwrap().to_owned();
        self.post(&format!("/api/users/{id}/accept"), json!({}), &self.admin).await;
        let (s, _, b) = send(&self.app, Method::PATCH, &format!("/api/users/{id}"), Some(json!({"role": role})), &[("cookie", &self.admin)]).await;
        assert_eq!(s, StatusCode::OK, "{b}");
        let (s, h, b) = send(&self.app, Method::POST, "/api/auth/login", Some(json!({"username":format!("{username} Prova"),"auth_key":key(byte)})), &[]).await;
        assert_eq!(s, StatusCode::OK, "{b}");
        (id, cookie_of(&h))
    }

    fn evento(&self, title: &str) -> Value {
        json!({"visibility":"public","data":{"group_id": self.group, "title": title, "starts_at": 1_795_500_000, "ends_at": 1_795_506_600}})
    }

    async fn eventi(&self, cookie: &str) -> Vec<Value> {
        let (s, b) = self.get("/api/events", cookie).await;
        assert_eq!(s, StatusCode::OK, "{b}");
        b["events"].as_array().unwrap().clone()
    }
}

#[tokio::test]
async fn invites_require_admin_approval() {
    let c = Classe::nuova().await;
    let (_, inv) = c.post("/api/invites", json!({"group_id": c.group}), &c.admin).await;
    let code = inv["code"].as_str().unwrap().to_owned();

    let mut body = setup_body("anna", 4);
    body["code"] = json!("AAAAAAAAA");
    let (s, _, _) = send(&c.app, Method::POST, "/api/join", Some(body.clone()), &[]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "codice inventato");
    // Il codice si accetta anche in minuscolo e con i trattini.
    body["code"] = json!(format!("{}-{}-{}", &code[..3], &code[3..6], &code[6..]).to_lowercase());
    let (s, _, b) = send(&c.app, Method::POST, "/api/join", Some(body.clone()), &[]).await;
    assert_eq!(s, StatusCode::OK, "{b}");

    let login = json!({"username":"anna prova","auth_key":key(4)});
    let (s, h, b) = send(&c.app, Method::POST, "/api/auth/login", Some(login.clone()), &[]).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{b}");
    assert!(!h.contains_key(header::SET_COOKIE), "nessuna sessione prima dell'approvazione");

    let (_, list) = c.get("/api/users", &c.admin).await;
    assert_eq!(list["users"].as_array().unwrap().len(), 1);
    let id = list["pending"][0]["id"].as_str().unwrap().to_owned();
    let (s, _) = c.post(&format!("/api/users/{id}/accept"), json!({}), &c.admin).await;
    assert_eq!(s, StatusCode::OK);
    let (s, h, b) = send(&c.app, Method::POST, "/api/auth/login", Some(login), &[]).await;
    assert_eq!((s, b["user"]["role"].clone()), (StatusCode::OK, json!("alunno")), "chi entra con un codice e' alunno");
    let anna = cookie_of(&h);
    let (_, meta) = c.get("/api/meta", &anna).await;
    assert_eq!(meta["groups"][0]["name"], "4B");
    assert_eq!(meta["tags"].as_array().unwrap().len(), 7, "materie di partenza");
    assert_eq!(meta["labels"].as_array().unwrap().len(), 9);

    // Un codice revocato non vale piu'.
    let (_, invs) = c.get("/api/invites", &c.admin).await;
    let iid = invs["invites"][0]["id"].as_str().unwrap().to_owned();
    c.post(&format!("/api/invites/{iid}/revoke"), json!({}), &c.admin).await;
    body["first_name"] = json!("bruno");
    let (s, _, _) = send(&c.app, Method::POST, "/api/join", Some(body), &[]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Le operazioni di amministrazione sono solo dell'admin.
    for (uri, body) in [("/api/groups", json!({"name":"x","kind":"gruppo"})), ("/api/invites", json!({"group_id": c.group})), ("/api/labels", json!({"name":"x"}))] {
        let (s, _) = c.post(uri, body, &anna).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{uri}");
    }
    for uri in ["/api/users", "/api/invites", "/api/admin/status"] {
        assert_eq!(c.get(uri, &anna).await.0, StatusCode::FORBIDDEN, "{uri}");
    }
}

#[tokio::test]
async fn admin_cannot_demote_or_disable_themselves() {
    let c = Classe::nuova().await;
    let (_, me) = c.get("/api/me", &c.admin).await;
    let uri = format!("/api/users/{}", me["id"].as_str().unwrap());
    for body in [json!({"role":"alunno"}), json!({"disabled":true})] {
        let (s, _, _) = send(&c.app, Method::PATCH, &uri, Some(body), &[("cookie", &c.admin)]).await;
        assert_eq!(s, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn public_events_follow_roles_and_fill_the_inbox() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, alunno) = c.iscrivi("anna", "alunno", 3).await;

    let (s, b) = c.post("/api/events", c.evento("Limiti"), &alunno).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{b}");

    let (s, b) = c.post("/api/events", c.evento("Limiti"), &rap).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("published")));
    let id = b["id"].as_str().unwrap().to_owned();
    let seen = c.eventi(&alunno).await;
    assert_eq!(seen[0]["data"]["title"], "Limiti");
    assert_eq!(seen[0]["created_by"]["role"], "rappresentante");

    let (_, inbox) = c.get("/api/inbox", &alunno).await;
    assert_eq!((inbox["unread"].clone(), inbox["items"][0]["kind"].clone()), (json!(1), json!("added")));
    let (_, own) = c.get("/api/inbox", &rap).await;
    assert_eq!(own["unread"], 0, "chi scrive non si autonotifica");

    // Revisione vecchia: conflitto, niente sovrascritture silenziose.
    let mut data = seen[0]["data"].clone();
    data["title"] = json!("Limiti e continuita'");
    let uri = format!("/api/events/{id}");
    let (s, _, b) = send(&c.app, Method::PUT, &uri, Some(json!({"rev":1,"data":data})), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, _, _) = send(&c.app, Method::PUT, &uri, Some(json!({"rev":1,"data":data})), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _, _) = send(&c.app, Method::PUT, &uri, Some(json!({"rev":2,"data":data})), &[("cookie", &alunno)]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    let (_, inbox) = c.get("/api/inbox", &alunno).await;
    assert_eq!(inbox["items"][0]["payload"]["changes"]["title"], json!(["Limiti", "Limiti e continuita'"]));
    c.post("/api/inbox/read", json!({}), &alunno).await;
    assert_eq!(c.get("/api/inbox", &alunno).await.1["unread"], 0);
    let one = format!("/api/inbox/{}/read", inbox["items"][0]["id"].as_str().unwrap());
    assert_eq!(c.post(&one, json!({"read": false}), &alunno).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &alunno).await.1["unread"], 1);
    assert_eq!(c.post(&one, json!({"read": false}), &rap).await.0, StatusCode::NOT_FOUND);
    assert_eq!(c.post(&one, json!({"read": true}), &alunno).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &alunno).await.1["unread"], 0);

    // Aprire l'evento segna le sue notizie, solo a chi lo apre.
    assert_eq!(c.post(&one, json!({"read": false}), &alunno).await.0, StatusCode::OK);
    assert_eq!(c.post(&format!("/api/inbox/events/{id}/read"), json!({}), &rap).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &alunno).await.1["unread"], 1);
    assert_eq!(c.post(&format!("/api/inbox/events/{id}/read"), json!({}), &alunno).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &alunno).await.1["unread"], 0);
    assert_eq!(c.post("/api/inbox/clear", json!({}), &alunno).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &alunno).await.1["items"], json!([]));

    let (s, _) = c.post(&format!("{uri}/delete"), json!({"rev":2}), &alunno).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = c.post(&format!("{uri}/delete"), json!({"rev":2}), &rap).await;
    assert_eq!(s, StatusCode::OK);
    assert!(c.eventi(&alunno).await.is_empty());
    assert_eq!(c.get("/api/inbox", &alunno).await.1["items"][0]["kind"], "deleted");
}

#[tokio::test]
async fn nerd_changes_wait_for_approval() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, nerd) = c.iscrivi("luca", "nerd", 3).await;
    let (_, alunno) = c.iscrivi("anna", "alunno", 4).await;

    let (s, b) = c.post("/api/events", c.evento("VLAN"), &nerd).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("proposed")));
    let pid = b["id"].as_str().unwrap().to_owned();
    assert!(c.eventi(&alunno).await.is_empty(), "una proposta non e' visibile alla classe");
    assert_eq!(c.get("/api/inbox", &rap).await.1["to_approve"], 1);

    let decide = format!("/api/proposals/{pid}/decide");
    for who in [&nerd, &alunno] {
        let (s, _) = c.post(&decide, json!({"approve":true}), who).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "nessuno approva senza averne il ruolo");
    }
    let (s, b) = c.post(&decide, json!({"approve":true}), &rap).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, _) = c.post(&decide, json!({"approve":false}), &rap).await;
    assert_eq!(s, StatusCode::CONFLICT, "si decide una volta sola");

    let ev = c.eventi(&alunno).await.remove(0);
    assert_eq!((ev["created_by"]["name"].clone(), ev["approved_by"].is_string()), (json!("luca Prova"), true));
    assert_eq!(c.get("/api/inbox", &nerd).await.1["items"][0]["payload"]["outcome"], "approved");
    let id = ev["id"].as_str().unwrap().to_owned();

    // Una proposta superata da una modifica piu' recente non si puo' approvare.
    let mut data = ev["data"].clone();
    data["title"] = json!("VLAN e routing");
    let (s, _, b) = send(&c.app, Method::PUT, &format!("/api/events/{id}"), Some(json!({"rev":1,"data":data,"note":"spostata"})), &[("cookie", &nerd)]).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("proposed")));
    data["title"] = json!("Routing");
    send(&c.app, Method::PUT, &format!("/api/events/{id}"), Some(json!({"rev":1,"data":data})), &[("cookie", &rap)]).await;
    let (_, list) = c.get("/api/proposals", &rap).await;
    assert_eq!(list["proposals"][0]["stale"], true);
    let stale = format!("/api/proposals/{}/decide", list["proposals"][0]["id"].as_str().unwrap());
    assert_eq!(c.post(&stale, json!({"approve":true}), &rap).await.0, StatusCode::CONFLICT);
    assert_eq!(c.post(&stale, json!({"approve":false}), &rap).await.0, StatusCode::OK);

    // Eliminazione proposta e approvata.
    let (s, b) = c.post(&format!("/api/events/{id}/delete"), json!({"rev":2,"note":"annullata"}), &nerd).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("proposed")));
    assert_eq!(c.eventi(&alunno).await.len(), 1);
    let (_, list) = c.get("/api/proposals", &rap).await;
    let del = format!("/api/proposals/{}/decide", list["proposals"][0]["id"].as_str().unwrap());
    assert_eq!(c.post(&del, json!({"approve":true}), &rap).await.0, StatusCode::OK);
    assert!(c.eventi(&alunno).await.is_empty());
}

#[tokio::test]
async fn private_events_are_opaque_and_owner_only() {
    let c = Classe::nuova().await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    let id = "0123456789abcdef0123456789abcdef";
    let blob = B64.encode([7u8; 80]);

    let (s, _) = c.post("/api/events", json!({"visibility":"private","id":id,"data":{"group_id":c.group,"title":"x","starts_at":1}}), &anna).await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "un privato non puo' portare campi in chiaro");
    let (s, b) = c.post("/api/events", json!({"visibility":"private","id":id,"payload":blob}), &anna).await;
    assert_eq!(s, StatusCode::OK, "{b}");

    assert_eq!(c.eventi(&anna).await[0]["payload"], json!(blob));
    assert!(c.eventi(&c.admin).await.is_empty(), "nemmeno l'admin lo riceve");
    let uri = format!("/api/events/{id}");
    assert_eq!(c.get(&format!("{uri}/history"), &c.admin).await.0, StatusCode::FORBIDDEN);
    let (s, _) = c.post(&format!("{uri}/delete"), json!({"rev":1}), &c.admin).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert_eq!(c.get("/api/inbox", &c.admin).await.1["items"].as_array().unwrap().len(), 0, "nessuna notifica");

    let (s, _) = c.post(&format!("{uri}/delete"), json!({"rev":1}), &anna).await;
    assert_eq!(s, StatusCode::OK);
    assert!(c.eventi(&anna).await.is_empty());
}

#[tokio::test]
async fn groups_isolate_public_events() {
    let c = Classe::nuova().await;
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, g) = c.post("/api/groups", json!({"name":"Corso reti","kind":"gruppo"}), &c.admin).await;
    let altro = g["id"].as_str().unwrap().to_owned();
    let body = json!({"visibility":"public","data":{"group_id":altro,"title":"Modulo 3","starts_at":1_795_500_000}});
    assert_eq!(c.post("/api/events", body.clone(), &rap).await.0, StatusCode::FORBIDDEN);
    let (mid, marco) = c.iscrivi("marco", "rappresentante", 3).await;
    send(&c.app, Method::PATCH, &format!("/api/users/{mid}"), Some(json!({"group_ids":[altro]})), &[("cookie", &c.admin)]).await;
    let (s, made) = c.post("/api/events", body, &marco).await;
    assert_eq!(s, StatusCode::OK, "{made}");
    assert!(c.eventi(&rap).await.is_empty(), "chi non fa parte del gruppo non vede l'evento");
    let uri = format!("/api/events/{}/history", made["id"].as_str().unwrap());
    assert_eq!(c.get(&uri, &rap).await.0, StatusCode::NOT_FOUND);

    send(&c.app, Method::PATCH, &format!("/api/users/{rid}"), Some(json!({"group_ids":[c.group, altro]})), &[("cookie", &c.admin)]).await;
    assert_eq!(c.eventi(&rap).await.len(), 1);
    // Un account disattivato perde subito la sessione.
    send(&c.app, Method::PATCH, &format!("/api/users/{rid}"), Some(json!({"disabled":true})), &[("cookie", &c.admin)]).await;
    assert_eq!(c.get("/api/events", &rap).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn event_fields_are_validated() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let ok = c.evento("Prova")["data"].clone();
    for (field, bad) in [
        ("title", json!("   ")),
        ("ends_at", json!(1_795_400_000)),
        ("group_id", json!("0123456789abcdef0123456789abcdef")),
        ("tag_id", json!("inesistente")),
        ("sub_kind", json!("teorica")),
        ("alerts", json!(["domani"])),
    ] {
        let mut data = ok.clone();
        data[field] = bad;
        let (s, b) = c.post("/api/events", json!({"visibility":"public","data":data}), &rap).await;
        assert_eq!(s, StatusCode::BAD_REQUEST, "campo {field}: {b}");
    }
    let (s, _) = c.post("/api/tags", json!({"name":"Fisica","color":"red"}), &rap).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_admin_runs_the_server_and_stays_out_of_the_class() {
    let c = Classe::nuova().await;
    let (_, me) = c.get("/api/me", &c.admin).await;
    let admin_id = me["id"].as_str().unwrap().to_owned();
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, nerd) = c.iscrivi("luca", "nerd", 3).await;

    // Non compare tra i membri, nemmeno del gruppo che ha creato.
    let (_, meta) = c.get("/api/meta", &rap).await;
    let members = meta["groups"][0]["members"].as_array().unwrap();
    assert!(members.len() == 2 && members.iter().all(|m| m["role"] != "admin"), "{members:?}");
    let (_, meta) = c.get("/api/meta", &c.admin).await;
    assert_eq!(meta["groups"][0]["mine"], false, "vede il gruppo per gestirlo, senza farne parte");

    // Niente eventi, materie, tipi o proposte.
    let private = json!({"visibility":"private","id":"0123456789abcdef0123456789abcdef","payload":B64.encode([7u8; 80])});
    for (uri, body) in [
        ("/api/events", c.evento("No")),
        ("/api/events", private),
        ("/api/tags", json!({"name":"Fisica","color":"#112233"})),
        ("/api/labels", json!({"name":"Gita"})),
    ] {
        let (s, b) = c.post(uri, body, &c.admin).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{uri}: {b}");
    }
    let (_, made) = c.post("/api/events", c.evento("Compito"), &rap).await;
    assert!(c.eventi(&c.admin).await.is_empty(), "il calendario non e' affare dell'admin");
    let (s, _) = c.post(&format!("/api/events/{}/delete", made["id"].as_str().unwrap()), json!({"rev":1}), &c.admin).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (_, proposal) = c.post("/api/events", c.evento("Gita"), &nerd).await;
    let decide = format!("/api/proposals/{}/decide", proposal["id"].as_str().unwrap());
    assert_eq!(c.post(&decide, json!({"approve":true}), &c.admin).await.0, StatusCode::FORBIDDEN);
    assert!(c.get("/api/proposals", &c.admin).await.1["proposals"].as_array().unwrap().is_empty());
    assert!(c.get("/api/inbox", &c.admin).await.1["items"].as_array().unwrap().is_empty(), "nessuna notifica sugli eventi");

    // Non puo' essere l'alunno di un evento.
    let mut body = c.evento("Interrogazione");
    body["data"]["subject_id"] = json!(admin_id);
    assert_eq!(c.post("/api/events", body, &rap).await.0, StatusCode::BAD_REQUEST);

    // Il rappresentante cura i contenuti della classe.
    for (uri, body) in [("/api/tags", json!({"name":"Fisica","color":"#112233"})), ("/api/labels", json!({"name":"Gita"}))] {
        assert_eq!(c.post(uri, body, &rap).await.0, StatusCode::OK, "{uri}");
    }
    // I plugin: l'admin li mette a disposizione, il rappresentante li usa nella sua classe.
    let (server, class) = (json!({"scope":"instance","enabled":false}), json!({"scope":"class","group_id":c.group,"enabled":false}));
    for (body, who, want) in [
        (&server, &nerd, StatusCode::FORBIDDEN),
        (&server, &rap, StatusCode::FORBIDDEN),
        (&class, &nerd, StatusCode::FORBIDDEN),
        (&class, &c.admin, StatusCode::FORBIDDEN),
        (&class, &rap, StatusCode::OK),
        (&server, &c.admin, StatusCode::OK),
    ] {
        let (s, _, b) = send(&c.app, Method::PUT, "/api/plugins/grafico", Some(body.clone()), &[("cookie", who)]).await;
        assert_eq!(s, want, "{body}: {b}");
    }
    let on = json!({"scope":"class","group_id":c.group,"enabled":true});
    let (s, _, _) = send(&c.app, Method::PUT, "/api/plugins/grafico", Some(on), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::CONFLICT, "quello che l'admin non offre non si accende");

    // Chi diventa admin esce dalla classe, anche se la richiesta indica ancora i gruppi.
    let (s, _, _) = send(&c.app, Method::PATCH, &format!("/api/users/{rid}"), Some(json!({"role":"admin","group_ids":[c.group]})), &[("cookie", &c.admin)]).await;
    assert_eq!(s, StatusCode::OK);
    let (_, list) = c.get("/api/users", &c.admin).await;
    let giulia = list["users"].as_array().unwrap().iter().find(|u| u["id"] == rid.as_str()).unwrap().clone();
    assert_eq!(giulia["group_ids"], json!([]));
    assert!(c.eventi(&rap).await.is_empty());
}

#[tokio::test]
async fn representatives_manage_invites_and_groups_of_their_own_class_only() {
    let c = Classe::nuova().await;
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, altra) = c.post("/api/groups", json!({"name":"5C","kind":"classe"}), &c.admin).await;
    let altra = altra["id"].as_str().unwrap().to_owned();
    let (_, fuori) = c.post("/api/invites", json!({"group_id": altra}), &c.admin).await;
    let mut estraneo = setup_body("estraneo", 8);
    estraneo["code"] = fuori["code"].clone();
    send(&c.app, Method::POST, "/api/join", Some(estraneo), &[]).await;
    let (_, list) = c.get("/api/users", &c.admin).await;
    let estraneo = list["pending"][0]["id"].as_str().unwrap().to_owned();

    // Inviti: solo per la propria classe; richieste di altre classi invisibili.
    assert_eq!(c.post("/api/invites", json!({"group_id": altra}), &rap).await.0, StatusCode::FORBIDDEN);
    let (s, inv) = c.post("/api/invites", json!({"group_id": c.group}), &rap).await;
    assert_eq!(s, StatusCode::OK, "{inv}");
    let (_, invs) = c.get("/api/invites", &rap).await;
    assert!(invs["invites"].as_array().unwrap().iter().all(|i| i["group_id"] == c.group.as_str()), "{invs}");
    let (_, all) = c.get("/api/invites", &c.admin).await;
    let foreign = all["invites"].as_array().unwrap().iter().find(|i| i["group_id"] == altra.as_str()).unwrap()["id"].as_str().unwrap().to_owned();
    assert_eq!(c.post(&format!("/api/invites/{foreign}/revoke"), json!({}), &rap).await.0, StatusCode::NOT_FOUND);
    for action in ["accept", "reject"] {
        assert_eq!(c.post(&format!("/api/users/{estraneo}/{action}"), json!({}), &rap).await.0, StatusCode::NOT_FOUND, "{action}");
    }
    assert!(c.get("/api/users", &rap).await.1["pending"].as_array().unwrap().is_empty());

    // Accetta chi chiede di entrare nella sua classe.
    let mut body = setup_body("bruno", 4);
    body["code"] = inv["code"].clone();
    send(&c.app, Method::POST, "/api/join", Some(body), &[]).await;
    assert_eq!(c.get("/api/meta", &rap).await.1["pending"], 1);
    let (_, list) = c.get("/api/users", &rap).await;
    assert!(list["users"].as_array().unwrap().is_empty(), "la gestione delle persone resta all'admin");
    let bruno = list["pending"][0]["id"].as_str().unwrap().to_owned();
    assert_eq!(c.post(&format!("/api/users/{bruno}/accept"), json!({}), &rap).await.0, StatusCode::OK);
    let (s, _, _) = send(&c.app, Method::PATCH, &format!("/api/users/{aid}"), Some(json!({"role":"nerd"})), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::OK, "il rappresentante nomina i nerd della sua classe");
    let ruolo = async |id: &str, body: serde_json::Value, who: &str| send(&c.app, Method::PATCH, &format!("/api/users/{id}"), Some(body), &[("cookie", who)]).await.0;
    assert_eq!(c.get("/api/me", &anna).await.1["role"], "nerd");
    assert_eq!(ruolo(&aid, json!({"role":"alunno"}), &anna).await, StatusCode::FORBIDDEN, "un nerd non cambia ruoli");
    assert_eq!(ruolo(&aid, json!({"role":"alunno"}), &rap).await, StatusCode::OK);
    for body in [json!({"role":"rappresentante"}), json!({"role":"admin"}), json!({}), json!({"disabled":true}), json!({"role":"nerd","group_ids":[]})] {
        assert_eq!(ruolo(&aid, body.clone(), &rap).await, StatusCode::FORBIDDEN, "{body}");
    }
    assert_eq!(ruolo(&rid, json!({"role":"alunno"}), &rap).await, StatusCode::FORBIDDEN, "nemmeno il proprio");
    let (cid, _) = c.iscrivi("carlo", "alunno", 6).await;
    ruolo(&cid, json!({"group_ids":[altra]}), &c.admin).await;
    assert_eq!(ruolo(&cid, json!({"role":"nerd"}), &rap).await, StatusCode::NOT_FOUND, "di un'altra classe");

    // Gruppi: solo dentro la propria classe.
    for body in [
        json!({"name":"x","kind":"classe"}),
        json!({"name":"x","kind":"gruppo"}),
        json!({"name":"x","kind":"gruppo","parent_id":altra}),
    ] {
        assert_eq!(c.post("/api/groups", body.clone(), &rap).await.0, StatusCode::FORBIDDEN, "{body}");
    }
    let nuovo = json!({"name":"Laboratorio","kind":"gruppo","parent_id":c.group});
    assert_eq!(c.post("/api/groups", nuovo.clone(), &anna).await.0, StatusCode::FORBIDDEN);
    let (s, g) = c.post("/api/groups", nuovo, &rap).await;
    assert_eq!(s, StatusCode::OK, "{g}");
    let lab = g["id"].as_str().unwrap().to_owned();
    let uri = format!("/api/groups/{lab}/members");
    let put = |uri: String, ids: Value, cookie: String| {
        let app = c.app.clone();
        async move { send(&app, Method::PUT, &uri, Some(json!({"user_ids": ids})), &[("cookie", &cookie)]).await.0 }
    };
    assert_eq!(put(uri.clone(), json!([rid, estraneo]), rap.clone()).await, StatusCode::BAD_REQUEST, "solo compagni di classe");
    assert_eq!(put(uri.clone(), json!([rid, aid]), anna.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(put(uri.clone(), json!([rid, aid]), rap.clone()).await, StatusCode::OK);
    assert_eq!(put(format!("/api/groups/{}/members", c.group), json!([rid]), rap.clone()).await, StatusCode::FORBIDDEN, "la classe la gestisce l'admin");
    assert_eq!(put(format!("/api/groups/{altra}/members"), json!([]), rap.clone()).await, StatusCode::NOT_FOUND);
    let (_, meta) = c.get("/api/meta", &anna).await;
    assert_eq!(meta["groups"].as_array().unwrap().len(), 2, "{meta}");

    // Chi esce dalla classe esce anche dai suoi gruppi.
    send(&c.app, Method::PATCH, &format!("/api/users/{aid}"), Some(json!({"group_ids":[altra, lab]})), &[("cookie", &c.admin)]).await;
    let (_, meta) = c.get("/api/meta", &anna).await;
    let names: Vec<_> = meta["groups"].as_array().unwrap().iter().map(|g| g["name"].clone()).collect();
    assert_eq!(names, [json!("5C")]);
}

#[tokio::test]
async fn work_groups_are_temporary_private_and_led_by_their_leader() {
    let dir = std::env::temp_dir().join(format!("taskhit-test-{}", auth::random_hex(8)));
    let mut cfg = Config::default();
    cfg.paths.data_dir = dir.clone();
    cfg.security.cookie_secure = false;
    cfg.security.api_requests_per_minute = 10_000;
    cfg.security.login_attempts_per_minute_ip = 1_000;
    let state = build_state(cfg).unwrap();
    let app = router(state.clone());
    let (_, h, _) = send(&app, Method::POST, "/api/setup", Some(setup_body("admin", 1)), &[]).await;
    let admin = cookie_of(&h);
    let (_, _, g) = send(&app, Method::POST, "/api/groups", Some(json!({"name":"4B","kind":"classe"})), &[("cookie", &admin)]).await;
    let c = Classe { state: state.clone(), app: app.clone(), admin, group: g["id"].as_str().unwrap().to_owned() };
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (lid, luca) = c.iscrivi("luca", "alunno", 4).await;
    let (_, fuori) = c.iscrivi("marco", "rappresentante", 5).await;

    let body = |groups: Value, days: i64| json!({"class_id": c.group, "activity": "Ricerca", "days": days, "groups": groups});
    let uno = json!([{"name":"Gruppo 1","member_ids":[aid, lid],"leader_id":aid}]);
    for who in [&anna, &c.admin] {
        assert_eq!(c.post("/api/work-groups", body(uno.clone(), 10), who).await.0, StatusCode::FORBIDDEN, "li creano i rappresentanti");
    }
    for bad in [
        body(uno.clone(), 91),
        body(uno.clone(), 0),
        body(json!([]), 10),
        body(json!([{"name":"x","member_ids":[],"leader_id":aid}]), 10),
        body(json!([{"name":"x","member_ids":[aid],"leader_id":lid}]), 10),
        body(json!([{"name":"x","member_ids":[aid],"leader_id":aid},{"name":"y","member_ids":[aid],"leader_id":aid}]), 10),
        body(json!([{"name":"x","member_ids":["0123456789abcdef0123456789abcdef"],"leader_id":"0123456789abcdef0123456789abcdef"}]), 10),
    ] {
        assert_eq!(c.post("/api/work-groups", bad.clone(), &rap).await.0, StatusCode::BAD_REQUEST, "{bad}");
    }
    let (s, made) = c.post("/api/work-groups", body(uno.clone(), 10), &rap).await;
    assert_eq!(s, StatusCode::OK, "{made}");
    let wid = made["ids"][0].as_str().unwrap().to_owned();
    let (s, again) = c.post("/api/work-groups", body(uno, 10), &rap).await;
    assert_eq!(s, StatusCode::OK, "stesso nome: si distingue da solo. {again}");

    let find = |meta: &Value, id: &str| meta["groups"].as_array().unwrap().iter().find(|g| g["id"] == id).cloned();
    let (_, meta) = c.get("/api/meta", &anna).await;
    let seen = find(&meta, &wid).expect("la capogruppo lo vede");
    assert_eq!((seen["work"]["leader_id"].clone(), seen["work"]["can_manage"].clone()), (json!(aid), json!(true)));
    assert!(find(&c.get("/api/meta", &c.admin).await.1, &wid).is_none(), "l'admin non c'entra");
    assert_eq!(c.post("/api/invites", json!({"group_id": wid}), &c.admin).await.0, StatusCode::BAD_REQUEST);

    // Eventi: il capogruppo pubblica, gli altri propongono a lui; fuori dal gruppo non si vede nulla.
    let event = json!({"visibility":"public","data":{"group_id": wid, "title": "Fonti", "starts_at": 1_795_500_000}});
    let (s, b) = c.post("/api/events", event.clone(), &anna).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("published")), "{b}");
    let eid = b["id"].as_str().unwrap().to_owned();
    let (s, p) = c.post("/api/events", event.clone(), &luca).await;
    assert_eq!((s, p["status"].clone()), (StatusCode::OK, json!("proposed")), "{p}");
    let decide = format!("/api/proposals/{}/decide", p["id"].as_str().unwrap());
    for outside in [&rap, &fuori] {
        assert!(c.eventi(outside).await.is_empty(), "nemmeno i rappresentanti esterni al gruppo");
        assert_eq!(c.get(&format!("/api/events/{eid}/history"), outside).await.0, StatusCode::NOT_FOUND);
        assert!(c.get("/api/proposals", outside).await.1["proposals"].as_array().unwrap().is_empty());
        assert_eq!(c.post(&decide, json!({"approve":true}), outside).await.0, StatusCode::NOT_FOUND);
        assert!(c.get("/api/inbox", outside).await.1["items"].as_array().unwrap().is_empty());
    }
    assert_eq!(c.post("/api/events", event.clone(), &rap).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&decide, json!({"approve":true}), &luca).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.get("/api/inbox", &anna).await.1["to_approve"], 1);
    assert_eq!(c.get("/api/proposals", &anna).await.1["proposals"][0]["can_decide"], true);
    assert_eq!(c.get("/api/proposals", &luca).await.1["proposals"][0]["can_decide"], false);
    assert_eq!(c.post(&decide, json!({"approve":true}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.eventi(&luca).await.len(), 2);

    // Un evento non passa dal gruppo di lavoro alla classe.
    let moved = json!({"rev":1,"data":{"group_id": c.group, "title": "Fonti", "starts_at": 1_795_500_000}});
    let (s, _, _) = send(&c.app, Method::PUT, &format!("/api/events/{eid}"), Some(moved), &[("cookie", &anna)]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // Gestione: capogruppo e rappresentante; il ruolo si puo' passare.
    let uri = format!("/api/work-groups/{wid}");
    let put = |who: String, body: Value, uri: String| {
        let app = c.app.clone();
        async move { send(&app, Method::PUT, &uri, Some(body), &[("cookie", &who)]).await.0 }
    };
    assert_eq!(put(luca.clone(), json!({"member_ids":[lid],"leader_id":lid}), uri.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(put(fuori.clone(), json!({"member_ids":[lid],"leader_id":lid}), uri.clone()).await, StatusCode::OK, "anche l'altro rappresentante della classe");
    assert_eq!(put(anna.clone(), json!({"member_ids":[aid, lid],"leader_id":aid}), uri.clone()).await, StatusCode::NOT_FOUND, "chi e' uscito non lo gestisce");
    assert_eq!(put(rap.clone(), json!({"member_ids":[aid, lid, rid],"leader_id":aid}), uri.clone()).await, StatusCode::OK);
    assert_eq!(put(anna.clone(), json!({"member_ids":[aid, lid, rid],"leader_id":lid}), uri.clone()).await, StatusCode::OK, "passa il ruolo");
    assert_eq!(c.post(&format!("{uri}/delete"), json!({}), &luca).await.0, StatusCode::FORBIDDEN, "il capogruppo chiude, non elimina");

    // L'admin puo' cambiare i gruppi di una persona senza toccare quelli di lavoro.
    send(&c.app, Method::PATCH, &format!("/api/users/{aid}"), Some(json!({"group_ids":[c.group]})), &[("cookie", &c.admin)]).await;
    assert!(find(&c.get("/api/meta", &anna).await.1, &wid).is_some());

    // Durata: mai oltre 90 giorni in tutto.
    assert_eq!(c.post(&format!("{uri}/extend"), json!({"days":81}), &luca).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post(&format!("{uri}/extend"), json!({"days":80}), &luca).await.0, StatusCode::OK);

    // Chiuso: sola lettura, proposte annullate; dopo 30 giorni sparisce con i suoi eventi.
    let (_, p) = c.post("/api/events", event.clone(), &anna).await;
    assert_eq!(p["status"], "proposed");
    assert_eq!(c.post(&format!("{uri}/close"), json!({}), &luca).await.0, StatusCode::OK);
    assert!(c.get("/api/proposals", &anna).await.1["proposals"].as_array().unwrap().is_empty());
    assert_eq!(c.eventi(&anna).await.len(), 2, "si consulta ancora");
    assert_eq!(c.post("/api/events", event.clone(), &luca).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&format!("/api/events/{eid}/delete"), json!({"rev":1}), &luca).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&format!("{uri}/extend"), json!({"days":1}), &rap).await.0, StatusCode::CONFLICT);
    assert_eq!(work::purge_expired(&state).await.unwrap(), 0, "non ancora");
    let later = taskhit_server::ratelimit::now_secs() as i64 + (work::GRACE_DAYS + 1) * 86_400;
    assert_eq!(state.db.run(move |db| work::purge(db, later)).await.unwrap(), 1, "solo quello chiuso: l'altro scade piu' avanti");
    assert!(find(&c.get("/api/meta", &anna).await.1, &wid).is_none());
    assert!(c.eventi(&anna).await.is_empty());

    // Chi lascia la classe lascia i gruppi di lavoro.
    let other = again["ids"][0].as_str().unwrap().to_owned();
    send(&c.app, Method::PATCH, &format!("/api/users/{aid}"), Some(json!({"group_ids":[]})), &[("cookie", &c.admin)]).await;
    let left = find(&c.get("/api/meta", &rap).await.1, &other).unwrap();
    assert_eq!((left["work"]["leader_id"].clone(), left["members"].as_array().unwrap().len()), (Value::Null, 1));
    assert_eq!(c.post(&format!("/api/work-groups/{other}/delete"), json!({}), &rap).await.0, StatusCode::OK);
}

#[tokio::test]
async fn people_sign_in_with_name_and_surname() {
    let c = Classe::nuova().await;
    let mut body = setup_body("Niccolò", 3);
    body["last_name"] = json!("  D'Amico  ");
    let (_, inv) = c.post("/api/invites", json!({"group_id": c.group}), &c.admin).await;
    body["code"] = inv["code"].clone();
    assert_eq!(send(&c.app, Method::POST, "/api/join", Some(body.clone()), &[]).await.0, StatusCode::OK);
    body["first_name"] = json!("niccolo");
    body["last_name"] = json!("damico");
    assert_eq!(send(&c.app, Method::POST, "/api/join", Some(body.clone()), &[]).await.0, StatusCode::CONFLICT, "accenti e apostrofi non distinguono");
    body["first_name"] = json!("n1ccolo");
    assert_eq!(send(&c.app, Method::POST, "/api/join", Some(body), &[]).await.0, StatusCode::BAD_REQUEST);
    let (_, list) = c.get("/api/users", &c.admin).await;
    assert_eq!(list["pending"][0]["display_name"], "Niccolò D'Amico");
    let id = list["pending"][0]["id"].as_str().unwrap().to_owned();
    c.post(&format!("/api/users/{id}/accept"), json!({}), &c.admin).await;
    let (s, h, b) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"NICCOLO  D’Amico","auth_key":key(3)})), &[]).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let cookie = cookie_of(&h);

    // Il proprio nome non si cambia da soli: lo corregge chi gestisce la classe, e si entra col nome nuovo.
    let headers = [("cookie", cookie.as_str())];
    let patch = |body: Value| send(&c.app, Method::PATCH, "/api/me", Some(body), &headers);
    assert_eq!(patch(json!({"first_name":"Nico","last_name":"Amico"})).await.0, StatusCode::FORBIDDEN);
    assert_eq!(patch(json!({"first_name":"Niccolò","last_name":"D'Amico"})).await.0, StatusCode::OK, "lo stesso nome non cambia nulla");
    let uri = format!("/api/users/{id}");
    let rename = async |body: Value| send(&c.app, Method::PATCH, &uri, Some(body), &[("cookie", &c.admin)]).await;
    assert_eq!(rename(json!({"first_name":"admin","last_name":"Prova"})).await.0, StatusCode::CONFLICT);
    assert_eq!(rename(json!({"first_name":"Nico"})).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(rename(json!({"first_name":"Nico","last_name":"Amico"})).await.0, StatusCode::OK);
    let (s, _, _) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"nico amico","auth_key":key(3)})), &[]).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn moderation_suspends_expels_and_asks_for_a_new_name() {
    let c = Classe::nuova().await;
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (bid, _) = c.iscrivi("bruno", "alunno", 4).await;
    let (_, nerd) = c.iscrivi("luca", "nerd", 5).await;
    let act = |who: String, id: String, body: Value| {
        let app = c.app.clone();
        async move { send(&app, Method::POST, &format!("/api/users/{id}/sanction"), Some(body), &[("cookie", &who)]).await.0 }
    };
    let (_, me) = c.get("/api/me", &c.admin).await;
    let admin_id = me["id"].as_str().unwrap().to_owned();
    let stop = json!({"action":"sospendi","tags":["comportamento"],"reason":"Messaggi offensivi","days":2});

    assert_eq!(act(nerd.clone(), aid.clone(), stop.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(act(rap.clone(), admin_id, stop.clone()).await, StatusCode::NOT_FOUND, "l'admin non e' in classe");
    assert_eq!(act(rap.clone(), rid.clone(), stop.clone()).await, StatusCode::FORBIDDEN, "non se stessi");
    assert_eq!(act(rap.clone(), aid.clone(), json!({"action":"sospendi"})).await, StatusCode::BAD_REQUEST, "serve un motivo");
    assert_eq!(act(rap.clone(), aid.clone(), json!({"action":"sospendi","tags":["boh"]})).await, StatusCode::BAD_REQUEST);
    assert_eq!(act(rap.clone(), aid.clone(), stop.clone()).await, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::UNAUTHORIZED, "la sessione cade");

    let login = |byte: u8| json!({"username":"anna prova","auth_key":key(byte)});
    let (s, _, b) = send(&c.app, Method::POST, "/api/auth/login", Some(login(9)), &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "senza password non si scopre nulla: {b}");
    let (s, h, b) = send(&c.app, Method::POST, "/api/auth/login", Some(login(3)), &[]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(!h.contains_key(header::SET_COOKIE));
    assert_eq!((b["blocked"]["kind"].clone(), b["blocked"]["reason"].clone(), b["blocked"]["tags"][0].clone()), (json!("sospeso"), json!("Messaggi offensivi"), json!("comportamento")));
    assert!(b["blocked"]["until"].is_i64());
    let (_, list) = c.get("/api/moderation", &rap).await;
    assert!(list["users"].as_array().unwrap().iter().any(|u| u["id"] == aid.as_str() && u["block"]["kind"] == "sospeso"), "{list}");
    assert_eq!(act(rap.clone(), aid.clone(), json!({"action":"riattiva"})).await, StatusCode::OK);
    let (s, h, _) = send(&c.app, Method::POST, "/api/auth/login", Some(login(3)), &[]).await;
    assert_eq!(s, StatusCode::OK);
    let anna = cookie_of(&h);

    // Un blocco dell'admin non lo tocca il rappresentante.
    assert_eq!(act(c.admin.clone(), aid.clone(), json!({"action":"sospendi","tags":["altro"]})).await, StatusCode::OK);
    assert_eq!(act(rap.clone(), aid.clone(), json!({"action":"riattiva"})).await, StatusCode::FORBIDDEN);
    assert_eq!(act(c.admin.clone(), aid.clone(), json!({"action":"riattiva"})).await, StatusCode::OK);
    let (_, h, _) = send(&c.app, Method::POST, "/api/auth/login", Some(login(3)), &[]).await;
    let anna2 = cookie_of(&h);
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::UNAUTHORIZED);

    // Nome da cambiare: fino ad allora si legge soltanto.
    assert_eq!(act(rap.clone(), aid.clone(), json!({"action":"nome","tags":["nome"]})).await, StatusCode::OK);
    let (s, me) = c.get("/api/me", &anna2).await;
    assert_eq!((s, me["rename_request"]["tags"][0].clone()), (StatusCode::OK, json!("nome")));
    let blob = json!({"visibility":"private","id":"0123456789abcdef0123456789abcdef","payload":B64.encode([7u8; 80])});
    assert_eq!(c.post("/api/events", blob.clone(), &anna2).await.0, StatusCode::FORBIDDEN);
    let headers = [("cookie", anna2.as_str())];
    let patch = |body: Value| send(&c.app, Method::PATCH, "/api/me", Some(body), &headers);
    assert_eq!(patch(json!({"first_name":"Anna","last_name":"Prova"})).await.0, StatusCode::BAD_REQUEST, "lo stesso nome non basta");
    assert_eq!(patch(json!({"first_name":"Annalisa","last_name":"Prova"})).await.0, StatusCode::OK);
    assert_eq!(c.post("/api/events", blob, &anna2).await.0, StatusCode::OK);

    // Espulsione: fuori dalla classe e bloccato, con il motivo.
    assert_eq!(act(rap.clone(), bid.clone(), json!({"action":"espelli","reason":"Account falso"})).await, StatusCode::OK);
    let (s, _, b) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"bruno prova","auth_key":key(4)})), &[]).await;
    assert_eq!((s, b["blocked"]["kind"].clone()), (StatusCode::FORBIDDEN, json!("espulso")));
    let (_, meta) = c.get("/api/meta", &rap).await;
    assert!(meta["groups"][0]["members"].as_array().unwrap().iter().all(|m| m["id"] != bid.as_str()));
    assert_eq!(act(rap.clone(), bid.clone(), json!({"action":"riattiva"})).await, StatusCode::OK, "l'espulsione si annulla");
    let (_, meta) = c.get("/api/meta", &rap).await;
    assert!(meta["groups"][0]["members"].as_array().unwrap().iter().any(|m| m["id"] == bid.as_str()), "torna in classe");
    let (s, _, _) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"bruno prova","auth_key":key(4)})), &[]).await;
    assert_eq!(s, StatusCode::OK);

    // Anche la richiesta di cambiare nome si ritira.
    assert_eq!(act(rap.clone(), bid.clone(), json!({"action":"annulla_nome"})).await, StatusCode::BAD_REQUEST);
    assert_eq!(act(rap.clone(), bid.clone(), json!({"action":"nome","tags":["nome"]})).await, StatusCode::OK);
    assert_eq!(act(rap.clone(), bid.clone(), json!({"action":"annulla_nome"})).await, StatusCode::OK);
}

#[tokio::test]
async fn expulsions_by_a_representative_need_the_other_representatives() {
    let c = Classe::nuova().await;
    let (_, giulia) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, marco) = c.iscrivi("marco", "rappresentante", 6).await;
    let (bid, _) = c.iscrivi("bruno", "alunno", 4).await;
    let (_, carla) = c.iscrivi("carla", "alunno", 5).await;
    let espelli = json!({"action":"espelli","reason":"Account falso"});
    let uri = |id: &str| format!("/api/users/{id}/sanction");
    let (s, b) = c.post(&uri(&bid), espelli.clone(), &giulia).await;
    assert_eq!((s, b["pending"].clone()), (StatusCode::OK, json!(true)));
    assert_eq!(c.post(&uri(&bid), espelli.clone(), &marco).await.0, StatusCode::CONFLICT, "una richiesta alla volta");
    let (_, meta) = c.get("/api/meta", &giulia).await;
    assert!(meta["groups"][0]["members"].as_array().unwrap().iter().any(|m| m["id"] == bid.as_str()), "per ora e' ancora in classe");

    let (_, list) = c.get("/api/moderation", &marco).await;
    let r = &list["requests"][0];
    assert_eq!((r["approvals"].clone(), r["needed"].clone(), r["can_approve"].clone(), r["mine"].clone()), (json!(1), json!(2), json!(true), json!(false)));
    let rid = r["id"].as_str().unwrap().to_owned();
    let decide = format!("/api/moderation/requests/{rid}/decide");
    let (_, theirs) = c.get("/api/moderation", &giulia).await;
    assert_eq!(theirs["requests"][0]["can_approve"], json!(false), "chi ha chiesto ha gia' approvato");
    // Un alunno non decide; marco rifiuta e la richiesta cade.
    assert_eq!(c.post(&decide, json!({"approve":true}), &carla).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&decide, json!({"approve":false}), &marco).await.0, StatusCode::OK);
    assert!(c.get("/api/moderation", &marco).await.1["requests"].as_array().unwrap().is_empty());

    // Nuova richiesta: all'approvazione di marco l'espulsione avviene.
    assert_eq!(c.post(&uri(&bid), espelli, &giulia).await.0, StatusCode::OK);
    let (_, list) = c.get("/api/moderation", &marco).await;
    let rid = list["requests"][0]["id"].as_str().unwrap().to_owned();
    let (s, b) = c.post(&format!("/api/moderation/requests/{rid}/decide"), json!({"approve":true}), &marco).await;
    assert_eq!((s, b["expelled"].clone()), (StatusCode::OK, json!(true)));
    let (s, _, b) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"bruno prova","auth_key":key(4)})), &[]).await;
    assert_eq!((s, b["blocked"]["kind"].clone()), (StatusCode::FORBIDDEN, json!("espulso")));
}

#[tokio::test]
async fn temporary_suspensions_end_by_themselves() {
    let c = Classe::nuova().await;
    let (aid, _) = c.iscrivi("anna", "alunno", 3).await;
    let uri = format!("/api/users/{aid}/sanction");
    assert_eq!(c.post(&uri, json!({"action":"sospendi","tags":["altro"],"days":0}), &c.admin).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post(&uri, json!({"action":"sospendi","tags":["altro"],"days":1}), &c.admin).await.0, StatusCode::OK);
    let now = taskhit_server::ratelimit::now_secs() as i64;
    let (_, list) = c.get("/api/moderation", &c.admin).await;
    let until = list["users"].as_array().unwrap().iter().find(|u| u["id"] == aid.as_str()).unwrap()["block"]["until"].as_i64().unwrap();
    assert!((until - now - 86_400).abs() < 60, "{until}");
}

#[tokio::test]
async fn photos_are_checked_and_seen_only_by_classmates() {
    let c = Classe::nuova().await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, bruno) = c.iscrivi("bruno", "alunno", 4).await;
    let (_, other) = c.post("/api/groups", json!({"name":"5C","kind":"classe"}), &c.admin).await;
    let (cid, carla) = c.iscrivi("carla", "alunno", 5).await;
    send(&c.app, Method::PATCH, &format!("/api/users/{cid}"), Some(json!({"group_ids":[other["id"]]})), &[("cookie", &c.admin)]).await;
    let headers = [("cookie", anna.as_str())];
    let put = |data: Vec<u8>| send(&c.app, Method::PUT, "/api/me/photo", Some(json!({"data": B64.encode(data)})), &headers);
    assert_eq!(put(b"<svg onload=alert(1)>".to_vec()).await.0, StatusCode::BAD_REQUEST);
    let mut big = vec![0xFF, 0xD8, 0xFF];
    big.resize(160_000, 0);
    assert_eq!(put(big).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(put(vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3]).await.0, StatusCode::OK);

    let uri = format!("/api/users/{aid}/photo");
    let req = Request::builder().uri(&uri).header(header::HOST, "localhost").header("cookie", &bruno).body(Body::empty()).unwrap();
    let res = c.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()[header::CONTENT_TYPE], "image/jpeg");
    assert!(res.headers()[header::CACHE_CONTROL].to_str().unwrap().starts_with("private"));
    assert_eq!(c.get(&uri, &carla).await.0, StatusCode::NOT_FOUND, "di un'altra classe");
    assert_eq!(send(&c.app, Method::GET, &uri, None, &[]).await.0, StatusCode::UNAUTHORIZED);
    let (_, meta) = c.get("/api/meta", &bruno).await;
    assert!(meta["groups"][0]["members"].as_array().unwrap().iter().any(|m| m["id"] == aid.as_str() && m["photo"].is_i64()));

    assert_eq!(c.post(&format!("/api/users/{aid}/sanction"), json!({"action":"foto"}), &c.admin).await.0, StatusCode::OK);
    assert_eq!(c.get(&uri, &bruno).await.0, StatusCode::NOT_FOUND);
}

// --- Backup e ripristino ---------------------------------------------------------------------

async fn send_bytes(app: &Router, uri: &str, bytes: Vec<u8>, extra: &[(&str, &str)]) -> (StatusCode, Value) {
    let mut req = Request::builder().method(Method::POST).uri(uri).header(header::HOST, "localhost").header(header::CONTENT_TYPE, "application/octet-stream");
    for (k, v) in extra {
        req = req.header(*k, *v);
    }
    let res = app.clone().oneshot(req.body(Body::from(bytes)).unwrap()).await.unwrap();
    let status = res.status();
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

async fn download(app: &Router, name: &str, cookie: &str) -> (StatusCode, Vec<u8>) {
    let req = Request::builder().uri(format!("/api/backups/{name}")).header(header::HOST, "localhost").header("cookie", cookie).body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    (status, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

async fn admin_cookie(app: &Router) -> String {
    let (s, h, body) = send(app, Method::POST, "/api/setup", Some(setup_body("lorenzo", 1)), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    cookie_of(&h)
}

/// Dati di prova per i backup: gruppi, che l'admin puo' creare.
async fn group_names(app: &Router, cookie: &str) -> Vec<String> {
    let (s, _, meta) = send(app, Method::GET, "/api/meta", None, &[("cookie", cookie)]).await;
    assert_eq!(s, StatusCode::OK, "{meta}");
    meta["groups"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_owned()).collect()
}

async fn add_group(app: &Router, cookie: &str, name: &str) {
    let (s, _, body) = send(app, Method::POST, "/api/groups", Some(json!({"name": name, "kind": "gruppo"})), &[("cookie", cookie)]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
}

async fn backup_now(app: &Router, cookie: &str) -> String {
    let (s, _, item) = send(app, Method::POST, "/api/backups", Some(json!({})), &[("cookie", cookie)]).await;
    assert_eq!(s, StatusCode::OK, "{item}");
    item["name"].as_str().unwrap().to_owned()
}

async fn login_cookie(app: &Router) -> String {
    let (s, h, body) = send(app, Method::POST, "/api/auth/login", Some(json!({"username":"lorenzo prova","auth_key":key(1)})), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    cookie_of(&h)
}

#[tokio::test]
async fn backup_and_restore_bring_data_back() {
    let (app, dir) = app(|_| {});
    let cookie = admin_cookie(&app).await;
    add_group(&app, &cookie, "Prima").await;
    std::fs::write(dir.join("themes/mio.json"), b"{\"nome\":\"Mio\"}").unwrap();
    std::fs::write(dir.join("languages/fr.json"), br#"{"nome":"Francais","testi":{}}"#).unwrap();
    let name = backup_now(&app, &cookie).await;
    add_group(&app, &cookie, "Dopo").await;
    std::fs::remove_file(dir.join("themes/mio.json")).unwrap();
    std::fs::remove_file(dir.join("languages/fr.json")).unwrap();

    // Senza la password giusta non si ripristina nulla.
    let uri = format!("/api/backups/{name}/restore");
    let (s, _, _) = send(&app, Method::POST, &uri, Some(json!({"auth_key":key(9)})), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    assert!(group_names(&app, &cookie).await.contains(&"Dopo".to_owned()));

    let (s, _, body) = send(&app, Method::POST, &uri, Some(json!({"auth_key":key(1)})), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    let (s, _, _) = send(&app, Method::GET, "/api/me", None, &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "dopo il ripristino si accede di nuovo");

    let cookie = login_cookie(&app).await;
    let tags = group_names(&app, &cookie).await;
    assert!(tags.contains(&"Prima".to_owned()) && !tags.contains(&"Dopo".to_owned()), "{tags:?}");
    assert!(dir.join("themes/mio.json").exists(), "tornano anche i temi");
    assert!(dir.join("languages/fr.json").exists(), "e le lingue");
    // La copia di sicurezza contiene lo stato di prima del ripristino, e il database resta scrivibile.
    let (_, _, list) = send(&app, Method::GET, "/api/backups", None, &[("cookie", &cookie)]).await;
    assert!(list["items"].as_array().unwrap().iter().any(|i| i["name"] == body["safety"] && i["kind"] == "sicurezza"), "{list}");
    add_group(&app, &cookie, "Ancora").await;
    let leftovers = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(".lavoro-")).count();
    assert_eq!(leftovers, 0, "nessun file di lavoro con le chiavi lasciato in giro");
}

#[tokio::test]
async fn a_downloaded_backup_restores_a_fresh_install() {
    let (old, _d1) = app(|_| {});
    let cookie = admin_cookie(&old).await;
    add_group(&old, &cookie, "Salvata").await;
    let name = backup_now(&old, &cookie).await;
    let (s, bytes) = download(&old, &name, &cookie).await;
    assert_eq!(s, StatusCode::OK);
    // Con SQLCipher anche la copia dentro l'archivio deve essere cifrata (senza, e' SQLite in chiaro).
    let plain = bytes.windows(15).any(|w| w == b"SQLite format 3");
    assert_eq!(plain, !cfg!(feature = "sqlcipher"));

    // Installazione nuova, con chiavi diverse. Dal tunnel non si puo'.
    let (new, dir) = app(|_| {});
    let (s, _) = send_bytes(&new, "/api/setup/restore", bytes.clone(), &[("cf-connecting-ip", "203.0.113.9")]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = send_bytes(&new, "/api/setup/restore", b"non un backup".to_vec(), &[]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, body) = send_bytes(&new, "/api/setup/restore", bytes.clone(), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    let cookie = login_cookie(&new).await;
    assert!(group_names(&new, &cookie).await.contains(&"Salvata".to_owned()));
    let (s, _) = send_bytes(&new, "/api/setup/restore", bytes.clone(), &[]).await;
    assert_eq!(s, StatusCode::CONFLICT, "solo su un'installazione vuota");

    // Dopo un riavvio il database ripristinato si apre con la chiave di questa installazione.
    drop(new);
    let mut cfg = Config::default();
    cfg.paths.data_dir = dir;
    cfg.security.cookie_secure = false;
    let again = router(build_state(cfg).expect("riapertura"));
    let cookie = login_cookie(&again).await;
    assert!(group_names(&again, &cookie).await.contains(&"Salvata".to_owned()));
    let (s, item) = send_bytes(&again, "/api/backups/upload", bytes, &[("cookie", &cookie)]).await;
    assert_eq!((s, item["kind"].clone()), (StatusCode::OK, json!("caricato")), "{item}");
}

#[tokio::test]
async fn backups_are_for_the_admin_only_and_names_cannot_escape() {
    let (app, _dir) = app(|_| {});
    let cookie = admin_cookie(&app).await;
    let name = backup_now(&app, &cookie).await;
    for (method, uri) in [(Method::GET, "/api/backups".to_owned()), (Method::GET, format!("/api/backups/{name}")), (Method::POST, "/api/backups".to_owned())] {
        let (s, _, _) = send(&app, method, &uri, None, &[]).await;
        assert_eq!(s, StatusCode::UNAUTHORIZED, "{uri}");
    }
    let (s, _) = send_bytes(&app, "/api/backups/upload", vec![0; 10], &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = download(&app, "..%2Fsecrets%2Fdb.key", &cookie).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&app, Method::POST, &format!("/api/backups/{name}/delete"), Some(json!({})), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::OK);
    let (s, _) = download(&app, &name, &cookie).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn automatic_backups_run_once_per_slot_keep_the_newest_and_are_copied_outside() {
    let outside = std::env::temp_dir().join(format!("taskhit-copie-{}", auth::random_hex(8)));
    std::fs::create_dir_all(&outside).unwrap();
    let dir = std::env::temp_dir().join(format!("taskhit-test-{}", auth::random_hex(8)));
    let mut cfg = Config::default();
    cfg.paths.data_dir = dir.clone();
    cfg.paths.backup_copy_dir = Some(outside.clone());
    cfg.security.cookie_secure = false;
    let state = build_state(cfg).unwrap();
    let app = router(state.clone());

    assert!(backup::run_due(&state).await.unwrap().is_none(), "senza utenti non c'e' nulla da salvare");
    let cookie = admin_cookie(&app).await;
    let first = backup::run_due(&state).await.unwrap().expect("il primo parte subito");
    assert!(backup::run_due(&state).await.unwrap().is_none(), "uno solo per orario programmato");
    assert!(outside.join(&first.name).is_file());

    let bad = json!({"enabled": true, "days": [], "time": "03:00", "keep": 2});
    let (s, _, _) = send(&app, Method::PUT, "/api/backups/settings", Some(bad), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let good = json!({"enabled": false, "days": [1, 5], "time": "18:30", "keep": 2});
    let (s, _, body) = send(&app, Method::PUT, "/api/backups/settings", Some(good), &[("cookie", &cookie)]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    for _ in 0..3 {
        backup_now(&app, &cookie).await;
    }
    let (_, _, list) = send(&app, Method::GET, "/api/backups", None, &[("cookie", &cookie)]).await;
    assert_eq!(list["items"].as_array().unwrap().len(), 2, "{list}");
    assert_eq!(list["next"], Value::Null, "spenti: nessun prossimo orario");
    assert_eq!(list["copy"]["latest_copied"], json!(true));
}

// --- Eliminazione degli account ---

#[tokio::test]
async fn the_admin_deletes_accounts_and_class_events_stay() {
    let c = Classe::nuova().await;
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (nid, nerd) = c.iscrivi("nico", "nerd", 4).await;

    // Un evento per la classe, uno che riguarda solo Anna, uno privato di Anna, una proposta di Nico.
    assert_eq!(c.post("/api/events", c.evento("Limiti"), &rap).await.0, StatusCode::OK);
    let mut recupero = c.evento("Recupero");
    recupero["data"]["subject_id"] = json!(aid);
    assert_eq!(c.post("/api/events", recupero, &rap).await.0, StatusCode::OK);
    assert_eq!(c.eventi(&nerd).await.len(), 2, "l'evento per una persona lo vede tutta la classe");
    let (_, inbox) = c.get("/api/inbox", &nerd).await;
    assert!(inbox["items"].as_array().unwrap().iter().any(|i| i["payload"]["event"]["subject_id"] == aid.as_str()));
    let privato = json!({"visibility":"private","id":"0123456789abcdef0123456789abcdef","payload":B64.encode([1u8; 40])});
    assert_eq!(c.post("/api/events", privato, &anna).await.0, StatusCode::OK);
    assert_eq!(c.post("/api/events", c.evento("Proposta"), &nerd).await.0, StatusCode::OK);

    // Solo l'admin elimina, e non se stesso.
    let del = |id: &str| format!("/api/users/{id}/delete");
    let pw = json!({"auth_key": key(1)});
    assert_eq!(c.post(&del(&aid), pw.clone(), &rap).await.0, StatusCode::FORBIDDEN);
    let (_, me) = c.get("/api/me", &c.admin).await;
    assert_eq!(c.post(&del(me["id"].as_str().unwrap()), pw.clone(), &c.admin).await.0, StatusCode::FORBIDDEN);
    // Con una sessione aperta ma senza la password giusta non si elimina nessuno.
    assert_eq!(c.post(&del(&aid), json!({"auth_key": key(9)}), &c.admin).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::OK);

    for id in [&aid, &nid, &rid] {
        let (s, b) = c.post(&del(id), pw.clone(), &c.admin).await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }
    assert_eq!(c.post(&del(&aid), pw.clone(), &c.admin).await.0, StatusCode::NOT_FOUND);
    for cookie in [&anna, &nerd, &rap] {
        assert_eq!(c.get("/api/me", cookie).await.0, StatusCode::UNAUTHORIZED);
    }
    let (_, list) = c.get("/api/users", &c.admin).await;
    assert_eq!(list["users"].as_array().unwrap().len(), 1);
    assert_eq!(c.get("/api/moderation", &c.admin).await.1["users"], json!([]));
    let (s, _) = c.post(&format!("/api/users/{aid}/sanction"), json!({"action":"riattiva"}), &c.admin).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&c.app, Method::PATCH, &format!("/api/users/{aid}"), Some(json!({"disabled":false})), &[("cookie", &c.admin)]).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _, _) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"anna prova","auth_key":key(3)})), &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);

    // Il nome torna libero; chi entra vede l'evento della classe, firmato da un account eliminato.
    let (_, nuova) = c.iscrivi("anna", "rappresentante", 7).await;
    let seen = c.eventi(&nuova).await;
    assert_eq!(seen.len(), 1, "{seen:?}");
    assert_eq!(seen[0]["data"]["title"], "Limiti");
    assert_eq!(seen[0]["created_by"]["name"], "Account eliminato");
    assert_eq!(c.get("/api/proposals", &nuova).await.1["proposals"], json!([]));

    // Si elimina anche un altro admin.
    let (bid, _) = c.iscrivi("bis", "admin", 8).await;
    assert_eq!(c.post(&del(&bid), pw.clone(), &c.admin).await.0, StatusCode::OK);
}

#[tokio::test]
async fn passwords_can_be_changed_recovered_and_reset() {
    let c = Classe::nuova().await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let salt = B64.encode([8u8; 16]);
    let blob = |n: u8| B64.encode([n; 60]);
    let login = |k: u8| Some(json!({"username":"anna prova","auth_key":key(k)}));
    let entra = async |k: u8| send(&c.app, Method::POST, "/api/auth/login", login(k), &[]).await.0;

    // Un account senza prova di recupero: la registra solo chi riscrive la password.
    assert_eq!(c.get("/api/me", &anna).await.1["recovery_ready"], json!(false));
    let prova = |k: u8, blob: Option<String>| json!({"auth_key":key(k),"recovery_proof":key(40),"recovery_wrapped_key":blob});
    assert_eq!(c.post("/api/me/recovery", prova(9, Some(blob(11))), &anna).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post("/api/me/recovery", prova(3, Some(blob(11))), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.1["recovery_ready"], json!(true));

    // Cambio: serve la password attuale; le altre sessioni si chiudono, questa resta.
    let (_, h, _) = send(&c.app, Method::POST, "/api/auth/login", login(3), &[]).await;
    let altra = cookie_of(&h);
    let cambio = |old: u8| json!({"auth_key":key(old),"new_auth_key":key(4),"kdf_salt":salt,"wrapped_key":blob(12),"recovery_proof":key(40)});
    assert_eq!(c.post("/api/me/keys", json!({"auth_key":key(9)}), &anna).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post("/api/me/keys", json!({"auth_key":key(3)}), &anna).await.1["wrapped_key"], B64.encode([5u8; 60]));
    assert_eq!(c.post("/api/me/password", cambio(9), &anna).await.0, StatusCode::FORBIDDEN);
    let (s, b) = c.post("/api/me/password", cambio(3), &anna).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &altra).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(entra(3).await, StatusCode::UNAUTHORIZED);
    assert_eq!(entra(4).await, StatusCode::OK);

    let privato = json!({"visibility":"private","id":"0123456789abcdef0123456789abcdef","payload":B64.encode([1u8; 40])});
    assert_eq!(c.post("/api/events", privato, &anna).await.0, StatusCode::OK);

    // Con la chiave di recupero. Un nome inesistente riceve un blocco finto, stabile e della stessa forma.
    let start = async |chi: &str| send(&c.app, Method::POST, "/api/auth/recover/start", Some(json!({"username":chi})), &[]).await.2["recovery_wrapped_key"].clone();
    assert_eq!(start("anna prova").await, blob(11));
    let finto = start("fantasma prova").await;
    assert_eq!(finto, start("fantasma prova").await);
    assert_eq!(B64.decode(finto.as_str().unwrap()).unwrap().len(), 60);
    let recupero = |proof: u8| Some(json!({"username":"Anna Prova","recovery_proof":key(proof),"auth_key":key(6),"kdf_salt":salt,"wrapped_key":blob(13)}));
    assert_eq!(send(&c.app, Method::POST, "/api/auth/recover", recupero(41), &[]).await.0, StatusCode::FORBIDDEN);
    assert_eq!(send(&c.app, Method::POST, "/api/auth/recover", recupero(40), &[]).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::UNAUTHORIZED, "tutte le sessioni chiuse");
    let (s, h, body) = send(&c.app, Method::POST, "/api/auth/login", login(6), &[]).await;
    assert_eq!((s, body["wrapped_key"].clone()), (StatusCode::OK, json!(blob(13))));
    let anna = cookie_of(&h);
    assert_eq!(c.eventi(&anna).await.len(), 1, "gli eventi privati restano");

    // Il codice lo genera solo l'admin, e non per se stesso.
    let url = format!("/api/users/{aid}/reset-code");
    assert_eq!(c.post(&url, json!({}), &rap).await.0, StatusCode::FORBIDDEN);
    let (_, me) = c.get("/api/me", &c.admin).await;
    let mio = format!("/api/users/{}/reset-code", me["id"].as_str().unwrap());
    assert_eq!(c.post(&mio, json!({}), &c.admin).await.0, StatusCode::FORBIDDEN);
    let (s, b) = c.post(&url, json!({}), &c.admin).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let code = b["code"].as_str().unwrap().to_owned();
    let reset = |code: &str| Some(json!({"username":"anna prova","code":code,"auth_key":key(7),"kdf_salt":salt,"wrapped_key":blob(14),"recovery_wrapped_key":blob(15),"recovery_proof":key(42)}));
    assert_eq!(send(&c.app, Method::POST, "/api/auth/reset", reset("AAAAAAAAA"), &[]).await.0, StatusCode::FORBIDDEN);
    let scritto = format!("{}-{}-{}", &code[..3], &code[3..6], &code[6..]).to_lowercase();
    assert_eq!(send(&c.app, Method::POST, "/api/auth/reset", reset(&scritto), &[]).await.0, StatusCode::OK);
    assert_eq!(send(&c.app, Method::POST, "/api/auth/reset", reset(&code), &[]).await.0, StatusCode::FORBIDDEN, "vale una volta");
    assert_eq!(c.get("/api/me", &anna).await.0, StatusCode::UNAUTHORIZED);
    let (s, h, _) = send(&c.app, Method::POST, "/api/auth/login", login(7), &[]).await;
    assert_eq!(s, StatusCode::OK);
    assert!(c.eventi(&cookie_of(&h)).await.is_empty(), "gli eventi privati si cancellano");
    assert_eq!(start("anna prova").await, blob(15));
}

#[tokio::test]
async fn subjects_types_and_groups_can_be_renamed_and_deleted() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, anna) = c.iscrivi("anna", "nerd", 3).await;
    let call = |method: Method, uri: String, body: Option<Value>, cookie: String| {
        let app = c.app.clone();
        async move { send(&app, method, &uri, body, &[("cookie", &cookie)]).await.0 }
    };

    // Materie e tipi: solo il rappresentante.
    let (_, m) = c.post("/api/tags", json!({"name":"Fisca","color":"#112233"}), &rap).await;
    let (_, l) = c.post("/api/labels", json!({"name":"Gita"}), &rap).await;
    let (m, l) = (m["id"].as_str().unwrap().to_owned(), l["id"].as_str().unwrap().to_owned());
    let mu = format!("/api/tags/{m}");
    let lu = format!("/api/labels/{l}");
    let materia = json!({"name":"Fisica","color":"#445566"});
    for who in [&anna, &c.admin] {
        assert_eq!(call(Method::PATCH, mu.clone(), Some(materia.clone()), who.clone()).await, StatusCode::FORBIDDEN);
        assert_eq!(call(Method::DELETE, mu.clone(), None, who.clone()).await, StatusCode::FORBIDDEN);
        assert_eq!(call(Method::DELETE, lu.clone(), None, who.clone()).await, StatusCode::FORBIDDEN);
    }
    assert_eq!(call(Method::PATCH, mu.clone(), Some(json!({"name":"matematica","color":"#445566"})), rap.clone()).await, StatusCode::CONFLICT);
    assert_eq!(call(Method::PATCH, mu.clone(), Some(materia), rap.clone()).await, StatusCode::OK);
    assert_eq!(call(Method::PATCH, lu.clone(), Some(json!({"name":"Uscita"})), rap.clone()).await, StatusCode::OK);

    let mut evento = c.evento("Museo");
    evento["data"]["tag_id"] = json!(m);
    evento["data"]["label_id"] = json!(l);
    assert_eq!(c.post("/api/events", evento.clone(), &rap).await.0, StatusCode::OK);
    // Una proposta in attesa che cita la materia e il tipo si puo' ancora approvare dopo.
    let (s, p) = c.post("/api/events", evento, &anna).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(call(Method::DELETE, mu.clone(), None, rap.clone()).await, StatusCode::OK);
    assert_eq!(call(Method::DELETE, lu.clone(), None, rap.clone()).await, StatusCode::OK);
    assert_eq!(call(Method::DELETE, lu.clone(), None, rap.clone()).await, StatusCode::NOT_FOUND);
    let eventi = c.eventi(&rap).await;
    assert_eq!(eventi.len(), 1, "gli eventi restano");
    let (_, list) = c.get("/api/proposals", &rap).await;
    let pid = list["proposals"][0]["id"].as_str().unwrap().to_owned();
    let (s, b) = c.post(&format!("/api/proposals/{pid}/decide"), json!({"approve": true}), &rap).await;
    assert_eq!(s, StatusCode::OK, "{b}");

    // Gruppi: il rappresentante tocca solo quelli dentro la classe, l'admin tutti.
    let (_, g) = c.post("/api/groups", json!({"name":"Laboratorio","kind":"gruppo","parent_id":c.group}), &rap).await;
    let lab = g["id"].as_str().unwrap().to_owned();
    let gu = format!("/api/groups/{lab}");
    let classe = format!("/api/groups/{}", c.group);
    assert_eq!(call(Method::PATCH, gu.clone(), Some(json!({"name":"Lab"})), anna.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(call(Method::PATCH, gu.clone(), Some(json!({"name":"4b"})), rap.clone()).await, StatusCode::CONFLICT);
    assert_eq!(call(Method::PATCH, gu.clone(), Some(json!({"name":"Lab"})), rap.clone()).await, StatusCode::OK);
    assert_eq!(call(Method::PATCH, classe.clone(), Some(json!({"name":"5B"})), rap.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(call(Method::DELETE, classe.clone(), None, rap.clone()).await, StatusCode::FORBIDDEN);
    assert_eq!(call(Method::PATCH, classe.clone(), Some(json!({"name":"5B"})), c.admin.clone()).await, StatusCode::OK);
    let mut nel_lab = c.evento("Esperimento");
    nel_lab["data"]["group_id"] = json!(lab);
    assert_eq!(c.post("/api/events", nel_lab, &rap).await.0, StatusCode::OK);

    let (s, perdite) = c.get(&format!("{classe}/impact"), &c.admin).await;
    assert_eq!((s, perdite), (StatusCode::OK, json!({"events":3,"groups":1})));
    assert_eq!(call(Method::DELETE, classe.clone(), None, c.admin.clone()).await, StatusCode::OK);
    assert!(c.eventi(&rap).await.is_empty());
    assert!(c.get("/api/meta", &c.admin).await.1["groups"].as_array().unwrap().is_empty());
    assert_eq!(c.get("/api/me", &rap).await.0, StatusCode::OK, "gli account restano");
    assert_eq!(call(Method::DELETE, classe, None, c.admin.clone()).await, StatusCode::NOT_FOUND);
}

// --- Vacanze, stage e notifiche push ---

#[tokio::test]
async fn holidays_and_internships_span_whole_days() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, meta) = c.get("/api/meta", &rap).await;
    let labels = meta["labels"].as_array().unwrap();
    for name in ["Vacanze", "Stage FSL"] {
        let l = labels.iter().find(|l| l["name"] == name).unwrap_or_else(|| panic!("manca {name}"));
        assert_eq!(l["days_off"], true, "{name}");
    }
    assert!(labels.iter().all(|l| l["name"] != "FSL"));
    let vacanze = labels.iter().find(|l| l["name"] == "Vacanze").unwrap()["id"].clone();
    let mut e = c.evento("Vacanze di Natale");
    e["data"]["label_id"] = vacanze;
    e["data"]["ends_at"] = json!(1_795_500_000 + 20 * 86_400);
    assert_eq!(c.post("/api/events", e.clone(), &rap).await.0, StatusCode::OK);
    e["data"]["ends_at"] = json!(1_795_500_000 + 121 * 86_400);
    assert_eq!(c.post("/api/events", e, &rap).await.0, StatusCode::BAD_REQUEST);

    // Il rappresentante decide quali tipi lasciano a casa; senza indicarlo non cambia.
    let (_, l) = c.post("/api/labels", json!({"name":"Ponte","days_off":true}), &rap).await;
    let uri = format!("/api/labels/{}", l["id"].as_str().unwrap());
    send(&c.app, Method::PATCH, &uri, Some(json!({"name":"Ponte lungo"})), &[("cookie", &rap)]).await;
    let (_, meta) = c.get("/api/meta", &rap).await;
    assert!(meta["labels"].as_array().unwrap().iter().any(|x| x["name"] == "Ponte lungo" && x["days_off"] == true));
}

/// Chiave pubblica di un dispositivo di prova (quella dell'esempio della RFC 8291).
const DEVICE_KEY: &str = "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";

impl Classe {
    async fn put(&self, uri: &str, body: Value, cookie: &str) -> (StatusCode, Value) {
        let (s, _, b) = send(&self.app, Method::PUT, uri, Some(body), &[("cookie", cookie)]).await;
        (s, b)
    }

    /// Cio' che partirebbe all'istante `at`, dopo aver datato le novita' in attesa a un minuto prima.
    async fn pending_pushes(&self, at: i64) -> Vec<push::Delivery> {
        self.state
            .db
            .run(move |c| {
                c.execute("UPDATE inbox SET created_at = ?1 WHERE pushed_at IS NULL", [at - 60])?;
                push::collect_due(c, at)
            })
            .await
            .unwrap()
    }
}

/// Domani alle `hour`, ora di Roma.
fn tomorrow(days: u64, hour: u32) -> i64 {
    use chrono::TimeZone;
    let rome = chrono_tz::Europe::Rome;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let day = rome.timestamp_opt(now, 0).unwrap().date_naive() + chrono::Days::new(days);
    rome.from_local_datetime(&day.and_hms_opt(hour, 0, 0).unwrap()).unwrap().timestamp()
}

#[tokio::test]
async fn push_follows_the_inbox_preferences_and_quiet_hours() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    let device = json!({"endpoint":"https://web.push.apple.com/prova","p256dh":DEVICE_KEY,"auth":B64.encode([1u8; 16]),"lang":"it"});

    for bad in [json!({"endpoint":"https://192.168.1.3/x"}), json!({"p256dh":"AAAA"}), json!({"auth":"AA"})] {
        let mut body = device.clone();
        body.as_object_mut().unwrap().extend(bad.as_object().unwrap().clone());
        assert_eq!(c.put("/api/push/subscription", body, &anna).await.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(c.put("/api/push/subscription", device.clone(), &c.admin).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.put("/api/push/subscription", device.clone(), &anna).await.0, StatusCode::OK);
    let (_, status) = c.get("/api/push", &anna).await;
    assert_eq!(status["endpoint"], "https://web.push.apple.com/prova");
    assert_eq!(status["wanted"], true, "la scelta sta nell'account");
    assert_eq!(c.get("/api/push", &rap).await.1["wanted"], false);
    assert_eq!(B64.decode(status["key"].as_str().unwrap()).unwrap().len(), 65);
    assert_eq!(c.get("/api/push", &rap).await.1["key"], status["key"], "la chiave del server e' una sola");

    c.post("/api/events", c.evento("Limiti"), &rap).await;
    let sent = c.pending_pushes(tomorrow(1, 12)).await;
    assert_eq!(sent.len(), 1, "solo chi ha un dispositivo iscritto, non chi scrive");
    assert_eq!(sent[0].message.title, "Nuovo evento");
    assert!(sent[0].message.body.starts_with("Limiti · "), "{}", sent[0].message.body);
    assert!(sent[0].message.url.starts_with("/#/evento/"));
    assert!(c.pending_pushes(tomorrow(1, 12)).await.is_empty(), "una volta sola");

    // Di notte si aspetta il mattino; chi spegne «Non disturbare» riceve subito.
    c.post("/api/events", c.evento("Derivate"), &rap).await;
    assert!(c.pending_pushes(tomorrow(1, 23)).await.is_empty());
    assert_eq!(c.pending_pushes(tomorrow(2, 8)).await.len(), 1);
    let off = json!({"added":false,"changed":true,"reminders":true,"proposals":true,"quiet":false});
    assert_eq!(c.put("/api/push/prefs", off, &anna).await.0, StatusCode::OK);
    c.post("/api/events", c.evento("Integrali"), &rap).await;
    assert!(c.pending_pushes(tomorrow(1, 23)).await.is_empty(), "i nuovi eventi sono spenti");

    // Piu' novita' insieme diventano un riepilogo.
    c.put("/api/push/prefs", json!({"added":true,"changed":true,"reminders":true,"proposals":true,"quiet":true}), &anna).await;
    for n in 0..4 {
        c.post("/api/events", c.evento(&format!("Compito {n}")), &rap).await;
    }
    let sent = c.pending_pushes(tomorrow(1, 12)).await;
    assert_eq!((sent.len(), sent[0].message.url.as_str()), (1, "/#/inbox"));

    // Uscendo, il dispositivo smette di ricevere, ma la scelta resta all'account.
    c.post("/api/auth/logout", json!({}), &anna).await;
    c.post("/api/events", c.evento("Serie"), &rap).await;
    assert!(c.pending_pushes(tomorrow(1, 12)).await.is_empty());
}

#[tokio::test]
async fn reminders_ring_once_for_public_and_private_events() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (anna_id, anna) = c.iscrivi("anna", "alunno", 3).await;
    let device = json!({"endpoint":"https://fcm.googleapis.com/fcm/send/prova","p256dh":DEVICE_KEY,"auth":B64.encode([1u8; 16]),"lang":"en"});
    c.put("/api/push/subscription", device, &anna).await;

    let mut e = c.evento("Verifica");
    let start = tomorrow(3, 10);
    e["data"]["starts_at"] = json!(start);
    e["data"]["ends_at"] = json!(start + 3600);
    e["data"]["alerts"] = json!(["g1"]);
    e["data"]["subject_id"] = json!(anna_id);
    c.post("/api/events", e, &rap).await;
    assert_eq!(c.pending_pushes(tomorrow(1, 12)).await.len(), 1, "la novita'");
    assert!(c.pending_pushes(tomorrow(2, 9)).await.is_empty(), "troppo presto");
    let sent = c.pending_pushes(tomorrow(2, 10)).await;
    assert_eq!((sent.len(), sent[0].message.title.as_str()), (1, "Reminder"));
    assert!(c.pending_pushes(tomorrow(2, 11)).await.is_empty(), "una volta sola");

    let id = "0123456789abcdef0123456789abcdef";
    c.post("/api/events", json!({"visibility":"private","id":id,"payload":B64.encode([3u8; 40])}), &anna).await;
    let uri = format!("/api/events/{id}/reminders");
    assert_eq!(c.put(&uri, json!({"times":[tomorrow(1, 9)]}), &rap).await.0, StatusCode::NOT_FOUND, "solo chi lo possiede");
    assert_eq!(c.put(&uri, json!({"times":[tomorrow(1, 9)]}), &anna).await.0, StatusCode::OK);
    assert!(c.pending_pushes(tomorrow(1, 8)).await.is_empty());
    let sent = c.pending_pushes(tomorrow(1, 9)).await;
    assert_eq!((sent.len(), sent[0].message.body.as_str()), (1, "You have a private event coming up."));
    assert!(c.pending_pushes(tomorrow(1, 9)).await.is_empty());
}

#[tokio::test]
async fn representatives_announce_to_their_group_and_mention_classmates() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (anna_id, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, nerd) = c.iscrivi("nino", "nerd", 4).await;
    let new = |text: &str| json!({"group_id": c.group, "text": text, "important": false, "mentions": [anna_id]});

    for (who, cookie) in [("alunno", &anna), ("nerd", &nerd), ("admin", &c.admin)] {
        assert_eq!(c.post("/api/announcements", new("ciao"), cookie).await.0, StatusCode::FORBIDDEN, "{who}");
    }
    assert_eq!(c.post("/api/announcements", new("   "), &rap).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post("/api/announcements", new(&"x".repeat(2001)), &rap).await.0, StatusCode::BAD_REQUEST);
    let mut stranger = new("ciao");
    stranger["mentions"] = json!(["0123456789abcdef0123456789abcdef"]);
    assert_eq!(c.post("/api/announcements", stranger, &rap).await.0, StatusCode::BAD_REQUEST);

    let (s, made) = c.post("/api/announcements", new("Domani interrogato @anna Prova"), &rap).await;
    assert_eq!(s, StatusCode::OK, "{made}");
    let (_, inbox) = c.get("/api/inbox", &anna).await;
    assert_eq!((inbox["unread"].clone(), inbox["items"].as_array().unwrap().len()), (json!(1), 0), "{inbox}");
    let a = &inbox["announcements"][0];
    assert_eq!(a["text"], "Domani interrogato @anna Prova");
    assert_eq!(a["mentions"][0]["id"], json!(anna_id));
    assert_eq!((a["read"].clone(), a["can_delete"].clone()), (json!(false), json!(false)));
    let (_, own) = c.get("/api/inbox", &rap).await;
    assert_eq!((own["unread"].clone(), own["announcements"][0]["read"].clone()), (json!(0), json!(true)));
    assert_eq!(c.get("/api/inbox", &c.admin).await.1["announcements"], json!([]));
    // Chi entra dopo lo trova gia' letto.
    let (_, ugo) = c.iscrivi("ugo", "alunno", 5).await;
    assert_eq!(c.get("/api/inbox", &ugo).await.1["announcements"][0]["read"], json!(true));

    // Svuotare l'Inbox non e' una presa visione; quella si da' sul singolo annuncio, ognuno per se'.
    let seen = format!("/api/announcements/{}/seen", made["id"].as_str().unwrap());
    c.post("/api/inbox/clear", json!({}), &anna).await;
    assert_eq!(c.post(&seen, json!({}), &nerd).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &anna).await.1["announcements"][0]["read"], json!(false));
    assert_eq!(c.post(&seen, json!({}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &anna).await.1["announcements"][0]["read"], json!(true));

    let uri = format!("/api/announcements/{}/delete", made["id"].as_str().unwrap());
    assert_eq!(c.post(&uri, json!({}), &anna).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&uri, json!({}), &rap).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/inbox", &anna).await.1["announcements"], json!([]));
    assert_eq!(c.post(&uri, json!({}), &rap).await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_timetable_is_read_by_the_class_and_written_by_representatives() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    let row = |label: &str, first: &str| json!({"label": label, "time": "", "cells": [first, "", "", "", "", ""]});

    let (s, empty) = c.get("/api/timetable", &anna).await;
    assert_eq!((s, empty["rows"].clone(), empty["can_edit"].clone()), (StatusCode::OK, json!([]), json!(false)));
    assert_eq!(c.get("/api/timetable", &c.admin).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.put("/api/timetable", json!({"rows": [row("1a", "Italiano")]}), &anna).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.put("/api/timetable", json!({"rows": [{"label": "1a", "cells": ["x"]}]}), &rap).await.0, StatusCode::BAD_REQUEST);

    let rows = json!({"rows": [row(" 1a ", " Italiano "), row("", "")]});
    assert_eq!(c.put("/api/timetable", rows, &rap).await.0, StatusCode::OK);
    let (_, read) = c.get("/api/timetable", &anna).await;
    assert_eq!(read["rows"], json!([row("1a", "Italiano")]));
    let with_time = json!({"rows": [{"label": "1a", "time": " 8:00 - 9:05 ", "cells": ["Italiano", "", "", "", "", ""]}]});
    assert_eq!(c.put("/api/timetable", with_time, &rap).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/timetable", &anna).await.1["rows"][0]["time"], json!("8:00 - 9:05"));
    assert_eq!(c.get("/api/timetable", &rap).await.1["can_edit"], json!(true));
}

#[tokio::test]
async fn important_announcements_ring_at_night_and_mentions_survive_the_switch() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (anna_id, anna) = c.iscrivi("anna", "alunno", 3).await;
    let device = json!({"endpoint":"https://web.push.apple.com/prova","p256dh":DEVICE_KEY,"auth":B64.encode([1u8; 16]),"lang":"it"});
    c.put("/api/push/subscription", device, &anna).await;
    let say = |text: &str, important: bool, mentions: Vec<&String>| json!({"group_id": c.group, "text": text, "important": important, "mentions": mentions});

    c.post("/api/announcements", say("Portate il libro", false, vec![]), &rap).await;
    assert!(c.pending_pushes(tomorrow(1, 23)).await.is_empty(), "di notte aspetta");
    let sent = c.pending_pushes(tomorrow(2, 8)).await;
    assert_eq!((sent.len(), sent[0].message.title.as_str()), (1, "Nuovo annuncio"));
    assert_eq!(sent[0].message.body, "giulia Prova: Portate il libro");
    assert_eq!(sent[0].message.url, "/#/inbox/annunci");

    c.post("/api/announcements", say("Domani si entra alle 10", true, vec![]), &rap).await;
    let sent = c.pending_pushes(tomorrow(1, 23)).await;
    assert_eq!((sent.len(), sent[0].message.title.as_str()), (1, "Annuncio importante"));

    // Annunci spenti: restano le menzioni e quelli importanti.
    let off = json!({"added":true,"changed":true,"reminders":true,"proposals":true,"announcements":false,"quiet":false});
    assert_eq!(c.put("/api/push/prefs", off, &anna).await.0, StatusCode::OK);
    // Un'app non ancora aggiornata salva le preferenze senza la voce nuova, che resta com'era.
    c.put("/api/push/prefs", json!({"added":true,"changed":true,"reminders":true,"proposals":true,"quiet":false}), &anna).await;
    assert_eq!(c.get("/api/push", &anna).await.1["prefs"]["announcements"], json!(false));
    c.post("/api/announcements", say("Gita confermata", false, vec![]), &rap).await;
    assert!(c.pending_pushes(tomorrow(1, 12)).await.is_empty());
    c.post("/api/announcements", say("Tocca a @anna Prova", false, vec![&anna_id]), &rap).await;
    let sent = c.pending_pushes(tomorrow(1, 12)).await;
    assert_eq!((sent.len(), sent[0].message.title.as_str()), (1, "Ti hanno menzionato"));
    assert_eq!(sent[0].message.body, "giulia Prova: Tocca a @anna Prova");
}

#[tokio::test]
async fn devices_are_listed_and_disconnected_only_with_the_password() {
    let c = Classe::nuova().await;
    let (_, phone) = c.iscrivi("anna", "alunno", 3).await;
    let sign_in = json!({"username":"anna prova","auth_key":key(3)});
    let (_, h, _) = send(&c.app, Method::POST, "/api/auth/login", Some(sign_in.clone()), &[("user-agent", "Mozilla/5.0 (Macintosh)")]).await;
    let mac = cookie_of(&h);
    let (_, bruno) = c.iscrivi("bruno", "alunno", 4).await;
    let device = json!({"kind":"telefono","system":"iphone","model":"","browser":"Safari","installed":true});
    assert_eq!(c.put("/api/me/device", device.clone(), &phone).await.0, StatusCode::OK);
    let mut bad = device;
    bad["kind"] = json!("frigorifero");
    assert_eq!(c.put("/api/me/device", bad, &phone).await.0, StatusCode::BAD_REQUEST);

    let (_, mine) = c.get("/api/me/sessions", &phone).await;
    let list = mine["devices"].as_array().unwrap();
    assert_eq!(list.len(), 2, "{mine}");
    assert_eq!((list[0]["current"].clone(), list[0]["device"]["system"].clone()), (json!(true), json!("iphone")));
    assert_eq!(list[1]["user_agent"], "Mozilla/5.0 (Macintosh)");
    let (this, other) = (list[0]["id"].as_str().unwrap().to_owned(), list[1]["id"].as_str().unwrap().to_owned());

    let revoke = |id: Option<&str>, byte: u8| json!({"auth_key": key(byte), "id": id});
    assert_eq!(c.post("/api/me/sessions/revoke", revoke(Some(&other), 9), &phone).await.0, StatusCode::FORBIDDEN, "password errata");
    assert_eq!(c.post("/api/me/sessions/revoke", revoke(Some(&this), 3), &phone).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post("/api/me/sessions/revoke", revoke(Some(&other), 4), &bruno).await.0, StatusCode::NOT_FOUND, "non e' suo");
    assert_eq!(c.get("/api/me", &mac).await.0, StatusCode::OK);
    assert_eq!(c.post("/api/me/sessions/revoke", revoke(Some(&other), 3), &phone).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &mac).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(c.get("/api/me", &phone).await.0, StatusCode::OK);

    // Tutti gli altri insieme.
    let (_, h, _) = send(&c.app, Method::POST, "/api/auth/login", Some(sign_in), &[]).await;
    let again = cookie_of(&h);
    assert_eq!(c.post("/api/me/sessions/revoke", revoke(None, 3), &phone).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &again).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(c.get("/api/me", &bruno).await.0, StatusCode::OK, "gli altri account non c'entrano");
}

#[tokio::test]
async fn settings_follow_the_account() {
    let c = Classe::nuova().await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    assert_eq!(c.get("/api/me", &anna).await.1["settings"], json!({}));
    assert_eq!(c.put("/api/me/settings", json!({"theme":"lavagna","mode":"scuro"}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.put("/api/me/settings", json!({"language":"en"}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.1["settings"], json!({"theme":"lavagna","mode":"scuro","language":"en"}));
    assert_eq!(c.put("/api/me/settings", json!({"chart":"blocchi"}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.1["settings"]["chart"], "blocchi");
    assert_eq!(c.put("/api/me/settings", json!({"news":"0.25.0"}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.1["settings"]["news"], "0.25.0");
    let filtri = json!({"tipi":["a1b2"],"materie":["c3-d4","e5"],"visibilita":"pubblici"});
    assert_eq!(c.put("/api/me/settings", json!({"filters":filtri}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &anna).await.1["settings"]["filters"], filtri);
    assert_eq!(c.get("/api/me", &anna).await.1["settings"]["news"], "0.25.0");
    for bad in [
        json!({"tipi":[],"materie":[],"visibilita":"nessuno"}),
        json!({"tipi":["<x>"],"materie":[],"visibilita":"tutti"}),
        json!({"tipi":[],"materie":vec!["a"; 501],"visibilita":"tutti"}),
        json!({"tipi":[],"materie":[]}),
        json!({"tipi":[],"materie":[],"visibilita":"tutti","altro":1}),
    ] {
        assert!(c.put("/api/me/settings", json!({"filters":bad}), &anna).await.0.is_client_error(), "{bad}");
    }
    for bad in [json!({"news":"<b>"}), json!({"mode":"viola"}), json!({"theme":"../x"}), json!({"language":""}), json!({"altro":"x"}), json!({"chart":"torta"})] {
        let (s, _) = c.put("/api/me/settings", bad.clone(), &anna).await;
        assert!(s.is_client_error(), "{bad}");
    }
    assert_eq!(c.put("/api/me/settings", json!({"mode":"chiaro"}), &c.admin).await.0, StatusCode::OK);
}

#[tokio::test]
async fn representatives_schedule_publication_and_nobody_else_sees_it_before() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, altro) = c.iscrivi("marco", "rappresentante", 3).await;
    let (_, nerd) = c.iscrivi("nino", "nerd", 4).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 5).await;
    let device = json!({"endpoint":"https://web.push.apple.com/prova","p256dh":DEVICE_KEY,"auth":B64.encode([1u8; 16]),"lang":"it"});
    c.put("/api/push/subscription", device, &anna).await;

    let later = tomorrow(1, 8);
    let start = tomorrow(3, 10);
    let mut e = c.evento("Verifica a sorpresa");
    e["data"]["starts_at"] = json!(start);
    e["data"]["ends_at"] = json!(start + 3600);
    e["publish_at"] = json!(later);
    assert_eq!(c.post("/api/events", e.clone(), &nerd).await.0, StatusCode::FORBIDDEN, "solo i rappresentanti");

    let (s, b) = c.post("/api/events", e.clone(), &rap).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("scheduled")), "{b}");
    let id = b["id"].as_str().unwrap().to_owned();
    let uri = format!("/api/events/{id}");

    for who in [&nerd, &anna] {
        assert!(c.eventi(who).await.is_empty(), "nascosto");
        assert_eq!(c.get(&format!("{uri}/history"), who).await.0, StatusCode::NOT_FOUND);
        assert_eq!(c.post(&format!("{uri}/delete"), json!({"rev":1}), who).await.0, StatusCode::NOT_FOUND);
        assert!(c.get("/api/inbox", who).await.1["items"].as_array().unwrap().is_empty(), "nessuna notifica");
    }
    assert_eq!(c.eventi(&altro).await[0]["publish_at"], json!(later), "gli altri rappresentanti lo vedono");
    assert!(c.get("/api/inbox", &altro).await.1["items"].as_array().unwrap().is_empty());

    // Correzioni in silenzio, anche all'ora di pubblicazione.
    let mut data = c.eventi(&rap).await[0]["data"].clone();
    data["title"] = json!("Verifica");
    let (s, b) = c.put(&uri, json!({"rev":1,"data":data}), &altro).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("scheduled")), "{b}");
    assert_eq!(c.eventi(&rap).await[0]["publish_at"], json!(later), "senza dirlo resta quella");
    let (s, b) = c.put(&uri, json!({"rev":2,"data":data,"publish_at": later + 3600}), &rap).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("scheduled")), "{b}");
    assert!(c.get("/api/inbox", &anna).await.1["items"].as_array().unwrap().is_empty());

    let at = later + 3600;
    assert_eq!(c.state.db.run(move |db| taskhit_server::events::publish_scheduled(db, at - 1)).await.unwrap(), 0, "troppo presto");
    assert_eq!(c.state.db.run(move |db| taskhit_server::events::publish_scheduled(db, at)).await.unwrap(), 1);
    assert_eq!(c.state.db.run(move |db| taskhit_server::events::publish_scheduled(db, at)).await.unwrap(), 0, "una volta sola");

    let seen = c.eventi(&anna).await;
    assert_eq!((seen[0]["data"]["title"].clone(), seen[0]["publish_at"].clone()), (json!("Verifica"), Value::Null));
    let (_, inbox) = c.get("/api/inbox", &anna).await;
    assert_eq!((inbox["unread"].clone(), inbox["items"][0]["kind"].clone()), (json!(1), json!("added")));
    let (_, history) = c.get(&format!("{uri}/history"), &anna).await;
    assert_eq!(history["history"].as_array().unwrap().len(), 1);
    assert_eq!(c.pending_pushes(tomorrow(1, 12)).await.len(), 1);

    // Pubblicato, non si nasconde piu'.
    let rev = seen[0]["rev"].as_i64().unwrap();
    assert_eq!(c.put(&uri, json!({"rev":rev,"data":data,"publish_at": tomorrow(2, 8)}), &rap).await.0, StatusCode::BAD_REQUEST);

    // «Pubblica ora» e un'ora gia' passata.
    e["data"]["title"] = json!("Subito");
    let (_, b) = c.post("/api/events", e.clone(), &rap).await;
    let uri = format!("/api/events/{}", b["id"].as_str().unwrap());
    let (s, b) = c.put(&uri, json!({"rev":1,"data":e["data"],"publish_at":0}), &rap).await;
    assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("published")), "{b}");
    assert_eq!(c.eventi(&anna).await.len(), 2);
    e["publish_at"] = json!(1);
    assert_eq!(c.post("/api/events", e.clone(), &rap).await.1["status"], "published");

    // Eliminato prima di uscire: non ne resta traccia per la classe.
    let before = c.get("/api/inbox", &anna).await.1["items"].as_array().unwrap().len();
    e["publish_at"] = json!(later);
    let (_, b) = c.post("/api/events", e, &rap).await;
    let uri = format!("/api/events/{}/delete", b["id"].as_str().unwrap());
    assert_eq!(c.post(&uri, json!({"rev":1}), &rap).await.0, StatusCode::OK);
    assert_eq!(c.state.db.run(move |db| taskhit_server::events::publish_scheduled(db, later)).await.unwrap(), 0);
    assert_eq!(c.get("/api/inbox", &anna).await.1["items"].as_array().unwrap().len(), before);

    // Un privato non si programma.
    let private = json!({"visibility":"private","id":"0123456789abcdef0123456789abcdef","payload":B64.encode([3u8; 40]),"publish_at":later});
    assert_eq!(c.post("/api/events", private, &anna).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_creation_sent_twice_happens_once() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, nerd) = c.iscrivi("nino", "nerd", 3).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;

    let mut e = c.evento("Gita");
    e["id"] = json!("11111111111111111111111111111111");
    for _ in 0..2 {
        let (s, b) = c.post("/api/events", e.clone(), &rap).await;
        assert_eq!((s, b["status"].clone(), b["id"].clone()), (StatusCode::OK, json!("published"), e["id"].clone()), "{b}");
    }
    assert_eq!(c.eventi(&rap).await.len(), 1);
    assert_eq!(c.get("/api/inbox", &anna).await.1["items"].as_array().unwrap().len(), 1, "una notifica sola");
    assert_eq!(c.post("/api/events", e.clone(), &nerd).await.0, StatusCode::CONFLICT, "l'id e' di un altro");
    // Eliminato nel frattempo: il rinvio non lo fa rinascere.
    c.post("/api/events/11111111111111111111111111111111/delete", json!({"rev":1}), &rap).await;
    assert_eq!(c.post("/api/events", e.clone(), &rap).await.0, StatusCode::OK);
    assert!(c.eventi(&rap).await.is_empty());

    e["id"] = json!("22222222222222222222222222222222");
    for _ in 0..2 {
        let (s, b) = c.post("/api/events", e.clone(), &nerd).await;
        assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("proposed")), "{b}");
    }
    assert_eq!(c.get("/api/inbox", &rap).await.1["to_approve"], 1);
    assert_eq!(c.post("/api/events", e.clone(), &rap).await.0, StatusCode::CONFLICT);
    e["id"] = json!("non valido");
    assert_eq!(c.post("/api/events", e, &rap).await.0, StatusCode::BAD_REQUEST);

    let private = json!({"visibility":"private","id":"33333333333333333333333333333333","payload":B64.encode([3u8; 40])});
    for _ in 0..2 {
        assert_eq!(c.post("/api/events", private.clone(), &anna).await.0, StatusCode::OK);
    }
    assert_eq!(c.eventi(&anna).await.len(), 1);
    let mut other = private.clone();
    other["payload"] = json!(B64.encode([4u8; 40]));
    assert_eq!(c.post("/api/events", other, &anna).await.0, StatusCode::CONFLICT);
    assert_eq!(c.post("/api/events", private, &nerd).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn oral_test_slots_go_to_whoever_books_first() {
    let c = Classe::nuova().await;
    let (rid, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (aid, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, bruno) = c.iscrivi("bruno", "alunno", 4).await;
    let (_, nino) = c.iscrivi("nino", "nerd", 5).await;
    let day = 86_400;
    let soon = taskhit_server::common::now() + 5 * day;
    let round = json!({"group_id": c.group, "title": "Storia", "closes_at": soon - day, "dates": [{"starts_at": soon, "seats": 1}, {"starts_at": soon + day, "seats": 2}]});

    // Spento di partenza: lo accende solo il rappresentante, e nessuno lo nasconde per se'.
    assert_eq!(c.post("/api/turns", round.clone(), &rap).await.0, StatusCode::FORBIDDEN);
    let (s, _, _) = send(&c.app, Method::PUT, "/api/plugins/turni", Some(json!({"scope":"user","enabled":false})), &[("cookie", &anna)]).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let on = json!({"scope":"class","group_id":c.group,"enabled":true});
    let (s, _, b) = send(&c.app, Method::PUT, "/api/plugins/turni", Some(on), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(c.post("/api/turns", round.clone(), &nino).await.0, StatusCode::FORBIDDEN);
    let (s, made) = c.post("/api/turns", round, &rap).await;
    assert_eq!(s, StatusCode::OK, "{made}");
    let ids: Vec<String> = made["event_ids"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect();
    assert_eq!(c.get("/api/inbox", &anna).await.1["items"].as_array().unwrap().len(), 1, "un giro e' una notizia sola");

    c.post(&format!("/api/inbox/events/{}/read", ids[1]), json!({}), &anna).await;
    assert_eq!(c.get("/api/inbox", &anna).await.1["unread"], 0, "aprire una data vale per il giro");

    let book = |i: usize| format!("/api/turns/events/{}/book", ids[i]);
    assert_eq!(c.post(&book(0), json!({}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.post(&book(0), json!({}), &anna).await.0, StatusCode::OK, "ripetere non fa danni");
    assert_eq!(c.post(&book(0), json!({}), &bruno).await.0, StatusCode::CONFLICT, "posto preso");
    assert_eq!(c.post(&book(1), json!({}), &anna).await.0, StatusCode::OK, "cambiare data libera l'altra");
    assert_eq!(c.post(&book(0), json!({}), &bruno).await.0, StatusCode::OK);
    let view = |list: &[Value], id: &str| list.iter().find(|e| e["id"] == id).unwrap()["turns"].clone();
    let seen = view(&c.eventi(&anna).await, &ids[0]);
    assert_eq!(seen["booked"][0]["name"], "bruno Prova");
    assert_eq!(seen["mine"], ids[1].as_str());
    assert_eq!((seen["dates"][0]["taken"].clone(), seen["dates"][1]["taken"].clone(), seen["can_manage"].clone()), (json!(1), json!(1), json!(false)));
    assert_eq!(c.post(&format!("/api/turns/events/{}/leave", ids[0]), json!({}), &bruno).await.0, StatusCode::OK);

    // Il rappresentante corregge i nomi, anche oltre i posti; gli altri no.
    let assign = format!("/api/turns/events/{}/assign", ids[0]);
    assert_eq!(c.post(&assign, json!({"user_id": aid, "assigned": true}), &nino).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&assign, json!({"user_id": aid, "assigned": true}), &rap).await.0, StatusCode::OK);
    assert_eq!(c.post(&assign, json!({"user_id": rid, "assigned": true}), &rap).await.0, StatusCode::OK);
    assert_eq!(view(&c.eventi(&rap).await, &ids[0])["booked"].as_array().unwrap().len(), 2);

    // Sorteggio: restano bruno e nino, e due posti nella seconda data.
    let rotondo = view(&c.eventi(&rap).await, &ids[0]);
    assert_eq!(rotondo["missing"].as_array().unwrap().len(), 2);
    let draw = format!("/api/turns/{}/draw", rotondo["round_id"].as_str().unwrap());
    assert_eq!(c.post(&draw, json!({}), &anna).await.0, StatusCode::FORBIDDEN);
    let (s, out) = c.post(&draw, json!({}), &rap).await;
    assert_eq!((s, out["drawn"].clone(), out["left"].clone()), (StatusCode::OK, json!(2), json!(0)), "{out}");

    // Eliminata una data, chi c'era torna libero; spento il plugin, non si vede piu' niente.
    let (s, _) = c.post(&format!("/api/events/{}/delete", ids[1]), json!({"rev":1}), &rap).await;
    assert_eq!(s, StatusCode::OK);
    let after = view(&c.eventi(&rap).await, &ids[0]);
    assert_eq!((after["dates"].as_array().unwrap().len(), after["missing"].as_array().unwrap().len()), (1, 2));
    let off = json!({"scope":"class","group_id":c.group,"enabled":false});
    send(&c.app, Method::PUT, "/api/plugins/turni", Some(off), &[("cookie", &rap)]).await;
    assert!(c.eventi(&anna).await[0]["turns"].is_null());
    assert_eq!(c.post(&book(0), json!({}), &bruno).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn recurring_events_notify_once_and_change_together() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    let (_, nerd) = c.iscrivi("nico", "nerd", 4).await;
    let serie = "0123456789abcdef0123456789abcdef";
    let data = |giorno: i64| {
        let mut e = c.evento("Rientro");
        e["data"]["starts_at"] = json!(1_795_500_000 + giorno * 86_400);
        e["data"]["ends_at"] = Value::Null;
        e["series"] = json!(serie);
        e
    };
    assert_eq!(c.post("/api/events", data(0), &nerd).await.0, StatusCode::BAD_REQUEST, "niente serie in proposta");
    for giorno in [0, 7, 14] {
        let (s, b) = c.post("/api/events", data(giorno), &rap).await;
        assert_eq!((s, b["status"].clone()), (StatusCode::OK, json!("published")), "{b}");
    }
    let eventi = c.eventi(&anna).await;
    assert_eq!(eventi.len(), 3);
    assert!(eventi.iter().all(|e| e["series_id"] == serie));
    assert_eq!(c.get("/api/inbox", &anna).await.1["unread"], 1, "una notizia per tutta la serie");

    // La seconda data cambia titolo e lo passa alla terza, che tiene il suo giorno.
    let (secondo, terzo) = (&eventi[1], &eventi[2]);
    let mut nuovo = secondo["data"].clone();
    nuovo["title"] = json!("Rientro in laboratorio");
    let body = json!({"rev": 1, "data": nuovo, "following": [{"id": terzo["id"], "starts_at": terzo["data"]["starts_at"], "ends_at": null}]});
    let uri = format!("/api/events/{}", secondo["id"].as_str().unwrap());
    let (s, b) = c.put(&uri, body, &rap).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let dopo = c.eventi(&anna).await;
    let titoli: Vec<_> = dopo.iter().map(|e| e["data"]["title"].as_str().unwrap()).collect();
    assert_eq!(titoli, ["Rientro", "Rientro in laboratorio", "Rientro in laboratorio"]);
    assert_eq!(dopo[2]["data"]["starts_at"], terzo["data"]["starts_at"]);
    assert_eq!(c.get("/api/inbox", &anna).await.1["unread"], 2);

    // Eliminando la seconda con le successive resta la prima.
    assert_eq!(c.post(&format!("{uri}/delete"), json!({"rev": 2, "following": true}), &rap).await.0, StatusCode::OK);
    let rimasti = c.eventi(&anna).await;
    assert_eq!(rimasti.len(), 1);
    assert_eq!(rimasti[0]["id"], eventi[0]["id"]);
    assert_eq!(c.get("/api/inbox", &anna).await.1["unread"], 3);
}

#[tokio::test]
async fn representatives_choose_which_types_count_in_the_chart() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let tipi = |meta: &Value| -> Vec<(String, bool)> {
        meta["labels"].as_array().unwrap().iter().map(|l| (l["name"].as_str().unwrap().to_owned(), l["in_chart"].as_bool().unwrap())).collect()
    };
    let (_, meta) = c.get("/api/meta", &rap).await;
    for (nome, conta) in tipi(&meta) {
        assert_eq!(conta, !["Stage FSL", "Vacanze", "Altro"].contains(&nome.as_str()), "{nome}");
    }
    let (_, l) = c.post("/api/labels", json!({"name":"Elezioni","in_chart":false}), &rap).await;
    let uri = format!("/api/labels/{}", l["id"].as_str().unwrap());
    send(&c.app, Method::PATCH, &uri, Some(json!({"name":"Assemblea"})), &[("cookie", &rap)]).await;
    assert!(tipi(&c.get("/api/meta", &rap).await.1).contains(&("Assemblea".into(), false)));
    send(&c.app, Method::PATCH, &uri, Some(json!({"name":"Assemblea","in_chart":true})), &[("cookie", &rap)]).await;
    assert!(tipi(&c.get("/api/meta", &rap).await.1).contains(&("Assemblea".into(), true)));
}

#[tokio::test]
async fn whoever_gets_renamed_is_told() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (id, mario) = c.iscrivi("mario", "alunno", 3).await;
    let rinomina = |first: &str, last: &str| json!({ "first_name": first, "last_name": last });
    let patch = |body: Value| {
        let (app, uri, cookie) = (c.app.clone(), format!("/api/users/{id}"), rap.clone());
        async move { send(&app, Method::PATCH, &uri, Some(body), &[("cookie", &cookie)]).await.0 }
    };
    let (_, prima) = c.get("/api/me", &mario).await;
    assert_eq!(prima["renamed_from"], Value::Null);
    assert_eq!(patch(rinomina("Marco", "Rossi")).await, StatusCode::OK);
    assert_eq!(patch(rinomina("Marco", "Bianchi")).await, StatusCode::OK);
    let (_, dopo) = c.get("/api/me", &mario).await;
    assert_eq!(dopo["renamed_from"], prima["display_name"], "resta il nome che l'interessato conosce");
    assert_eq!(c.post("/api/me/name-notice", json!({}), &mario).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/me", &mario).await.1["renamed_from"], Value::Null);
    // Tornando al nome di prima, senza che l'avviso sia stato letto, non c'è niente da dire.
    assert_eq!(patch(rinomina("Luigi", "Verdi")).await, StatusCode::OK);
    assert_eq!(patch(rinomina("Marco", "Bianchi")).await, StatusCode::OK);
    assert_eq!(c.get("/api/me", &mario).await.1["renamed_from"], Value::Null);
}

#[tokio::test]
async fn a_later_date_changed_by_someone_else_is_not_overwritten() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, altro) = c.iscrivi("paolo", "rappresentante", 3).await;
    for giorno in [0, 7] {
        let mut e = c.evento("Rientro");
        e["data"]["starts_at"] = json!(1_795_500_000 + giorno * 86_400);
        e["data"]["ends_at"] = Value::Null;
        e["series"] = json!("0123456789abcdef0123456789abcdef");
        assert_eq!(c.post("/api/events", e, &rap).await.0, StatusCode::OK);
    }
    let visti = c.eventi(&rap).await;
    let uri = |e: &Value| format!("/api/events/{}", e["id"].as_str().unwrap());
    // Intanto un compagno corregge la seconda data.
    let mut sua = visti[1]["data"].clone();
    sua["title"] = json!("Rientro in aula magna");
    assert_eq!(c.put(&uri(&visti[1]), json!({"rev": 1, "data": sua}), &altro).await.0, StatusCode::OK);

    let mut mia = visti[0]["data"].clone();
    mia["title"] = json!("Rientro in laboratorio");
    let body = |rev: i64| json!({"rev": 1, "data": mia, "following": [{"id": visti[1]["id"], "rev": rev, "starts_at": visti[1]["data"]["starts_at"], "ends_at": null}]});
    assert_eq!(c.put(&uri(&visti[0]), body(1), &rap).await.0, StatusCode::CONFLICT);
    let titoli = |l: &[Value]| l.iter().map(|e| e["data"]["title"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!(titoli(&c.eventi(&rap).await), ["Rientro", "Rientro in aula magna"], "non si salva niente, nemmeno la prima");
    // Dopo aver visto la sua modifica si può procedere.
    assert_eq!(c.put(&uri(&visti[0]), body(2), &rap).await.0, StatusCode::OK);
    assert_eq!(titoli(&c.eventi(&rap).await), ["Rientro in laboratorio", "Rientro in laboratorio"]);
}

#[tokio::test]
async fn only_what_changed_is_sent_again() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("giulia", "rappresentante", 2).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 3).await;
    for title in ["Uno", "Due", "Tre"] {
        assert_eq!(c.post("/api/events", c.evento(title), &rap).await.0, StatusCode::OK);
    }
    c.post("/api/announcements", json!({"group_id": c.group, "body": "ciao"}), &rap).await;
    let leggi = |uri: &'static str, versione: String| {
        let (app, cookie) = (c.app.clone(), anna.clone());
        async move {
            let (s, h, b) = send(&app, Method::GET, uri, None, &[("cookie", &cookie), ("x-versione", &versione)]).await;
            (s, h.get("x-versione").map(|v| v.to_str().unwrap().to_owned()).unwrap_or_default(), b)
        }
    };
    for uri in ["/api/me", "/api/meta", "/api/inbox", "/api/timetable", "/api/events"] {
        let (s, v, piena) = leggi(uri, String::new()).await;
        assert_eq!(s, StatusCode::OK, "{uri}");
        assert!(!v.is_empty() && piena.is_object(), "{uri}");
        for _ in 0..5 {
            let (s, w, b) = leggi(uri, v.clone()).await;
            assert_eq!((s, &w, b), (StatusCode::NO_CONTENT, &v, Value::Null), "{uri}: niente è cambiato");
        }
    }

    let (_, prima, tutti) = leggi("/api/events", String::new()).await;
    let tutti = tutti["events"].as_array().unwrap().clone();
    let id = |titolo: &str| tutti.iter().find(|e| e["data"]["title"] == titolo).unwrap().clone();
    let (due, tre) = (id("Due"), id("Tre"));
    let mut data = due["data"].clone();
    data["title"] = json!("Due bis");
    c.put(&format!("/api/events/{}", due["id"].as_str().unwrap()), json!({"rev": 1, "data": data}), &rap).await;
    c.post(&format!("/api/events/{}/delete", tre["id"].as_str().unwrap()), json!({"rev": 1}), &rap).await;
    c.post("/api/events", c.evento("Quattro"), &rap).await;

    let (s, dopo, diff) = leggi("/api/events", prima.clone()).await;
    assert_eq!(s, StatusCode::OK);
    let mut titoli: Vec<_> = diff["changed"].as_array().unwrap().iter().map(|e| e["data"]["title"].as_str().unwrap()).collect();
    titoli.sort_unstable();
    assert_eq!(titoli, ["Due bis", "Quattro"], "solo quelli nuovi o cambiati");
    assert_eq!(diff["removed"], json!([tre["id"]]));
    assert!(diff.get("events").is_none());
    assert_eq!(leggi("/api/events", dopo).await.0, StatusCode::NO_CONTENT);
    // Chi è rimasto a una versione che il server non ricorda riceve tutto.
    assert_eq!(leggi("/api/events", "sconosciuta".into()).await.2["events"].as_array().unwrap().len(), 3);
    // Le app non ancora aggiornate non chiedono versioni: per loro non cambia niente.
    let (s, h, b) = send(&c.app, Method::GET, "/api/events", None, &[("cookie", &anna)]).await;
    assert_eq!((s, h.get("x-versione"), b["events"].as_array().unwrap().len()), (StatusCode::OK, None, 3));
}

#[tokio::test]
async fn class_notes_wait_for_approval_and_tell_who_must_know() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("rap", "rappresentante", 2).await;
    let (_, nerd) = c.iscrivi("nerd", "nerd", 3).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;
    let (_, luca) = c.iscrivi("luca", "alunno", 5).await;
    let notes = |b: &Value| b["notes"].as_array().unwrap().clone();
    let news = |b: &Value| -> Vec<String> {
        b["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "note" && i["read"] == false).map(|i| i["payload"]["action"].as_str().unwrap().to_owned()).collect()
    };

    let (s, b) = c.post("/api/notes", json!({"group_id": c.group, "title": "Limiti", "body": "# Uno"}), &anna).await;
    assert_eq!((s, b["published"].clone()), (StatusCode::OK, json!(false)), "{b}");
    let id = b["id"].as_str().unwrap().to_owned();
    assert_eq!(notes(&c.get("/api/notes", &luca).await.1).len(), 0, "in attesa: gli altri alunni non la vedono");
    assert_eq!(notes(&c.get("/api/notes", &nerd).await.1)[0]["draft"]["status"], "pending");
    assert_eq!(news(&c.get("/api/inbox", &nerd).await.1), ["review"]);
    assert_eq!(news(&c.get("/api/inbox", &luca).await.1).len(), 0);
    let (s, _) = c.post(&format!("/api/notes/{id}/review"), json!({"rev":1,"approve":true}), &luca).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = c.post(&format!("/api/notes/{id}/review"), json!({"rev":1,"approve":true}), &anna).await;
    assert_eq!(s, StatusCode::FORBIDDEN);

    // Il nerd chiede modifiche, spiegando quali.
    let (s, _) = c.post(&format!("/api/notes/{id}/review"), json!({"rev":1,"approve":false}), &nerd).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, b) = c.post(&format!("/api/notes/{id}/review"), json!({"rev":1,"approve":false,"comment":"aggiungi un esempio"}), &nerd).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let inbox = c.get("/api/inbox", &anna).await.1;
    assert_eq!(news(&inbox), ["changes"]);
    assert_eq!(news(&c.get("/api/inbox", &rap).await.1).len(), 0, "la richiesta e' evasa per tutti");

    let (s, _, b) = send(&c.app, Method::PUT, &format!("/api/notes/{id}"), Some(json!({"rev":2,"title":"Limiti","body":"con esempio"})), &[("cookie", &anna)]).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, b) = c.post(&format!("/api/notes/{id}/review"), json!({"rev":3,"approve":true}), &rap).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let seen = notes(&c.get("/api/notes", &luca).await.1);
    assert_eq!((seen[0]["body"].clone(), seen[0]["draft"].clone()), (json!("con esempio"), Value::Null));
    assert_eq!(news(&c.get("/api/inbox", &luca).await.1), ["published"]);
    assert_eq!(news(&c.get("/api/inbox", &anna).await.1), ["approved", "changes"]);

    // Una nuova modifica dell'autrice aspetta; intanto la classe legge quella di prima.
    send(&c.app, Method::PUT, &format!("/api/notes/{id}"), Some(json!({"rev":4,"title":"Limiti 2","body":"nuovo"})), &[("cookie", &anna)]).await;
    let seen = notes(&c.get("/api/notes", &luca).await.1);
    assert_eq!((seen[0]["title"].clone(), seen[0]["draft"].clone()), (json!("Limiti"), Value::Null));
    let (s, _, _) = send(&c.app, Method::PUT, &format!("/api/notes/{id}"), Some(json!({"rev":4,"title":"x"})), &[("cookie", &rap)]).await;
    assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = c.post(&format!("/api/notes/{id}/delete"), json!({}), &anna).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "pubblicata: l'autrice non la toglie alla classe");

    // Cartelle: le fanno rappresentanti e nerd, e una nota dentro ne prende la materia.
    let (_, meta) = c.get("/api/meta", &rap).await;
    let tag = meta["tags"][0]["id"].clone();
    let (s, _) = c.post("/api/note-folders", json!({"group_id": c.group, "tag_id": tag, "name": "Analisi"}), &anna).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, f) = c.post("/api/note-folders", json!({"group_id": c.group, "tag_id": tag, "name": "Analisi"}), &nerd).await;
    assert_eq!(s, StatusCode::OK, "{f}");
    let (s, b) = c.post("/api/notes", json!({"group_id": c.group, "folder_id": f["id"], "title": "Derivate"}), &rap).await;
    assert_eq!((s, b["published"].clone()), (StatusCode::OK, json!(true)), "{b}");
    let in_folder = notes(&c.get("/api/notes", &luca).await.1).into_iter().find(|n| n["title"] == "Derivate").unwrap();
    assert_eq!(in_folder["tag_id"], tag);
    c.post(&format!("/api/note-folders/{}/delete", f["id"].as_str().unwrap()), json!({}), &rap).await;
    let after = notes(&c.get("/api/notes", &luca).await.1);
    assert!(after.iter().any(|n| n["title"] == "Derivate" && n["folder_id"] == Value::Null), "la nota resta");

    // L'admin sta fuori.
    assert_eq!(c.get("/api/notes", &c.admin).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn personal_notes_are_blobs_of_their_owner_only() {
    let c = Classe::nuova().await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;
    let (_, rap) = c.iscrivi("rap", "rappresentante", 2).await;
    let id = "0123456789abcdef0123456789abcdef";
    let put = |cookie: String, body: Value| {
        let app = c.app.clone();
        async move {
            let (s, _, b) = send(&app, Method::PUT, &format!("/api/personal-notes/{id}"), Some(body), &[("cookie", &cookie)]).await;
            (s, b)
        }
    };
    let (s, b) = put(anna.clone(), json!({"payload": B64.encode([1u8; 40]), "rev": 0})).await;
    assert_eq!((s, b["rev"].clone()), (StatusCode::OK, json!(1)), "{b}");
    // Ripetuta, non cambia niente; da una revisione vecchia e diversa, e' un conflitto.
    assert_eq!(put(anna.clone(), json!({"payload": B64.encode([1u8; 40]), "rev": 0})).await.1["rev"], 1);
    assert_eq!(put(anna.clone(), json!({"payload": B64.encode([2u8; 40]), "rev": 0})).await.0, StatusCode::CONFLICT);
    assert_eq!(put(anna.clone(), json!({"payload": B64.encode([2u8; 40]), "rev": 1})).await.1["rev"], 2);
    assert_eq!(c.get("/api/personal-notes", &rap).await.1["notes"], json!([]));
    c.post(&format!("/api/personal-notes/{id}/delete"), json!({"rev": 2}), &rap).await;
    assert_eq!(c.get("/api/personal-notes", &anna).await.1["notes"].as_array().unwrap().len(), 1);
    assert_eq!(c.post(&format!("/api/personal-notes/{id}/delete"), json!({"rev": 1}), &anna).await.0, StatusCode::CONFLICT);
    assert_eq!(c.post(&format!("/api/personal-notes/{id}/delete"), json!({"rev": 2}), &anna).await.0, StatusCode::OK);
    assert_eq!(c.get("/api/personal-notes", &anna).await.1["notes"], json!([]));
}

async fn raw(app: &Router, method: Method, uri: &str, body: Vec<u8>, cookie: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let req = Request::builder().method(method).uri(uri).header(header::HOST, "localhost").header("cookie", cookie)
        .header(header::CONTENT_TYPE, "application/octet-stream").header(header::ACCEPT_ENCODING, "gzip").body(Body::from(body)).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let (status, headers) = (res.status(), res.headers().clone());
    (status, headers, res.into_body().collect().await.unwrap().to_bytes().to_vec())
}

const FILE: &str = "aaaabbbbccccddddeeeeffff00001111";
const MINE: &str = "11112222333344445555666677778888";

#[tokio::test]
async fn attachments_follow_the_notes_that_use_them() {
    let c = Classe::nuova().await;
    let (_, nerd) = c.iscrivi("nerd", "nerd", 3).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;
    let (_, luca) = c.iscrivi("luca", "alunno", 5).await;
    let photo: Vec<u8> = (0..400_000u32).map(|i| (i % 7) as u8).collect();
    let up = format!("/api/files/{FILE}?group_id={}", c.group);
    let get = format!("/api/files/{FILE}");

    let (s, _, b) = raw(&c.app, Method::PUT, &up, photo.clone(), &anna).await;
    assert_eq!(s, StatusCode::OK, "piu' grande del limite delle richieste normali: {}", String::from_utf8_lossy(&b));
    assert_eq!(raw(&c.app, Method::PUT, &up, photo.clone(), &anna).await.0, StatusCode::OK, "rimandato, non cambia niente");
    assert_eq!(raw(&c.app, Method::PUT, &up, vec![1; 10], &anna).await.0, StatusCode::CONFLICT);
    assert_eq!(raw(&c.app, Method::PUT, &up, photo.clone(), &luca).await.0, StatusCode::CONFLICT, "non si prende il posto di un altro");
    let (s, h, bytes) = raw(&c.app, Method::GET, &get, vec![], &anna).await;
    assert_eq!((s, bytes == photo), (StatusCode::OK, true));
    assert_eq!(h[header::CONTENT_TYPE], "application/octet-stream");
    assert!(!h.contains_key(header::CONTENT_ENCODING), "i file non si ricomprimono");
    let on_disk = std::fs::read(c.state.cfg.files_dir().join(FILE)).unwrap();
    assert!(on_disk.len() > photo.len() && !on_disk.windows(64).any(|w| w == &photo[..64]), "sul disco e' cifrato");

    // Finche' nessuna nota leggibile lo usa, gli altri non lo scaricano.
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &nerd).await.0, StatusCode::NOT_FOUND);
    let (s, n) = c.post("/api/notes", json!({"group_id": c.group, "title": "Foto", "body": format!("![lavagna.jpg](allegato:{FILE})")}), &anna).await;
    assert_eq!(s, StatusCode::OK, "{n}");
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &nerd).await.0, StatusCode::OK, "chi approva lo vede");
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &luca).await.0, StatusCode::NOT_FOUND, "i compagni non ancora");
    c.post(&format!("/api/notes/{}/review", n["id"].as_str().unwrap()), json!({"rev":1,"approve":true}), &nerd).await;
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &luca).await.0, StatusCode::OK);
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &c.admin).await.0, StatusCode::FORBIDDEN);

    // Quelli delle note private sono solo di chi li carica.
    let private = format!("/api/files/{MINE}");
    assert_eq!(raw(&c.app, Method::PUT, &private, vec![9; 100], &luca).await.0, StatusCode::OK);
    assert_eq!(raw(&c.app, Method::GET, &private, vec![], &nerd).await.0, StatusCode::NOT_FOUND);
    assert_eq!(raw(&c.app, Method::PUT, "/api/files/..%2Fsecrets", vec![9; 4], &luca).await.0, StatusCode::BAD_REQUEST);
    let too_big = vec![0u8; taskhit_server::files::MAX_FILE_BYTES + 1];
    assert_eq!(raw(&c.app, Method::PUT, &format!("/api/files/{}?group_id={}", "9".repeat(32), c.group), too_big, &luca).await.0, StatusCode::BAD_REQUEST);

    // La nota privata dichiara i suoi: cosi' restano. Quello che nessuno usa sparisce dopo una settimana.
    let (s, _, b) = send(&c.app, Method::PUT, &format!("/api/personal-notes/{}", "c".repeat(32)), Some(json!({"payload": B64.encode([1u8; 40]), "rev": 0, "files": [MINE]})), &[("cookie", &luca)]).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let lone = "2".repeat(32);
    assert_eq!(raw(&c.app, Method::PUT, &format!("/api/files/{lone}"), vec![7; 50], &luca).await.0, StatusCode::OK);
    let now = taskhit_server::ratelimit::now_secs() as i64;
    taskhit_server::files::purge(&c.state, now).await.unwrap();
    assert_eq!(raw(&c.app, Method::GET, &format!("/api/files/{lone}"), vec![], &luca).await.0, StatusCode::OK, "appena arrivato: si aspetta");
    taskhit_server::files::purge(&c.state, now + 8 * 86_400).await.unwrap();
    assert_eq!(raw(&c.app, Method::GET, &format!("/api/files/{lone}"), vec![], &luca).await.0, StatusCode::NOT_FOUND);
    assert_eq!(raw(&c.app, Method::GET, &private, vec![], &luca).await.0, StatusCode::OK);
    assert_eq!(raw(&c.app, Method::GET, &get, vec![], &luca).await.0, StatusCode::OK);
}

/// Gli allegati nella cartella comune dei backup (o delle copie).
fn pooled(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir.join("allegati")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default()
}

async fn restored_file(archive: Vec<u8>, copies: Option<std::path::PathBuf>) -> (Value, StatusCode, Vec<u8>) {
    let (new, _dir) = app(|cfg| cfg.paths.backup_copy_dir = copies);
    let (s, done) = send_bytes(&new, "/api/setup/restore", archive, &[]).await;
    assert_eq!(s, StatusCode::OK, "{done}");
    let (s, h, body) = send(&new, Method::POST, "/api/auth/login", Some(json!({"username":"anna Prova","auth_key":key(4)})), &[]).await;
    assert_eq!(s, StatusCode::OK, "{body}");
    let (s, _, bytes) = raw(&new, Method::GET, &format!("/api/files/{FILE}"), vec![], &cookie_of(&h)).await;
    (done, s, bytes)
}

#[tokio::test]
async fn backups_keep_each_attachment_once_and_complete_downloads_carry_it() {
    let outside = std::env::temp_dir().join(format!("taskhit-copie-{}", auth::random_hex(8)));
    std::fs::create_dir_all(&outside).unwrap();
    let copies = outside.clone();
    let c = Classe::con(move |cfg| cfg.paths.backup_copy_dir = Some(copies)).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;
    let data = vec![42u8; 200_000];
    assert_eq!(raw(&c.app, Method::PUT, &format!("/api/files/{FILE}"), data.clone(), &anna).await.0, StatusCode::OK);

    let first = backup_now(&c.app, &c.admin).await;
    let second = backup_now(&c.app, &c.admin).await;
    let backups = c.state.cfg.backups_dir();
    assert_eq!(pooled(&backups).len(), 1, "due backup, un allegato solo");
    assert_eq!(pooled(&outside).len(), 1);
    let (_, list) = c.get("/api/backups", &c.admin).await;
    for item in list["items"].as_array().unwrap() {
        assert_eq!(item["attachments"], 1, "{item}");
        assert!(item["size"].as_u64().unwrap() < item["attachments_size"].as_u64().unwrap() + 2_000_000);
    }

    // Completo: basta a se stesso. Solo dati: i file si ritrovano nella cartella delle copie, se c'e'.
    let (s, complete) = download(&c.app, &first, &c.admin).await;
    assert_eq!(s, StatusCode::OK);
    let (s, light) = download(&c.app, &format!("{first}?solo_dati=true"), &c.admin).await;
    assert_eq!(s, StatusCode::OK);
    assert!(complete.len() > light.len() + data.len());
    assert_eq!(light.len() as u64, std::fs::metadata(backups.join(&first)).unwrap().len());
    let (done, s, bytes) = restored_file(complete.clone(), None).await;
    assert_eq!((done["missing"].clone(), s, bytes == data), (json!(0), StatusCode::OK, true));
    let (done, s, bytes) = restored_file(light.clone(), Some(outside.clone())).await;
    assert_eq!((done["missing"].clone(), s, bytes == data), (json!(0), StatusCode::OK, true));
    let (done, s, _) = restored_file(light.clone(), None).await;
    assert_eq!((done["missing"].clone(), s), (json!(1), StatusCode::NOT_FOUND));

    // Un archivio completo caricato di nuovo non raddoppia l'allegato.
    let (s, item) = send_bytes(&c.app, "/api/backups/upload", complete, &[("cookie", &c.admin)]).await;
    assert_eq!((s, item["attachments"].clone()), (StatusCode::OK, json!(1)), "{item}");
    assert!(item["size"].as_u64().unwrap() <= light.len() as u64 + 4096);
    assert_eq!(pooled(&backups).len(), 1);

    // Il file sparisce dall'app, ma resta finche' un backup lo richiama; il ripristino lo riporta.
    let now = taskhit_server::ratelimit::now_secs() as i64;
    taskhit_server::files::purge(&c.state, now).await.unwrap();
    taskhit_server::files::purge(&c.state, now + 8 * 86_400).await.unwrap();
    assert_eq!(raw(&c.app, Method::GET, &format!("/api/files/{FILE}"), vec![], &anna).await.0, StatusCode::NOT_FOUND);
    // La copia sul disco sparisce al giro dopo un'ora: qui la si toglie a mano.
    std::fs::remove_file(c.state.cfg.files_dir().join(FILE)).unwrap();
    let (s, done) = c.post(&format!("/api/backups/{second}/restore"), json!({"auth_key": key(1)}), &c.admin).await;
    assert_eq!((s, done["missing"].clone()), (StatusCode::OK, json!(0)), "{done}");
    assert!(c.state.cfg.files_dir().join(FILE).is_file());

    // Tolto l'ultimo backup che lo richiama, lascia anche la cartella comune.
    let (_, h, _) = send(&c.app, Method::POST, "/api/auth/login", Some(json!({"username":"admin prova","auth_key":key(1)})), &[]).await;
    let admin = cookie_of(&h);
    let (_, list) = c.get("/api/backups", &admin).await;
    let names: Vec<String> = list["items"].as_array().unwrap().iter().map(|i| i["name"].as_str().unwrap().to_owned()).collect();
    for (i, name) in names.iter().enumerate() {
        assert_eq!(pooled(&backups).len(), 1, "ne restano {}", names.len() - i);
        assert_eq!(c.post(&format!("/api/backups/{name}/delete"), json!({}), &admin).await.0, StatusCode::OK);
    }
    assert_eq!(pooled(&backups).len(), 0);
    assert_eq!(pooled(&outside).len(), 1, "la cartella delle copie non si sfoltisce da qui");
}

#[tokio::test]
async fn notes_are_linked_to_events_directly_or_on_request() {
    let c = Classe::nuova().await;
    let (_, rap) = c.iscrivi("rap", "rappresentante", 2).await;
    let (_, nerd) = c.iscrivi("nerd", "nerd", 3).await;
    let (_, anna) = c.iscrivi("anna", "alunno", 4).await;
    let (_, luca) = c.iscrivi("luca", "alunno", 5).await;
    c.post("/api/events", c.evento("Verifica"), &rap).await;
    let event = c.eventi(&anna).await[0]["id"].as_str().unwrap().to_owned();
    let (_, n) = c.post("/api/notes", json!({"group_id": c.group, "title": "Limiti", "body": "uno"}), &rap).await;
    let note = n["id"].clone();
    let (_, f) = c.post("/api/note-folders", json!({"group_id": c.group, "name": "Ripasso"}), &nerd).await;
    let links = |b: Value| b["links"].as_array().unwrap().clone();
    let news = |b: &Value| -> Vec<String> {
        b["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "note" && i["read"] == false).map(|i| i["payload"]["action"].as_str().unwrap().to_owned()).filter(|a| a.starts_with("link") || a == "refused").collect()
    };

    let (s, asked) = c.post("/api/note-links", json!({"event_id": event, "note_id": note}), &anna).await;
    assert_eq!((s, asked["pending"].clone()), (StatusCode::OK, json!(true)), "{asked}");
    assert_eq!(links(c.get("/api/notes", &luca).await.1).len(), 0, "in attesa: gli altri non la vedono");
    assert_eq!(links(c.get("/api/notes", &anna).await.1)[0]["can_delete"], true);
    assert_eq!(news(&c.get("/api/inbox", &nerd).await.1), ["link"]);
    let decide = format!("/api/note-links/{}/decide", asked["id"].as_str().unwrap());
    assert_eq!(c.post(&decide, json!({"approve": true}), &luca).await.0, StatusCode::FORBIDDEN);
    assert_eq!(c.post(&decide, json!({"approve": true}), &nerd).await.0, StatusCode::OK);
    assert_eq!(news(&c.get("/api/inbox", &anna).await.1), ["linked"]);
    assert_eq!(news(&c.get("/api/inbox", &rap).await.1).len(), 0, "la richiesta e' evasa per tutti");
    let seen = links(c.get("/api/notes", &luca).await.1);
    assert_eq!((seen[0]["note_id"].clone(), seen[0]["event_title"].clone(), seen[0]["can_delete"].clone()), (note.clone(), json!("Verifica"), json!(false)));
    let remove = format!("/api/note-links/{}/delete", asked["id"].as_str().unwrap());
    assert_eq!(c.post(&remove, json!({}), &anna).await.0, StatusCode::FORBIDDEN, "una volta collegata la toglie chi approva");

    // Rappresentanti e nerd collegano subito, anche una cartella; una richiesta si puo' rifiutare.
    let (s, direct) = c.post("/api/note-links", json!({"event_id": event, "folder_id": f["id"]}), &nerd).await;
    assert_eq!((s, direct["pending"].clone()), (StatusCode::OK, json!(false)), "{direct}");
    let (_, meta) = c.get("/api/meta", &rap).await;
    let (s, subject) = c.post("/api/note-links", json!({"event_id": event, "tag_id": meta["tags"][0]["id"], "group_id": c.group}), &luca).await;
    assert_eq!(s, StatusCode::OK, "{subject}");
    c.post(&format!("/api/note-links/{}/decide", subject["id"].as_str().unwrap()), json!({"approve": false}), &rap).await;
    assert_eq!(news(&c.get("/api/inbox", &luca).await.1), ["refused"]);
    assert_eq!(links(c.get("/api/notes", &luca).await.1).len(), 2);

    // Una nota non ancora pubblicata non si collega; un evento che non si vede non esiste.
    let (_, waiting) = c.post("/api/notes", json!({"group_id": c.group, "title": "Bozza"}), &anna).await;
    assert_eq!(c.post("/api/note-links", json!({"event_id": event, "note_id": waiting["id"]}), &anna).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(c.post("/api/note-links", json!({"event_id": "0".repeat(32), "note_id": note}), &rap).await.0, StatusCode::NOT_FOUND);
    c.post(&remove, json!({}), &rap).await;
    assert_eq!(links(c.get("/api/notes", &luca).await.1).len(), 1);
}
