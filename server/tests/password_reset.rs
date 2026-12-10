// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! A forgotten password, reset through a link sent by mail (project owner, 2026-12-08): the mail settings, the e-mail
//! address of a person, the request (always the same answer), the link (once, 30 minutes, the newest only), the limits.
//! The mail goes to a small fake SMTP server on 127.0.0.1 that records what it is given.

mod common;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode, header};
use david_server::admin::pages::AdminUi;
use david_server::auth::{Login, csrf_token};
use david_server::web::{AppState, router};
use david_server::{NewProfile, Role, Schedule, Store};
use sea_orm::{ConnectionTrait, Database};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;

const PIN: &str = "483920";

struct App {
    router: Router,
    store: Store,
    dir: tempfile::TempDir,
}

async fn app() -> App {
    let (dir, store) = common::open().await;
    let boss = store.create_profile("Boss", true).await.unwrap();
    store.set_pin(boss, PIN).await.unwrap();
    let drive = david_server::cdrive::fake::FakeDrives::with_drive("/dev/fake0");
    let cd = david_server::cdimport::CdService::with_backend(dir.path(), Arc::new(david_server::musicbrainz::HttpLookup::new()), drive);
    let state = AppState { store: store.clone(), mcp: false, listen: "127.0.0.1:8484".parse().unwrap(), fingerprint: None, ca_host: None, ui: Arc::new(AdminUi::new().unwrap()), secure_cookie: false, library: None, uploads: david_server::upload::Uploads::start(store.clone(), dir.path()), cd, features: Default::default() };
    App { router: router(state), store, dir }
}

struct Reply {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

async fn send(app: &App, req: Request<Body>) -> Reply {
    let res = app.router.clone().oneshot(req).await.unwrap();
    let (parts, body) = res.into_parts();
    let bytes = to_bytes(body, 4 * 1024 * 1024).await.unwrap();
    Reply { status: parts.status, headers: parts.headers, body: String::from_utf8_lossy(&bytes).into_owned() }
}

/// A request with optional cookie, CSRF header, `Host` and browser address.
#[derive(Default, Clone)]
struct Opts<'a> {
    cookie: Option<&'a str>,
    csrf: Option<&'a str>,
    host: Option<&'a str>,
    ip: Option<&'a str>,
}

fn request(method: &str, uri: &str, body: &str, o: &Opts) -> Request<Body> {
    let mut b = Request::builder().method(method).uri(uri);
    if method == "POST" {
        b = b.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    }
    if let Some(c) = o.cookie {
        b = b.header(header::COOKIE, c);
    }
    if let Some(t) = o.csrf {
        b = b.header("x-csrf-token", t).header("hx-request", "true");
    }
    if let Some(h) = o.host {
        b = b.header(header::HOST, h);
    }
    let mut req = b.body(Body::from(body.to_owned())).unwrap();
    if let Some(ip) = o.ip {
        req.extensions_mut().insert(ConnectInfo(SocketAddr::new(ip.parse().unwrap(), 50_000)));
    }
    req
}

/// The value of the hidden field `csrf` of a page and the cookie it sets (if any).
fn form_token(r: &Reply) -> (Option<String>, String) {
    let cookie = r.headers.get("set-cookie").and_then(|v| v.to_str().ok()).map(|c| c.split(';').next().unwrap().to_owned());
    let marker = "name=\"csrf\" value=\"";
    let start = r.body.find(marker).expect("the form carries a token") + marker.len();
    (cookie, r.body[start..].split('"').next().unwrap().to_owned())
}

/// Opens the page of a forgotten password like a browser and asks for a link for `name`.
async fn ask(a: &App, name: &str, o: &Opts<'_>) -> Reply {
    let page = send(a, request("GET", "/admin/forgot", "", o)).await;
    assert_eq!(page.status, StatusCode::OK);
    let (cookie, token) = form_token(&page);
    let cookie = cookie.expect("the page sets the sign-in cookie");
    let o = Opts { cookie: Some(&cookie), ..o.clone() };
    send(a, request("POST", "/admin/forgot", &format!("name={}&csrf={token}", urlencode(name)), &o)).await
}

fn urlencode(s: &str) -> String {
    serde_urlencoded::to_string([("v", s)]).unwrap().trim_start_matches("v=").to_owned()
}

/// Signs in as Boss: the cookie and the CSRF token of the session.
async fn sign_in(a: &App, name: &str, pin: &str) -> (String, String) {
    let page = send(a, request("GET", "/admin/login", "", &Opts::default())).await;
    let (cookie, token) = form_token(&page);
    let cookie = cookie.unwrap();
    let r = send(a, request("POST", "/admin/login", &format!("name={name}&pin={pin}&csrf={token}"), &Opts { cookie: Some(&cookie), ..Default::default() })).await;
    assert_eq!(r.status, StatusCode::SEE_OTHER, "sign-in failed: {}", r.body);
    let pair = r.headers.get("set-cookie").unwrap().to_str().unwrap().split(';').next().unwrap().to_owned();
    let session = pair.strip_prefix("david_session=").unwrap().to_owned();
    (pair, csrf_token(&session))
}

/// A fake mail server: answers the SMTP conversation and keeps the text of every mail.
async fn fake_smtp() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mails = Arc::new(Mutex::new(Vec::new()));
    let kept = mails.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let kept = kept.clone();
            tokio::spawn(async move {
                let (read, mut write) = stream.into_split();
                let mut lines = BufReader::new(read).lines();
                write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
                while let Ok(Some(line)) = lines.next_line().await {
                    let verb = line.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
                    let answer: &[u8] = match verb.as_str() {
                        "EHLO" | "HELO" => b"250 fake\r\n",
                        "MAIL" | "RCPT" | "RSET" | "NOOP" => b"250 OK\r\n",
                        "DATA" => {
                            write.write_all(b"354 go on\r\n").await.unwrap();
                            let mut text = String::new();
                            while let Ok(Some(l)) = lines.next_line().await {
                                if l == "." {
                                    break;
                                }
                                text.push_str(&l);
                                text.push('\n');
                            }
                            kept.lock().unwrap().push(text);
                            b"250 2.0.0 Ok: queued as FAKE1\r\n"
                        }
                        "QUIT" => {
                            let _ = write.write_all(b"221 bye\r\n").await;
                            break;
                        }
                        _ => b"500 what?\r\n",
                    };
                    write.write_all(answer).await.unwrap();
                }
            });
        }
    });
    (port, mails)
}

/// Points the mail settings at the fake server.
async fn mail_to_fake(store: &Store, port: u16) {
    store.save_settings(&[("mail_port".into(), port.to_string()), ("mail_sender".into(), "david@bernau.family".into())]).await.unwrap();
}

/// Waits until the fake server holds `n` mails (the mail is sent after the answer).
async fn mails_after(mails: &Arc<Mutex<Vec<String>>>, n: usize) -> Vec<String> {
    for _ in 0..200 {
        if mails.lock().unwrap().len() >= n {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    mails.lock().unwrap().clone()
}

/// The link in a mail, with the quoted-printable soft breaks taken out.
fn link_in(mail: &str) -> String {
    let flat = mail.replace("=\n", "").replace("=3D", "=");
    let start = flat.find("http").expect("the mail has a link");
    flat[start..].split(|c: char| c.is_whitespace() || c == '"' || c == '<').next().unwrap().to_owned()
}

async fn member_with_mail(store: &Store, name: &str, email: &str) -> i64 {
    let id = store.create_user(NewProfile::new(name, Role::Member)).await.unwrap();
    store.set_pin(id, "111111").await.unwrap();
    store.set_email(id, Some(email)).await.unwrap();
    id
}

/// Runs SQL on the database of the app (to let a link grow old).
async fn sql(a: &App, statement: &str) {
    let url = format!("sqlite://{}?mode=rw", a.dir.path().join("david.db").display());
    let db = Database::connect(url).await.unwrap();
    db.execute_unprepared(statement).await.unwrap();
}

#[tokio::test]
async fn without_encryption_only_a_local_mail_server_is_accepted() {
    let a = app().await;
    let (cookie, csrf) = sign_in(&a, "Boss", PIN).await;
    let o = Opts { cookie: Some(&cookie), csrf: Some(&csrf), ..Default::default() };
    let save = |host: &str, security: &str| format!("mail_host={}&mail_port=25&mail_security={security}&mail_user=&mail_password=&mail_sender=david%40bernau.family", urlencode(host));

    let r = send(&a, request("POST", "/admin/rpc/settings.mail", &save("8.8.8.8", "none"), &o)).await;
    assert!(r.body.contains("neither on this machine nor in the local network"), "{}", r.body);
    assert_eq!(a.store.setting("mail_host").await.unwrap().as_deref(), Some("localhost"), "nothing is saved");

    for host in ["localhost", "127.0.0.1", "192.168.24.5", "10.0.0.2", "fd00::25"] {
        let r = send(&a, request("POST", "/admin/rpc/settings.mail", &save(host, "none"), &o)).await;
        assert_eq!(r.status, StatusCode::OK);
        assert!(!r.body.contains("form-error\" role=\"alert\"><p>"), "{host}: {}", r.body);
        assert_eq!(a.store.setting("mail_host").await.unwrap().as_deref(), Some(host));
    }
    let r = send(&a, request("POST", "/admin/rpc/settings.mail", &save("8.8.8.8", "starttls"), &o)).await;
    assert!(r.body.contains("data-secret"), "{}", r.body);
    assert_eq!(a.store.setting("mail_security").await.unwrap().as_deref(), Some("starttls"));
    // A sender that is no address, a port out of range.
    let r = send(&a, request("POST", "/admin/rpc/settings.mail", "mail_host=localhost&mail_port=99999&mail_security=none&mail_sender=david", &o)).await;
    assert!(r.body.contains("not an e-mail address") && r.body.contains("1 to 65535"), "{}", r.body);
    assert_eq!(a.store.setting("mail_port").await.unwrap().as_deref(), Some("25"));
}

#[tokio::test]
async fn the_mail_password_never_reaches_a_page() {
    let a = app().await;
    let (cookie, csrf) = sign_in(&a, "Boss", PIN).await;
    let o = Opts { cookie: Some(&cookie), csrf: Some(&csrf), ..Default::default() };
    let secret = "Geheim-4711-xyz";
    let body = format!("mail_host=localhost&mail_port=25&mail_security=none&mail_user=david&mail_password={secret}&mail_sender=");
    let r = send(&a, request("POST", "/admin/rpc/settings.mail", &body, &o)).await;
    assert!(!r.body.contains(secret) && r.body.contains("data-secret=\"set\""), "{}", r.body);
    assert_eq!(a.store.setting("mail_password").await.unwrap().as_deref(), Some(secret));
    let page_o = Opts { cookie: Some(&cookie), ..Default::default() };
    for tab in ["mail", "values", "import", "cdimport", "roles", "photos", "llm"] {
        let page = send(&a, request("GET", &format!("/admin/settings?tab={tab}"), "", &page_o)).await;
        assert_eq!(page.status, StatusCode::OK, "{tab}");
        assert!(!page.body.contains(secret), "the tab {tab} shows the password");
    }
    // Empty keeps it, the box removes it.
    send(&a, request("POST", "/admin/rpc/settings.mail", "mail_host=localhost&mail_port=25&mail_security=none&mail_user=david&mail_password=&mail_sender=", &o)).await;
    assert_eq!(a.store.setting("mail_password").await.unwrap().as_deref(), Some(secret));
    let r = send(&a, request("POST", "/admin/rpc/settings.mail", "mail_host=localhost&mail_port=25&mail_security=none&mail_user=&mail_password=&mail_password_clear=1&mail_sender=", &o)).await;
    assert!(r.body.contains("data-secret=\"unset\""), "{}", r.body);
    assert_eq!(a.store.setting("mail_password").await.unwrap().as_deref(), Some(""));
}

#[tokio::test]
async fn a_test_mail_shows_the_answer_of_the_mail_server_or_why_not() {
    let a = app().await;
    let (cookie, csrf) = sign_in(&a, "Boss", PIN).await;
    let o = Opts { cookie: Some(&cookie), csrf: Some(&csrf), ..Default::default() };
    // No sender yet.
    let r = send(&a, request("POST", "/admin/rpc/mail.test", "to=papa%40bernau.family", &o)).await;
    assert!(r.body.contains("no sender address"), "{}", r.body);
    let (port, mails) = fake_smtp().await;
    mail_to_fake(&a.store, port).await;
    let r = send(&a, request("POST", "/admin/rpc/mail.test", "to=papa%40bernau.family", &o)).await;
    assert!(r.body.contains("data-test-result=\"ok\"") && r.body.contains("250") && r.body.contains("queued as FAKE1"), "{}", r.body);
    let got = mails_after(&mails, 1).await;
    assert!(got[0].contains("To: papa@bernau.family") && got[0].contains("From: David <david@bernau.family>"), "{}", got[0]);
    // Nobody listens on this port.
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    a.store.save_settings(&[("mail_port".into(), closed.to_string())]).await.unwrap();
    let r = send(&a, request("POST", "/admin/rpc/mail.test", "to=papa%40bernau.family", &o)).await;
    assert!(r.body.contains("data-test-result=\"error\"") && r.body.contains("cannot be reached"), "{}", r.body);
}

#[tokio::test]
async fn the_answer_is_the_same_for_every_name() {
    let a = app().await;
    let (port, mails) = fake_smtp().await;
    mail_to_fake(&a.store, port).await;
    member_with_mail(&a.store, "Anna", "anna@bernau.family").await;
    a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();

    let page = send(&a, request("GET", "/admin/forgot", "", &Opts::default())).await;
    let (cookie, token) = form_token(&page);
    let cookie = cookie.unwrap();
    let o = Opts { cookie: Some(&cookie), ..Default::default() };
    let mut answers = Vec::new();
    for name in ["Anna", "Nobody", "Ben", "anna@bernau.family", "nobody@bernau.family"] {
        let r = send(&a, request("POST", "/admin/forgot", &format!("name={}&csrf={token}", urlencode(name)), &o)).await;
        assert_eq!(r.status, StatusCode::OK, "{name}");
        answers.push(r.body);
    }
    assert!(answers[0].contains("If there is such an account with an e-mail address, a mail is on its way."));
    assert!(answers.iter().all(|b| *b == answers[0]), "the same page for every name");
    // Anna (by name and by address) got mails, nobody else.
    let got = mails_after(&mails, 2).await;
    assert_eq!(got.len(), 2);
    assert!(got.iter().all(|m| m.contains("To: anna@bernau.family")));
    // Without the token of the page nothing happens.
    let r = send(&a, request("POST", "/admin/forgot", "name=Anna&csrf=wrong", &o)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    // The sign-in page offers the link only when mail can be sent.
    let login = send(&a, request("GET", "/admin/login", "", &Opts::default())).await;
    assert!(login.body.contains("href=\"/admin/forgot\""));
    a.store.save_settings(&[("mail_sender".into(), String::new())]).await.unwrap();
    let login = send(&a, request("GET", "/admin/login", "", &Opts::default())).await;
    assert!(!login.body.contains("href=\"/admin/forgot\""));
}

#[tokio::test]
async fn the_link_sets_a_new_password_once_ends_the_browser_sessions_keeps_the_devices_and_lifts_a_lock() {
    let a = app().await;
    let (port, mails) = fake_smtp().await;
    mail_to_fake(&a.store, port).await;
    // A child may do it too: it is their own account.
    let mut hours = Schedule::none();
    hours.allow_every_day(0, 24 * 60);
    let kid = a.store.create_user(NewProfile::child("Kid", 8, hours)).await.unwrap();
    a.store.set_pin(kid, "111111").await.unwrap();
    a.store.set_email(kid, Some("kid@bernau.family")).await.unwrap();
    let session = a.store.create_session(kid, Role::Child, None).await.unwrap();
    // A paired device of the child: it was added with a pairing code, not with the PIN, so it stays connected.
    let admin = a.store.list_profiles().await.unwrap().into_iter().find(|p| p.role == "admin").unwrap().id;
    let code = a.store.create_enrollment(kid, false, admin).await.unwrap().code;
    let paired = a.store.redeem_enrollment(&code, "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=", "Kids tablet").await.unwrap();
    let device_session = a.store.create_session(kid, Role::Child, Some(paired.device_id)).await.unwrap();
    // Locked by a wrong PIN.
    assert_eq!(a.store.verify_login("Kid", "999999").await.unwrap(), Login::WrongCredentials);
    assert!(matches!(a.store.verify_login("Kid", "111111").await.unwrap(), Login::Locked { .. }));

    let r = ask(&a, "Kid", &Opts::default()).await;
    assert_eq!(r.status, StatusCode::OK);
    let got = mails_after(&mails, 1).await;
    let link = link_in(&got[0]);
    assert!(got[0].contains("Subject: David: a new PIN or password for Kid"), "{}", got[0]);
    assert!(link.starts_with("http://127.0.0.1:8484/admin/reset?token="), "{link}");
    let path = link.trim_start_matches("http://127.0.0.1:8484");

    let form = send(&a, request("GET", path, "", &Opts::default())).await;
    assert_eq!(form.status, StatusCode::OK);
    assert!(form.body.contains("name=\"new\"") && form.body.contains("8 to 64 characters with letters and digits"), "{}", form.body);
    let (cookie, csrf) = form_token(&form);
    let cookie = cookie.unwrap();
    let token = path.split("token=").nth(1).unwrap();
    let o = Opts { cookie: Some(&cookie), ..Default::default() };

    // Two different entries, and one that breaks the rules: the form again, the link stays good.
    let r = send(&a, request("POST", "/admin/reset", &format!("token={token}&new=2468&repeat=1357&csrf={csrf}"), &o)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = send(&a, request("POST", "/admin/reset", &format!("token={token}&new=12&repeat=12&csrf={csrf}"), &o)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body.contains("name=\"new\""));
    // Without the token of the page: refused.
    let r = send(&a, request("POST", "/admin/reset", &format!("token={token}&new=Neu2026pw&repeat=Neu2026pw&csrf=bad"), &o)).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let r = send(&a, request("POST", "/admin/reset", &format!("token={token}&new=Neu2026pw&repeat=Neu2026pw&csrf={csrf}"), &o)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("Your new password is set. Sign in again in your browsers; the app on your paired devices stays connected.") && r.body.contains("href=\"/admin/login\""));
    assert!(a.store.session_for_token(&session).await.unwrap().is_none(), "the browser session ended");
    assert!(a.store.session_for_token(&device_session).await.unwrap().is_some(), "the paired device stays connected");
    let who = a.store.audit_of("profile", kid).await.unwrap().unwrap();
    assert_eq!(who.updated_by.as_deref(), Some(format!("profile:{kid}").as_str()), "the change is the person's own");
    assert!(matches!(a.store.verify_login("Kid", "Neu2026pw").await.unwrap(), Login::Ok { .. }), "the new password works at once: the lock is lifted");

    // Once only.
    let r = send(&a, request("POST", "/admin/reset", &format!("token={token}&new=Anders2026&repeat=Anders2026&csrf={csrf}"), &o)).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(r.body.contains("href=\"/admin/forgot\""));
    let r = send(&a, request("GET", path, "", &Opts::default())).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert!(matches!(a.store.verify_login("Kid", "Neu2026pw").await.unwrap(), Login::Ok { .. }));
}

#[tokio::test]
async fn an_old_or_replaced_link_is_refused() {
    let a = app().await;
    let anna = member_with_mail(&a.store, "Anna", "anna@bernau.family").await;
    let first = a.store.create_reset(anna, None).await.unwrap();
    assert_eq!(a.store.reset_owner(&first).await.unwrap(), Some(anna));
    let second = a.store.create_reset(anna, None).await.unwrap();
    assert_eq!(a.store.reset_owner(&first).await.unwrap(), None, "a newer link ends the older");
    assert_eq!(a.store.use_reset(&first, "Neu2026pw").await.unwrap(), None);
    assert_eq!(a.store.reset_owner(&second).await.unwrap(), Some(anna));
    // 31 minutes old.
    sql(&a, &format!("UPDATE password_reset SET created_at = created_at - {} WHERE replaced_at IS NULL", 31 * 60 * 1000)).await;
    assert_eq!(a.store.reset_owner(&second).await.unwrap(), None, "older than 30 minutes");
    let page = send(&a, request("GET", &format!("/admin/reset?token={second}"), "", &Opts::default())).await;
    assert_eq!(page.status, StatusCode::NOT_FOUND);
    assert!(page.body.contains("not good (any more)"));
    assert_eq!(a.store.use_reset(&second, "Neu2026pw").await.unwrap(), None);
    assert!(matches!(a.store.verify_login("Anna", "111111").await.unwrap(), Login::Ok { .. }), "the PIN is unchanged");
    // Something that is no token at all.
    let page = send(&a, request("GET", "/admin/reset?token=%3Cscript%3E", "", &Opts::default())).await;
    assert_eq!(page.status, StatusCode::NOT_FOUND);
    assert!(!page.body.contains("<script>"));
}

#[tokio::test]
async fn three_mails_an_hour_per_person_and_a_few_requests_per_address() {
    let a = app().await;
    let (port, mails) = fake_smtp().await;
    mail_to_fake(&a.store, port).await;
    let anna = member_with_mail(&a.store, "Anna", "anna@bernau.family").await;
    for _ in 0..4 {
        let r = ask(&a, "Anna", &Opts { ip: Some("192.168.1.20"), ..Default::default() }).await;
        assert!(r.body.contains("a mail is on its way"));
    }
    assert_eq!(a.store.resets_last_hour(anna).await.unwrap(), 3, "the fourth is dropped");
    assert_eq!(mails_after(&mails, 3).await.len(), 3);

    let ben = member_with_mail(&a.store, "Ben", "ben@bernau.family").await;
    // An address that asked ten times (here for names that are nobody) is not heard for an hour.
    for i in 0..6 {
        ask(&a, &format!("nobody{i}"), &Opts { ip: Some("192.168.1.20"), ..Default::default() }).await;
    }
    let r = ask(&a, "Ben", &Opts { ip: Some("192.168.1.20"), ..Default::default() }).await;
    assert!(r.body.contains("a mail is on its way"), "the same answer");
    assert_eq!(a.store.resets_last_hour(ben).await.unwrap(), 0);
    ask(&a, "Ben", &Opts { ip: Some("192.168.1.21"), ..Default::default() }).await;
    assert_eq!(a.store.resets_last_hour(ben).await.unwrap(), 1, "another address is heard");
    let rows: Vec<String> = mails_after(&mails, 4).await;
    assert_eq!(rows.len(), 4);
}

#[tokio::test]
async fn the_link_points_only_to_a_name_of_this_server() {
    let a = app().await;
    let (port, mails) = fake_smtp().await;
    mail_to_fake(&a.store, port).await;
    member_with_mail(&a.store, "Anna", "anna@bernau.family").await;
    ask(&a, "Anna", &Opts { host: Some("localhost:8484"), ..Default::default() }).await;
    let got = mails_after(&mails, 1).await;
    assert!(link_in(&got[0]).starts_with("http://localhost:8484/admin/reset?token="), "{}", link_in(&got[0]));
    ask(&a, "Anna", &Opts { host: Some("evil.example.org"), ..Default::default() }).await;
    let got = mails_after(&mails, 2).await;
    assert!(link_in(&got[1]).starts_with("http://127.0.0.1:8484/admin/reset?token="), "a forged Host is not taken: {}", link_in(&got[1]));
}

#[tokio::test]
async fn the_user_and_the_administrator_set_the_address_and_it_is_unique() {
    let a = app().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    a.store.set_pin(anna, "111111").await.unwrap();
    let ben = member_with_mail(&a.store, "Ben", "Ben@Bernau.family").await;
    let (cookie, csrf) = sign_in(&a, "Boss", PIN).await;
    let o = Opts { cookie: Some(&cookie), csrf: Some(&csrf), ..Default::default() };
    let update = |email: &str| format!("id={anna}&name=Anna&role=member&max_devices=&email={}", urlencode(email));

    let r = send(&a, request("POST", "/admin/rpc/user.update", &update("anna@bernau.family"), &o)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body.contains("value=\"anna@bernau.family\""));
    assert_eq!(a.store.profile_by_id(anna).await.unwrap().unwrap().email.as_deref(), Some("anna@bernau.family"));
    let r = send(&a, request("POST", "/admin/rpc/user.update", &update("ben@bernau.family"), &o)).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "the same address in another case: {}", r.body);
    let r = send(&a, request("POST", "/admin/rpc/user.update", &update("no address"), &o)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(matches!(a.store.set_email(anna, Some("BEN@bernau.family")).await, Err(david_server::Error::EmailTaken)));
    assert!(matches!(a.store.set_email(ben, Some("ben@bernau.family")).await, Ok(())), "the own address in another case is fine");

    // The person on their own page.
    let (cookie, _) = sign_in(&a, "Anna", "111111").await;
    let page = send(&a, request("GET", "/profile", "", &Opts { cookie: Some(&cookie), ..Default::default() })).await;
    assert!(page.body.contains("name=\"email\"") && page.body.contains("value=\"anna@bernau.family\""), "{}", page.body);
    let session = cookie.strip_prefix("david_session=").unwrap();
    let boundary = "XyZ";
    let part = |name: &str, value: &str| format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
    let save = |email: &str| format!("{}{}{}--{boundary}--\r\n", part("nickname", "Anna"), part("language", ""), part("email", email));
    let post = |body: String| {
        Request::builder()
            .method("POST")
            .uri(format!("/profile?csrf={}", csrf_token(session)))
            .header(header::CONTENT_TYPE, format!("multipart/form-data; boundary={boundary}"))
            .header(header::COOKIE, &cookie)
            .body(Body::from(body))
            .unwrap()
    };
    let r = send(&a, post(save("anna.neu@bernau.family"))).await;
    assert_eq!(r.headers.get("location").unwrap(), "/profile?msg=ok.profile_saved");
    assert_eq!(a.store.profile_by_id(anna).await.unwrap().unwrap().email.as_deref(), Some("anna.neu@bernau.family"));
    let r = send(&a, post(save("ben@bernau.family"))).await;
    assert_eq!(r.headers.get("location").unwrap(), "/profile?msg=err.email_taken");
    let r = send(&a, post(save("anna"))).await;
    assert_eq!(r.headers.get("location").unwrap(), "/profile?msg=err.invalid_email");
    let r = send(&a, post(save(""))).await;
    assert_eq!(r.headers.get("location").unwrap(), "/profile?msg=ok.profile_saved");
    assert_eq!(a.store.profile_by_id(anna).await.unwrap().unwrap().email, None, "empty removes it");
}

#[tokio::test]
async fn users_list_shows_the_address() {
    let a = app().await;
    member_with_mail(&a.store, "Anna", "anna@bernau.family").await;
    let users = david_server::app::list_users(a.dir.path()).await.unwrap();
    let anna = users.iter().find(|(u, _)| u.name == "Anna").unwrap();
    assert_eq!(anna.0.email.as_deref(), Some("anna@bernau.family"));
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_david")).args(["users", "list", "--data-dir"]).arg(a.dir.path()).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(text.lines().next().unwrap().contains("E-MAIL"), "{text}");
    assert!(text.lines().any(|l| l.starts_with("Anna") && l.contains("anna@bernau.family")), "{text}");
    assert!(text.lines().any(|l| l.starts_with("Boss") && l.contains(" - ")), "{text}");
}
