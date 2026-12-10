// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Discogs as a second source for CD details and covers (project owner, 2026-12-08): the fallback by the barcode of the case, the
//! search by hand on the CD page, the cover for `cd_rip` and `set_cover_from_discogs`, and the token that no page shows. The drive is
//! the fake of the other CD tests; Discogs is a fake that serves recorded answers. There is no internet.

mod common;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use common::audio::make_mp3;
use common::{book, open};
use david_server::admin::pages::AdminUi;
use david_server::auth::csrf_token;
use david_server::cdimport::CdService;
use david_server::cdrive::fake::{FakeDrives, disc, disc_sectors};
use david_server::musicbrainz::{Lookup, LookupError, Service};
use david_server::{Store, tags};
use serde_json::{Value, json};
use tower::ServiceExt;

const TOKEN: &str = "AbCdEf0123456789AbCdEf0123456789AbCdEf01";
const BARCODE: &str = "4010276005247";
const RELEASE: &str = include_str!("data/discogs-release.json");
const SEARCH: &str = include_str!("data/discogs-search.json");
const JPEG: &[u8] = include_bytes!("data/caa-front-500.jpg");
const PIN: &str = "483920";

/// One request the fake was asked.
#[derive(Debug, Clone)]
struct Asked {
    service: Service,
    url: String,
    agent: String,
    auth: Option<String>,
}

/// The internet, replaced: answers by a part of the address, and writes down what was asked and with which headers.
#[derive(Default)]
struct Fake {
    answers: Mutex<Vec<(String, Option<Vec<u8>>)>>,
    asked: Mutex<Vec<Asked>>,
}

impl Fake {
    fn on(&self, part: &str, body: Option<&[u8]>) {
        self.answers.lock().unwrap().push((part.to_owned(), body.map(<[u8]>::to_vec)));
    }
    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }
    fn discogs_asked(&self) -> Vec<Asked> {
        self.asked().into_iter().filter(|a| matches!(a.service, Service::Discogs | Service::DiscogsImage)).collect()
    }
    /// The recorded answers of Discogs: the barcode and the catalogue number find the search, the release has its tracks and pictures,
    /// another release of the search is not there, one more has no picture. MusicBrainz knows no disc.
    fn discogs(&self) {
        self.on(&format!("barcode={BARCODE}"), Some(SEARCH.as_bytes()));
        self.on("catno=431", Some(SEARCH.as_bytes()));
        self.on("catno=", Some(br#"{"results":[]}"#));
        self.on("q=", Some(br#"{"results":[]}"#));
        self.on("/releases/1234567", Some(RELEASE.as_bytes()));
        self.on("/releases/7654321", None);
        self.on("/releases/999999", None);
        let bare = RELEASE.replace("\"id\": 1234567", "\"id\": 2222222").replace("\"images\": [", "\"no_images\": [");
        self.on("/releases/2222222", Some(bare.as_bytes()));
        self.on("https://i.discogs.com/primary.jpg", Some(JPEG));
        self.on("/ws/2/discid/", Some(br#"{"releases":[]}"#));
    }
}

impl Lookup for Fake {
    fn get(&self, service: Service, url: &str, user_agent: &str, max: usize) -> Result<Option<Vec<u8>>, LookupError> {
        self.get_with(service, url, user_agent, &[], max)
    }

    fn get_with(&self, service: Service, url: &str, user_agent: &str, headers: &[(&str, &str)], _max: usize) -> Result<Option<Vec<u8>>, LookupError> {
        let auth = headers.iter().find(|(n, _)| n.eq_ignore_ascii_case("authorization")).map(|(_, v)| (*v).to_owned());
        self.asked.lock().unwrap().push(Asked { service, url: url.to_owned(), agent: user_agent.to_owned(), auth });
        for (part, body) in self.answers.lock().unwrap().iter() {
            if url.contains(part.as_str()) {
                return Ok(body.clone());
            }
        }
        Err(LookupError::Failed("no answer prepared".into()))
    }
}

async fn with_token(store: &Store) {
    store.save_settings(&[("discogs_token".to_owned(), TOKEN.to_owned())]).await.unwrap();
}

// ---------------------------------------------------------------------------------------------------------------
// MCP

struct Mcp {
    router: Router,
    store: Store,
    cd: CdService,
    drive: Arc<FakeDrives>,
    fake: Arc<Fake>,
    library: tempfile::TempDir,
    token: String,
    reader: String,
    _dir: tempfile::TempDir,
}

async fn mcp() -> Mcp {
    let (dir, store) = open().await;
    let admin = store.create_profile("Boss", true).await.unwrap();
    let library = tempfile::TempDir::new().unwrap();
    let drive = FakeDrives::with_drive("/dev/fake0");
    let fake = Arc::new(Fake::default());
    fake.discogs();
    let cd = CdService::with_backend(dir.path(), fake.clone(), drive.clone());
    store.save_settings(&[("min_free_gb".to_owned(), "0".to_owned()), ("cd_title_pattern".to_owned(), "track_title".to_owned())]).await.unwrap();
    let token = store.create_mcp_token("llm", true, admin).await.unwrap();
    let reader = store.create_mcp_token("reader", false, admin).await.unwrap();
    let router = david_server::mcp::router(david_server::mcp::McpState { store: store.clone(), library: Some(library.path().to_owned()), cd: cd.clone(), uploads: None });
    Mcp { router, store, cd, drive, fake, library, token, reader, _dir: dir }
}

async fn tool(m: &Mcp, token: &str, name: &str, args: Value) -> (bool, Value) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } });
    let req = Request::builder().method("POST").uri("/mcp").header(header::CONTENT_TYPE, "application/json").header(header::AUTHORIZATION, format!("Bearer {token}")).body(Body::from(body.to_string())).unwrap();
    let res = m.router.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let j: Value = serde_json::from_slice(&to_bytes(res.into_body(), 8 * 1024 * 1024).await.unwrap()).unwrap();
    let text = j["result"]["content"][0]["text"].as_str().unwrap_or_default().to_owned();
    (j["result"]["isError"].as_bool().unwrap_or(false), serde_json::from_str(&text).unwrap_or(Value::String(text)))
}

async fn insert(m: &Mcp, d: david_server::cdrive::fake::Disc) {
    m.drive.edit("/dev/fake0", |u| {
        u.disc = Some(d);
        u.tray_open = false;
        u.changed = true;
    });
    m.cd.refresh_drives("", true).await;
}

#[tokio::test]
async fn the_fallback_offers_a_discogs_release_only_for_the_barcode_with_fitting_tracks() {
    let m = mcp().await;
    m.store.save_settings(&[("musicbrainz_contact".to_owned(), "test@example.org".to_owned())]).await.unwrap();
    // Three tracks of two minutes each: the first disc of the recorded release (2:00, 2:01, 1:58).
    insert(&m, disc(3)).await;

    // Without a token nothing is asked of Discogs, barcode or not.
    let (err, st) = tool(&m, &m.token, "cd_drive", json!({ "barcode": BARCODE })).await;
    assert!(!err, "{st}");
    assert_eq!((st["lookup"]["status"].as_str(), st["lookup"]["discogs_token_set"].as_bool()), (Some("no_match"), Some(false)), "{st}");
    assert!(m.fake.discogs_asked().is_empty(), "{:?}", m.fake.asked());

    with_token(&m.store).await;
    // With a token but without a barcode: no guesses, nothing is asked.
    let (_, st) = tool(&m, &m.token, "cd_drive", json!({})).await;
    assert_eq!(st["lookup"]["status"], "no_match", "{st}");
    assert!(m.fake.discogs_asked().is_empty());
    // A barcode with a wrong check digit is refused.
    let (err, msg) = tool(&m, &m.token, "cd_drive", json!({ "barcode": "4010276005248" })).await;
    assert!(err && msg.to_string().contains("barcode"), "{msg}");

    // The barcode of the case: the release whose first disc fits is offered, the one Discogs does not have is not.
    let (err, st) = tool(&m, &m.token, "cd_drive", json!({ "barcode": "4 010276 005247" })).await;
    assert!(!err, "{st}");
    assert_eq!(st["lookup"]["status"], "discogs", "{st}");
    let found = st["lookup"]["candidates"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{st}");
    let c = &found[0];
    assert_eq!((c["source"].as_str(), c["discogs_release"].as_u64(), c["release_id"].as_str()), (Some("discogs"), Some(1234567), Some("")), "{c}");
    assert_eq!((c["author"].as_str(), c["title"].as_str(), c["year"].as_str(), c["barcode"].as_str()), (Some("Wiener Philharmoniker & Herbert von Karajan"), Some("Die Zauberflöte (Auszüge)"), Some("1991"), Some(BARCODE)));
    assert_eq!(c["tracks"], json!(["Ouvertüre", "Akt 1: Der Vogelfänger bin ich ja", "Akt 1: Dies Bildnis ist bezaubernd schön"]), "headings left out, the movements of an index are tracks");
    assert_eq!((c["disc"].as_u64(), c["discs_total"].as_u64(), c["cover"].as_str(), c["disc_id_matched"].as_bool()), (Some(1), Some(2), Some("discogs:1234567"), Some(false)));
    // Every request to Discogs carries the token and a User-Agent that names no person; the token is in no answer.
    let asked = m.fake.discogs_asked();
    assert!(!asked.is_empty());
    for a in &asked {
        assert_eq!(a.auth.as_deref(), Some(format!("Discogs token={TOKEN}").as_str()), "{a:?}");
        assert!(a.agent.starts_with("David/") && !a.agent.contains('@') && !a.agent.contains("Bernau"), "{a:?}");
        assert!(a.url.starts_with("https://api.discogs.com/") && !a.url.contains(TOKEN), "{a:?}");
    }
    assert!(!st.to_string().contains(TOKEN));

    // Another number of tracks, or a track six seconds longer: nothing is offered.
    insert(&m, disc(4)).await;
    let (_, st) = tool(&m, &m.token, "cd_drive", json!({ "barcode": BARCODE })).await;
    assert_eq!((st["lookup"]["status"].as_str(), st["lookup"]["candidates"].as_array().map(Vec::len)), (Some("no_match"), Some(0)), "{st}");
    insert(&m, disc_sectors(3, 9450)).await;
    let (_, st) = tool(&m, &m.token, "cd_drive", json!({ "barcode": BARCODE })).await;
    assert_eq!(st["lookup"]["status"], "no_match", "{st}");
    // A barcode that Discogs does not know: nothing either (the search answers with no result).
    m.fake.on("barcode=4006381333931", Some(br#"{"results":[]}"#));
    insert(&m, disc(3)).await;
    let (_, st) = tool(&m, &m.token, "cd_drive", json!({ "barcode": "4006381333931" })).await;
    assert_eq!(st["lookup"]["status"], "no_match", "{st}");
}

#[tokio::test]
async fn cd_rip_takes_the_cover_of_a_discogs_release() {
    let m = mcp().await;
    insert(&m, disc(3)).await;
    let args = |dry: bool| json!({ "author": "Karajan", "title": "Zauberflöte", "tracks": ["A", "B", "C"], "kind": "audiobook", "discogs_release": 1234567, "dry_run": dry });
    // Without a token the dry run says why there will be no cover.
    let (err, plan) = tool(&m, &m.token, "cd_rip", args(true)).await;
    assert!(!err, "{plan}");
    assert_eq!(plan["cover"], "none", "{plan}");
    assert!(plan["warnings"].to_string().contains("no Discogs token"), "{plan}");
    with_token(&m.store).await;
    let (_, plan) = tool(&m, &m.token, "cd_rip", args(true)).await;
    assert_eq!(plan["cover"], "Discogs release 1234567", "{plan}");
    assert!(!plan["warnings"].to_string().contains("no cover"), "{plan}");
    // Not a release number.
    let mut bad = args(true);
    bad["discogs_release"] = json!("abc");
    assert!(tool(&m, &m.token, "cd_rip", bad).await.0);
    let (_, help) = tool(&m, &m.token, "help_for", json!({ "tool": "cd_rip" })).await;
    assert!(help["parameters"]["properties"]["discogs_release"]["description"].as_str().unwrap().contains("cover"), "{help}");

    if !common::audio::ffmpeg_available() {
        return;
    }
    let work = tempfile::TempDir::new().unwrap();
    let path = work.path().join("t.mp3");
    common::audio::make(&path, &["-c:a", "libmp3lame", "-b:a", "64k", "-ar", "24000", "-ac", "2"], &[("title", "Teil")]);
    *m.drive.mp3.lock().unwrap() = std::fs::read(path).unwrap();
    let root = m.library.path().canonicalize().unwrap().to_string_lossy().into_owned();
    m.store.save_import_criteria(&[root], david_server::RatingRule::Manual).await.unwrap();
    m.store.unlock_import("test").await.unwrap();
    let (err, started) = tool(&m, &m.token, "cd_rip", args(false)).await;
    assert!(!err, "{started}");
    let id = started["job_id"].as_i64().unwrap();
    let mut done = Value::Null;
    for _ in 0..300 {
        done = tool(&m, &m.token, "cd_progress", json!({ "job": id })).await.1;
        if done["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(done["state"], "done", "{done}");
    let file = walk(m.library.path()).into_iter().find(|p| p.extension().is_some_and(|e| e == "mp3")).expect("a ripped file");
    assert_eq!(tags::embedded_cover(&file).map(|(_, b)| b), Some(JPEG.to_vec()), "the primary picture of the release is the cover");
    // Without a barcode of its own the EAN of the release went into the tags.
    assert_eq!(tags::read(&file).unwrap().barcode.as_deref(), Some(BARCODE));
    let image = m.fake.discogs_asked().into_iter().find(|a| a.service == Service::DiscogsImage).expect("the picture was fetched");
    assert_eq!(image.url, "https://i.discogs.com/primary.jpg");
}

fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// An album of two real MP3 files, imported; its id.
async fn album(m: &Mcp) -> i64 {
    let b = book("Follett", "Winter", &[2]);
    let folder = m.library.path().join(&b.folder);
    for t in &b.tracks {
        make_mp3(&folder.join(&t.file), &[("title", "x")]);
    }
    let name = b.folder.clone();
    m.store.import_books(vec![b]).await.unwrap();
    m.store.find_book(&name).await.unwrap().unwrap().id
}

#[tokio::test]
async fn set_cover_from_discogs_sets_the_cover_and_refuses_what_it_cannot_do() {
    if !common::audio::ffmpeg_available() {
        return;
    }
    let m = mcp().await;
    let id = album(&m).await;
    // The tool is listed as one that writes, with help and an example.
    let (_, list) = tool(&m, &m.token, "list", json!({})).await;
    let entry = list["tools"].as_array().unwrap().iter().find(|t| t["name"] == "set_cover_from_discogs").cloned().expect("listed");
    assert_eq!(entry["changes_files"], true);
    let (_, help) = tool(&m, &m.token, "help_for", json!({ "tool": "set_cover_from_discogs" })).await;
    assert_eq!(help["example"]["release"], 1234567, "{help}");
    assert!(help["description"].as_str().unwrap().contains("primary picture"), "{help}");

    // No token: refused, nothing asked.
    let (err, msg) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id, "release": 1234567 })).await;
    assert!(err && msg.as_str().unwrap().contains("no_discogs_token"), "{msg}");
    assert!(m.fake.discogs_asked().is_empty());
    with_token(&m.store).await;
    // A token that may only read, a release Discogs does not have, a release without a picture, no release number.
    let (err, msg) = tool(&m, &m.reader, "set_cover_from_discogs", json!({ "id": id, "release": 1234567 })).await;
    assert!(err && msg.as_str().unwrap().contains("only read"), "{msg}");
    let (err, msg) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id, "release": 999999 })).await;
    assert!(err && msg.as_str().unwrap().contains("Discogs has no release 999999"), "{msg}");
    let (err, msg) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id, "release": 2222222 })).await;
    assert!(err && msg.as_str().unwrap().contains("has no picture"), "{msg}");
    let (err, msg) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id })).await;
    assert!(err && msg.as_str().unwrap().contains("release is required"), "{msg}");
    let folder = m.library.path().join("Follett/Winter");
    assert!(!folder.join("cover.jpg").exists());

    // The primary picture becomes the folder file and is embedded in every track; the change log names the release.
    let (err, done) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id, "release": 1234567 })).await;
    assert!(!err, "{done}");
    assert_eq!((done["folder_file"].as_str(), done["type"].as_str(), done["embedded_in"].as_u64()), (Some("cover.jpg"), Some("image/jpeg"), Some(2)), "{done}");
    assert_eq!(std::fs::read(folder.join("cover.jpg")).unwrap(), JPEG);
    assert_eq!(tags::embedded_cover(&folder.join("Winter_CD01_TR01.mp3")).map(|(_, b)| b), Some(JPEG.to_vec()));
    let log = m.store.tag_changes(id, 10).await.unwrap();
    assert!(format!("{log:?}").contains("Discogs release 1234567"), "{log:?}");

    // A picture larger than the cover size of the settings is made smaller.
    m.store.save_settings(&[("cd_cover_px".to_owned(), "100".to_owned())]).await.unwrap();
    m.store.cd_cache_clear().await.unwrap();
    let (err, done) = tool(&m, &m.token, "set_cover_from_discogs", json!({ "id": id, "release": 1234567 })).await;
    assert!(!err, "{done}");
    let small = image::load_from_memory(&std::fs::read(folder.join("cover.jpg")).unwrap()).unwrap();
    assert_eq!((small.width(), small.height()), (100, 100));
}

// ---------------------------------------------------------------------------------------------------------------
// The CD page and the settings

struct App {
    router: Router,
    store: Store,
    cd: CdService,
    drive: Arc<FakeDrives>,
    fake: Arc<Fake>,
    _dir: tempfile::TempDir,
}

async fn app() -> App {
    let (dir, store) = open().await;
    let boss = store.create_profile("Boss", true).await.unwrap();
    store.set_pin(boss, PIN).await.unwrap();
    let drive = FakeDrives::with_drive("/dev/fake0");
    let fake = Arc::new(Fake::default());
    fake.discogs();
    let cd = CdService::with_backend(dir.path(), fake.clone(), drive.clone());
    let state = david_server::web::AppState {
        store: store.clone(),
        mcp: false,
        listen: "127.0.0.1:8484".parse().unwrap(),
        fingerprint: None,
        ca_host: None,
        ui: Arc::new(AdminUi::new().unwrap()),
        secure_cookie: false,
        library: None,
        uploads: david_server::upload::Uploads::start(store.clone(), dir.path()),
        cd: cd.clone(),
        features: Default::default(),
    };
    App { router: david_server::web::router(state), store, cd, drive, fake, _dir: dir }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

async fn send(a: &App, req: Request<Body>) -> Reply {
    let res = a.router.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.unwrap();
    Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&bytes).into_owned() }
}

#[derive(Default, Clone, Copy)]
struct Opts<'a> {
    cookie: Option<&'a str>,
    csrf: Option<&'a str>,
    lang: Option<&'a str>,
}

fn get(uri: &str, o: Opts) -> Request<Body> {
    let mut b = Request::builder().method("GET").uri(uri).header("hx-request", "true");
    if let Some(c) = o.cookie {
        b = b.header(header::COOKIE, c);
    }
    if let Some(l) = o.lang {
        b = b.header(header::ACCEPT_LANGUAGE, l);
    }
    b.body(Body::empty()).unwrap()
}

fn post(uri: &str, body: &str, o: Opts) -> Request<Body> {
    let mut b = Request::builder().method("POST").uri(uri).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded").header("hx-request", "true");
    if let Some(c) = o.cookie {
        b = b.header(header::COOKIE, c);
    }
    if let Some(t) = o.csrf {
        b = b.header("x-csrf-token", t);
    }
    if let Some(l) = o.lang {
        b = b.header(header::ACCEPT_LANGUAGE, l);
    }
    b.body(Body::from(body.to_owned())).unwrap()
}

fn form(fields: &[(&str, &str)]) -> String {
    serde_urlencoded::to_string(fields).unwrap()
}

/// Signs in as Boss the way a browser does; the cookie header value and the CSRF token.
async fn sign_in(a: &App) -> (String, String) {
    let page = send(a, Request::builder().uri("/admin/login").body(Body::empty()).unwrap()).await;
    let cookie = page.headers.get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_owned();
    let marker = "name=\"csrf\" value=\"";
    let start = page.body.find(marker).unwrap() + marker.len();
    let token = page.body[start..].split('"').next().unwrap().to_owned();
    let r = send(a, Request::builder().method("POST").uri("/admin/login").header(header::CONTENT_TYPE, "application/x-www-form-urlencoded").header(header::COOKIE, &cookie).body(Body::from(format!("name=Boss&pin={PIN}&csrf={token}"))).unwrap()).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "{}", r.body);
    let pair = r.headers.get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_owned();
    let session = pair.strip_prefix("david_session=").unwrap().to_owned();
    (pair, csrf_token(&session))
}

async fn put_in(a: &App) -> String {
    a.drive.edit("/dev/fake0", |u| {
        u.disc = Some(disc(3));
        u.tray_open = false;
        u.changed = true;
    });
    a.cd.refresh_drives("", true).await;
    a.cd.drives.snapshot().0[0].disc_id.clone().unwrap()
}

/// The value of an input field of a page (`name="<name>" value="..."`).
fn value_of(page: &str, name: &str) -> String {
    let marker = format!("name=\"{name}\" value=\"");
    page.split(&marker).nth(1).and_then(|r| r.split('"').next()).unwrap_or_default().to_owned()
}

#[tokio::test]
async fn the_cd_page_searches_discogs_by_hand_and_takes_over_a_chosen_release() {
    let a = app().await;
    let (cookie, _) = sign_in(&a).await;
    let en = Opts { cookie: Some(&cookie), ..Default::default() };
    let de = Opts { lang: Some("de"), ..en };
    let disc_id = put_in(&a).await;

    // Without a token the page says why Discogs is not asked, and offers no search.
    let p = send(&a, get("/admin/rpc/cd.drive", en)).await.body;
    assert!(p.contains("Discogs is not asked: there is no Discogs token") && !p.contains("id=\"cd-dq\""), "{p}");
    let p = send(&a, get("/admin/rpc/cd.drive", de)).await.body;
    assert!(p.contains("Discogs wird nicht gefragt") && !p.contains("id=\"cd-dq\""), "{p}");
    assert!(a.fake.discogs_asked().is_empty());

    with_token(&a.store).await;
    let p = send(&a, get("/admin/rpc/cd.drive", en)).await.body;
    assert!(p.contains("Search Discogs by hand (catalogue number, barcode or title and artist)") && p.contains("id=\"cd-dq\""), "{p}");
    let p = send(&a, get("/admin/rpc/cd.drive", de)).await.body;
    assert!(p.contains("Discogs von Hand durchsuchen") && p.contains(">Suchen<"), "{p}");
    // Nothing is asked of Discogs before somebody searches.
    assert!(a.fake.discogs_asked().is_empty(), "{:?}", a.fake.asked());

    // A catalogue number: the releases found, with label, number and country, each to be chosen.
    let p = send(&a, get("/admin/rpc/cd.drive?dq=431+080-2", en)).await.body;
    assert!(p.contains("Herbert von Karajan: Die Zauberflöte (Auszüge) (1991)") && p.contains("431 080-2") && p.contains("Germany"), "{p}");
    assert!(p.contains("dpick=1234567") && p.contains("Andere Ausgabe"), "{p}");
    assert!(a.fake.discogs_asked().iter().any(|x| x.url.contains("catno=431%20080-2")), "{:?}", a.fake.asked());
    // Words that find nothing say so.
    let p = send(&a, get("/admin/rpc/cd.drive?dq=gibt+es+nicht", de)).await.body;
    assert!(p.contains("Discogs hat dazu keine Ausgabe gefunden"), "{p}");

    // Chosen with all three tracks of the disc: the form takes over author, title, year and the titles, and remembers the release for the cover.
    let all = format!("/admin/rpc/cd.drive?dpick=1234567&dq=431+080-2&sel=1&disc_id={disc_id}&only=1&only=2&only=3");
    let p = send(&a, get(&all, en)).await.body;
    assert_eq!(value_of(&p, "author"), "Wiener Philharmoniker &amp; Herbert von Karajan", "{p}");
    assert_eq!((value_of(&p, "title").as_str(), value_of(&p, "year").as_str(), value_of(&p, "discogs_release").as_str(), value_of(&p, "mbid").as_str()), ("Die Zauberflöte (Auszüge)", "1991", "1234567", ""), "{p}");
    assert_eq!(value_of(&p, "barcode"), BARCODE);
    assert!(p.contains("Ouvertüre") && p.contains("Akt 1: Dies Bildnis ist bezaubernd schön") && !p.contains("CD 1</td>"), "{p}");
    assert!(!p.contains("tracks on Discogs"), "{p}");

    // Two tracks chosen, but the release has 3 + 1: it says so and fills no titles.
    let two = format!("/admin/rpc/cd.drive?dpick=1234567&sel=1&disc_id={disc_id}&only=1&only=2");
    let p = send(&a, get(&two, en)).await.body;
    assert!(p.contains("has 3 + 1 tracks on Discogs, but 2 tracks of this CD are chosen") && p.contains("the track titles were not"), "{p}");
    assert!(!p.contains("Ouvertüre") && value_of(&p, "title") == "Die Zauberflöte (Auszüge)", "{p}");
    let p = send(&a, get(&two, de)).await.body;
    assert!(p.contains("hat bei Discogs 3 + 1 Titel, auf dieser CD sind aber 2 Titel gewählt") && p.contains("die Titelnamen nicht"), "{p}");

    // The token is on no page.
    for uri in ["/admin/cd", "/admin/rpc/cd.drive", "/admin/settings?tab=cdimport", "/admin/settings?tab=values"] {
        let page = send(&a, get(uri, en)).await.body;
        assert!(!page.contains(TOKEN), "{uri}");
    }
    let p = send(&a, get(&all, en)).await.body;
    assert!(!p.contains(TOKEN));
}

#[tokio::test]
async fn the_cd_page_falls_back_to_discogs_by_the_barcode_of_the_case() {
    let a = app().await;
    let (cookie, _) = sign_in(&a).await;
    let en = Opts { cookie: Some(&cookie), ..Default::default() };
    let disc_id = put_in(&a).await;
    a.store.save_settings(&[("musicbrainz_contact".to_owned(), "test@example.org".to_owned())]).await.unwrap();
    let typed = format!("/admin/rpc/cd.drive?sel=1&disc_id={disc_id}&barcode=4+010276+005247&only=1&only=2&only=3");

    // Without a token the barcode leads nowhere.
    let p = send(&a, get(&typed, en)).await.body;
    assert!(!p.contains("Discogs, by the barcode") && a.fake.discogs_asked().is_empty(), "{p}");
    with_token(&a.store).await;
    // MusicBrainz does not know the disc; the barcode typed into the form finds the release whose disc fits, offered, not taken over.
    let p = send(&a, get(&typed, en)).await.body;
    assert!(p.contains("Wiener Philharmoniker &amp; Herbert von Karajan: Die Zauberflöte (Auszüge)") && p.contains("Discogs, by the barcode; its tracks fit this CD"), "{p}");
    assert_eq!(value_of(&p, "discogs_release"), "", "nothing is filled unasked");
    let pick = p.split("hx-get=\"/admin/rpc/cd.drive?pick=0").nth(1).and_then(|r| r.split('"').next()).expect("a link to choose it").replace("&amp;", "&");
    assert!(pick.contains("barcode=4010276005247"), "{pick}");
    let p = send(&a, get(&format!("/admin/rpc/cd.drive?pick=0{pick}"), en)).await.body;
    assert_eq!((value_of(&p, "discogs_release").as_str(), value_of(&p, "year").as_str()), ("1234567", "1991"), "{p}");
    assert!(p.contains("Ouvertüre"), "{p}");
    // The panel that polls changes when the barcode finds something, so the release appears while the person types.
    let sig = |body: &str| body.split("sig=").nth(1).unwrap().split(['"', '&']).next().unwrap().to_owned();
    let plain = send(&a, get(&format!("/admin/rpc/cd.drive?sel=1&disc_id={disc_id}"), en)).await.body;
    assert_ne!(sig(&plain), sig(&send(&a, get(&typed, en)).await.body));
    // Another barcode that Discogs knows but whose release does not fit: nothing.
    a.store.save_settings(&[("discogs_token".to_owned(), TOKEN.to_owned())]).await.unwrap();
    a.drive.edit("/dev/fake0", |u| {
        u.disc = Some(disc(4));
        u.changed = true;
    });
    a.cd.refresh_drives("", true).await;
    let id4 = a.cd.drives.snapshot().0[0].disc_id.clone().unwrap();
    let p = send(&a, get(&format!("/admin/rpc/cd.drive?sel=1&disc_id={id4}&barcode={BARCODE}"), en)).await.body;
    assert!(!p.contains("Discogs, by the barcode") && p.contains("MusicBrainz does not know this disc"), "{p}");
}

#[tokio::test]
async fn the_token_is_saved_kept_and_cleared_but_never_shown() {
    let a = app().await;
    let (cookie, csrf) = sign_in(&a).await;
    let o = Opts { cookie: Some(&cookie), csrf: Some(&csrf), ..Default::default() };
    let o_de = Opts { lang: Some("de"), ..o };
    let page = send(&a, get("/admin/settings?tab=cdimport", o)).await.body;
    assert!(page.contains("name=\"discogs_token\" value=\"\"") && page.contains("No token is set.") && !page.contains("discogs_token_clear"), "{page}");

    let r = send(&a, post("/admin/rpc/settings.cd", &form(&[("discogs_token", TOKEN)]), o)).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(!r.body.contains(TOKEN) && r.body.contains("A token is set (it is never shown).") && r.body.contains("discogs_token_clear"), "{}", r.body);
    let set = david_server::cd_settings::CdSettings::load(&a.store).await.unwrap();
    assert!(set.discogs_ready && set.discogs_token == TOKEN);
    // The settings the apps read do not carry it.
    assert!(!serde_json::to_string(&set).unwrap().contains(TOKEN));
    let de = send(&a, get("/admin/settings?tab=cdimport", o_de)).await.body;
    assert!(de.contains("Ein Schlüssel ist gesetzt") && de.contains("Discogs-Token") && !de.contains(TOKEN), "{de}");

    // An empty field keeps it (the page never fills it in); a wrong one is refused without being shown back.
    send(&a, post("/admin/rpc/settings.cd", &form(&[("discogs_token", ""), ("cd_cover_px", "600")]), o)).await;
    assert_eq!(david_server::cd_settings::CdSettings::load(&a.store).await.unwrap().discogs_token, TOKEN);
    let r = send(&a, post("/admin/rpc/settings.cd", &form(&[("discogs_token", "not a token!")]), o)).await;
    assert!(r.body.contains("letters and digits") && !r.body.contains("not a token!") && !r.body.contains(TOKEN), "{}", r.body);
    let r = send(&a, post("/admin/rpc/settings.cd", &form(&[("discogs_token", "not a token!")]), o_de)).await;
    assert!(r.body.contains("nur aus Buchstaben und Ziffern"), "{}", r.body);
    assert_eq!(david_server::cd_settings::CdSettings::load(&a.store).await.unwrap().discogs_token, TOKEN);

    // The box takes it away.
    send(&a, post("/admin/rpc/settings.cd", &form(&[("discogs_token", ""), ("discogs_token_clear", "1")]), o)).await;
    let set = david_server::cd_settings::CdSettings::load(&a.store).await.unwrap();
    assert!(!set.discogs_ready && set.discogs_token.is_empty());
}

#[tokio::test]
async fn a_cd_with_cd_text_gets_its_cover_from_the_one_discogs_release_of_its_barcode() {
    if !common::audio::ffmpeg_available() {
        return;
    }
    let m = mcp().await;
    with_token(&m.store).await;
    let mut d = disc(3);
    d.cd_text = Some(cdrip::cdtext::CdText {
        album_title: Some("Zauberflöte".into()),
        album_performer: Some("Karajan".into()),
        tracks: (1..=3).map(|n| cdrip::cdtext::CdTextTrack { number: n, title: Some(format!("Teil {n}")), performer: Some("Karajan".into()) }).collect(),
    });
    insert(&m, d).await;
    let args = |dry: bool| json!({ "author": "Karajan", "title": "Zauberflöte", "tracks": ["Teil 1", "Teil 2", "Teil 3"], "kind": "audiobook", "barcode": BARCODE, "dry_run": dry });
    let (err, plan) = tool(&m, &m.token, "cd_rip", args(true)).await;
    assert!(!err, "{plan}");
    assert!(plan["cover"].as_str().unwrap().starts_with("Discogs"), "{plan}");

    let work = tempfile::TempDir::new().unwrap();
    let path = work.path().join("t.mp3");
    common::audio::make(&path, &["-c:a", "libmp3lame", "-b:a", "64k", "-ar", "24000", "-ac", "2"], &[("title", "Teil")]);
    *m.drive.mp3.lock().unwrap() = std::fs::read(path).unwrap();
    let root = m.library.path().canonicalize().unwrap().to_string_lossy().into_owned();
    m.store.save_import_criteria(&[root], david_server::RatingRule::Manual).await.unwrap();
    m.store.unlock_import("test").await.unwrap();
    let (err, started) = tool(&m, &m.token, "cd_rip", args(false)).await;
    assert!(!err, "{started}");
    let id = started["job_id"].as_i64().unwrap();
    let mut done = Value::Null;
    for _ in 0..300 {
        done = tool(&m, &m.token, "cd_progress", json!({ "job": id })).await.1;
        if done["state"] != "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(done["state"], "done", "{done}");
    let file = walk(m.library.path()).into_iter().find(|p| p.extension().is_some_and(|e| e == "mp3")).expect("a ripped file");
    assert_eq!(tags::embedded_cover(&file).map(|(_, b)| b), Some(JPEG.to_vec()), "the picture of the one release with the barcode is the cover");
    // MusicBrainz was not asked: the CD-Text stands.
    assert!(m.fake.asked().iter().all(|a| a.service != Service::MusicBrainz), "{:?}", m.fake.asked());
}
