// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Sleep phases of the apps (`docs/spec-sleep-and-alarm.md`, schema 0072/0073, `src/api_alarms.rs`): start, end, the open phase
//! per profile and book, ownership, the offline `at`, and the rule that listening during a phase is not counted as heard
//! (`track_play`, checked through `PUT /api/v1/progress`).

mod common;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use common::{book, open};
use david_server::api::{ApiState, router};
use david_server::{NewProfile, Role, Store, now_ms};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde_json::{Value, json};
use tower::ServiceExt;

/// Length of every synthetic track (`common::book`).
const TRACK_MS: i64 = 240_000;

fn key(n: u8) -> String {
    let letters = b"AEIMQUYcgkosw048";
    format!("{}{}=", "B".repeat(42), letters[n as usize % letters.len()] as char)
}

struct Api {
    router: Router,
    store: Store,
    admin: i64,
    dir: tempfile::TempDir,
}

struct Reply {
    status: StatusCode,
    #[allow(dead_code)]
    headers: HeaderMap,
    json: Value,
}

async fn api() -> Api {
    let (dir, store) = open().await;
    let admin = store.create_profile("Boss", true).await.unwrap();
    let state = ApiState { store: store.clone(), library: None, cd: david_server::cdimport::CdService::new(dir.path()), features: Default::default() };
    Api { router: router(state), store, admin, dir }
}

async fn call(a: &Api, method: &str, uri: &str, token: &str, body: Option<Value>) -> Reply {
    let b = Request::builder().method(method).uri(uri).header(header::AUTHORIZATION, format!("Bearer {token}"));
    let req = match body {
        Some(v) => b.header(header::CONTENT_TYPE, "application/json").body(Body::from(v.to_string())).unwrap(),
        None => b.body(Body::empty()).unwrap(),
    };
    let (parts, body) = a.router.clone().oneshot(req).await.unwrap().into_parts();
    let bytes = to_bytes(body, 8 * 1024 * 1024).await.unwrap();
    Reply { status: parts.status, headers: parts.headers, json: serde_json::from_slice(&bytes).unwrap_or(Value::Null) }
}

/// Pairs a device of `user` and returns (session token, device id).
async fn pair(a: &Api, user: i64, n: u8) -> (String, i64) {
    let e = a.store.create_enrollment(user, false, a.admin).await.unwrap();
    let body = json!({ "code": e.code, "device_name": "Handy", "public_key": key(n) });
    let req = Request::builder().method("POST").uri("/api/v1/pair").header(header::CONTENT_TYPE, "application/json").body(Body::from(body.to_string())).unwrap();
    let res = a.router.clone().oneshot(req).await.unwrap();
    let bytes = to_bytes(res.into_body(), 1024 * 1024).await.unwrap();
    let v: Value = serde_json::from_slice(&bytes).unwrap();
    (v["token"].as_str().unwrap().to_owned(), v["device_id"].as_i64().unwrap())
}

async fn raw(a: &Api) -> DatabaseConnection {
    Database::connect(format!("sqlite://{}?mode=rw", a.dir.path().join("david.db").display())).await.unwrap()
}

async fn count(a: &Api, sql: &str) -> i64 {
    raw(a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql.to_owned())).await.unwrap().unwrap().try_get_by_index(0).unwrap()
}

/// Imports a released audiobook with `per_disc` tracks. Returns (book id, track ids in album order).
async fn add_book(a: &Api, title: &str, per_disc: &[usize]) -> (i64, Vec<i64>) {
    let b = book("Ken Follett", title, per_disc);
    let folder = b.folder.clone();
    a.store.import_books(vec![b]).await.unwrap();
    let id = a.store.find_book(&folder).await.unwrap().unwrap().id;
    a.store.release_book(id, 0).await.unwrap();
    let tracks = a.store.tracks_of(id).await.unwrap().iter().map(|t| t.id).collect();
    (id, tracks)
}

fn start_body(device: i64, book: i64, track: i64, at: i64) -> Value {
    json!({ "device_id": device, "book_id": book, "track_id": track, "position_ms": 0, "at": at })
}

fn end_body(track: i64, position_ms: i64, end_at: i64, reason: &str) -> Value {
    json!({ "end_track_id": track, "end_position_ms": position_ms, "end_at": end_at, "end_reason": reason })
}

/// A position report of the session. `at` is when it was heard (Unix ms).
async fn report(a: &Api, token: &str, book: i64, track: i64, position_ms: i64, finished: bool, at: i64) -> StatusCode {
    let body = json!({ "item_id": book, "part_id": track, "position_ms": position_ms, "finished": finished, "at": at });
    call(a, "PUT", "/api/v1/progress", token, Some(body)).await.status
}

async fn plays_of(a: &Api, profile: i64, book: i64, track: i64) -> i64 {
    a.store.part_plays(profile, book).await.unwrap().get(&track).map_or(0, |t| t.plays)
}

/// The instant `minutes` before now, so that every report is in the past.
fn ago(minutes: i64) -> i64 {
    now_ms() - minutes * 60_000
}

// ---- the phase itself ----

#[tokio::test]
async fn a_phase_starts_and_ends_once() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;
    let at = ago(60);

    let started = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], at))).await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.json);
    let id = started.json["id"].as_i64().unwrap();
    assert_eq!(started.json["start_at"], at);
    assert_eq!(started.json["start_track_id"], tracks[0]);
    assert_eq!(started.json["device_id"], device);
    assert!(started.json["end_at"].is_null(), "an open phase has no end");

    let ended = call(&a, "PUT", &format!("/api/v1/sleep-phases/{id}"), &token, Some(end_body(tracks[1], 5_000, at + 300_000, "user"))).await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.json);
    assert_eq!(ended.json["end_track_id"], tracks[1]);
    assert_eq!(ended.json["end_position_ms"], 5_000);
    assert_eq!(ended.json["end_at"], at + 300_000);
    assert_eq!(ended.json["end_reason"], "user");

    let again = call(&a, "PUT", &format!("/api/v1/sleep-phases/{id}"), &token, Some(end_body(tracks[1], 6_000, at + 400_000, "alarm"))).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json["error"], "already_ended");
    assert_eq!(count(&a, &format!("SELECT end_position_ms FROM sleep_phase WHERE id = {id}")).await, 5_000, "the first end stays");
}

#[tokio::test]
async fn a_cancelled_phase_ends_once_and_a_track_heard_in_it_is_not_counted() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[1]).await;
    let track = tracks[0];
    let base = ago(60);

    let started = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, track, base))).await;
    assert_eq!(started.status, StatusCode::CREATED, "{}", started.json);
    let phase = started.json["id"].as_i64().unwrap();

    // Heard to the end inside the open phase: not a play, and it stays that way when the phase is cancelled.
    assert_eq!(report(&a, &token, book_id, track, 0, false, base + 10_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, track, TRACK_MS, true, base + 20_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, track).await, 0);

    // Cancelling the phase closes it with the reason `cancel` (200, the phase is closed).
    let cancelled = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(track, TRACK_MS, base + 30_000, "cancel"))).await;
    assert_eq!(cancelled.status, StatusCode::OK, "{}", cancelled.json);
    assert_eq!(cancelled.json["end_reason"], "cancel");
    assert_eq!(cancelled.json["end_at"], base + 30_000);
    assert_eq!(count(&a, &format!("SELECT count(*) FROM sleep_phase WHERE id = {phase} AND end_at IS NOT NULL")).await, 1);

    // A second end, of any reason, is 409 already_ended; the first end stays.
    let again = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(track, 0, base + 40_000, "user"))).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.json["error"], "already_ended");
    assert_eq!(count(&a, &format!("SELECT end_at FROM sleep_phase WHERE id = {phase}")).await, base + 30_000);

    // The track heard in the phase is not counted afterwards either: the cost of cancelling is accepted on purpose.
    assert_eq!(plays_of(&a, anna, book_id, track).await, 0);
}

#[tokio::test]
async fn a_second_start_while_a_phase_of_the_book_is_open_is_409() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;
    let (other_id, other_tracks) = add_book(&a, "Die Säulen der Erde", &[1]).await;

    assert_eq!(call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], ago(30)))).await.status, StatusCode::CREATED);
    let second = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[1], ago(20)))).await;
    assert_eq!(second.status, StatusCode::CONFLICT, "{}", second.json);
    assert_eq!(second.json["error"], "already_open");
    assert_eq!(count(&a, "SELECT count(*) FROM sleep_phase").await, 1);

    // Another book of the same profile may have its own open phase.
    let other = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, other_id, other_tracks[0], ago(20)))).await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.json);
}

#[tokio::test]
async fn a_phase_of_somebody_else_or_another_device_is_404() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (anna_token, anna_dev) = pair(&a, anna, 1).await;
    let (ben_token, _ben_dev) = pair(&a, ben, 2).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;

    // Ben cannot start a phase on Anna's device, nor with a device id he does not hold.
    let r = call(&a, "POST", "/api/v1/sleep-phases", &ben_token, Some(start_body(anna_dev, book_id, tracks[0], ago(30)))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.json["error"], "not_found");

    let phase = call(&a, "POST", "/api/v1/sleep-phases", &anna_token, Some(start_body(anna_dev, book_id, tracks[0], ago(30)))).await.json["id"].as_i64().unwrap();
    // Ben can neither end it nor see it as his: 404, and the phase stays open.
    let r = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &ben_token, Some(end_body(tracks[0], 0, ago(10), "user"))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // Anna's own phase cannot be ended from another device of hers either.
    let (anna_second_token, anna_second_dev) = pair(&a, anna, 3).await;
    let r = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &anna_second_token, Some(end_body(tracks[0], 0, ago(10), "user"))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "device {anna_second_dev}");
    assert_eq!(count(&a, &format!("SELECT count(*) FROM sleep_phase WHERE id = {phase} AND end_at IS NULL")).await, 1);
    // An unknown id is 404 as well.
    assert_eq!(call(&a, "PUT", "/api/v1/sleep-phases/999999", &anna_token, Some(end_body(tracks[0], 0, ago(10), "user"))).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn end_reasons_are_checked_and_timer_is_kept_as_sent() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;
    let at = ago(60);

    let phase = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], at))).await.json["id"].as_i64().unwrap();
    let bogus = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(tracks[0], 0, at + 1, "bogus"))).await;
    assert_eq!(bogus.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(bogus.json["error"], "invalid_end_reason");

    let backwards = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(tracks[0], 0, at - 1, "user"))).await;
    assert_eq!(backwards.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(backwards.json["error"], "invalid_end_at");

    // A track of another book is not an end of this one.
    let (_, other_tracks) = add_book(&a, "Die Säulen der Erde", &[1]).await;
    let foreign = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(other_tracks[0], 0, at + 1, "user"))).await;
    assert_eq!(foreign.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(foreign.json["error"], "invalid_track");

    // `timer` is accepted as input and stored unchanged; the server does not write it itself.
    let timer = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(tracks[0], 0, at + 1, "timer"))).await;
    assert_eq!(timer.status, StatusCode::OK, "{}", timer.json);
    assert_eq!(timer.json["end_reason"], "timer");
}

#[tokio::test]
async fn a_start_with_a_wrong_track_or_negative_position_is_422() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;
    let (_, other_tracks) = add_book(&a, "Die Säulen der Erde", &[1]).await;

    let r = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, other_tracks[0], ago(30)))).await;
    assert_eq!(r.json["error"], "invalid_track");
    let mut negative = start_body(device, book_id, tracks[0], ago(30));
    negative["position_ms"] = json!(-1);
    let r = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(negative)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(count(&a, "SELECT count(*) FROM sleep_phase").await, 0);
}

#[tokio::test]
async fn an_offline_start_is_kept_once_per_client_key() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[2]).await;
    let at = ago(120);
    let mut body = start_body(device, book_id, tracks[0], at);
    body["client_key"] = json!("phone-42");

    let first = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(body.clone())).await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.json);
    // The retry of the same report gives the same phase back and writes nothing new.
    let retry = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(body)).await;
    assert_eq!(retry.status, StatusCode::OK);
    assert_eq!(retry.json["id"], first.json["id"]);
    assert_eq!(count(&a, "SELECT count(*) FROM sleep_phase WHERE client_key = 'phone-42'").await, 1);
    // The keyed phase is open like any other: it blocks a second start for the book.
    let second = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], ago(10)))).await;
    assert_eq!(second.status, StatusCode::CONFLICT);
}

// ---- the statistics: listening in a phase is not a play ----

#[tokio::test]
async fn listening_during_a_phase_is_not_counted_but_the_progress_is_kept() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[1]).await;
    let track = tracks[0];
    let base = ago(120);

    // Before any phase: heard to the end, counted once (armed by a report at the start).
    assert_eq!(report(&a, &token, book_id, track, 0, false, base - 60_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, track, TRACK_MS, true, base - 30_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, track).await, 1);

    // The phase starts at `base`, still open.
    let phase = call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, track, base))).await;
    assert_eq!(phase.status, StatusCode::CREATED);
    let phase = phase.json["id"].as_i64().unwrap();

    // Heard to the end inside the open phase: not counted, and the report still stores the position.
    assert_eq!(report(&a, &token, book_id, track, 0, false, base + 10_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, track, TRACK_MS, true, base + 20_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, track).await, 1, "heard during the phase is not a play");
    a.store.flush().await.unwrap();
    let progress = a.store.progress_of(anna, book_id).await.unwrap().unwrap();
    assert_eq!(progress.position_ms, TRACK_MS, "the progress is written during a phase");

    // The phase ends at base + 100 s.
    let ended = call(&a, "PUT", &format!("/api/v1/sleep-phases/{phase}"), &token, Some(end_body(track, 0, base + 100_000, "user"))).await;
    assert_eq!(ended.status, StatusCode::OK, "{}", ended.json);

    // Offline reports, sent after the end, whose `at` is inside [start, end): not counted.
    assert_eq!(report(&a, &token, book_id, track, 0, false, base + 50_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, track, TRACK_MS, true, base + 90_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, track).await, 1);

    // After the phase (at >= end): counted again, because the track was re-armed outside the phase.
    assert_eq!(report(&a, &token, book_id, track, 0, false, base + 200_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, track, TRACK_MS, true, base + 210_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, track).await, 2);
}

#[tokio::test]
async fn a_phase_gates_only_its_own_book_and_profile() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (ben_token, _) = pair(&a, ben, 2).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[1]).await;
    let (other_id, other_tracks) = add_book(&a, "Die Säulen der Erde", &[1]).await;
    let base = ago(60);

    assert_eq!(call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], base))).await.status, StatusCode::CREATED);
    // Another book of Anna's: counted.
    assert_eq!(report(&a, &token, other_id, other_tracks[0], TRACK_MS, true, base + 1_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, other_id, other_tracks[0]).await, 1);
    // The same book for Ben, who has no phase: counted.
    assert_eq!(report(&a, &ben_token, book_id, tracks[0], TRACK_MS, true, base + 1_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, ben, book_id, tracks[0]).await, 1);
    // The same book for Anna during the phase: not counted.
    assert_eq!(report(&a, &token, book_id, tracks[0], TRACK_MS, true, base + 2_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, tracks[0]).await, 0);
}

#[tokio::test]
async fn a_report_from_before_the_phase_counts() {
    // A report whose `at` is before the phase started counts: the phase was not open then.
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, 1).await;
    let (book_id, tracks) = add_book(&a, "Kinder der Freiheit", &[1]).await;
    let base = ago(60);
    assert_eq!(call(&a, "POST", "/api/v1/sleep-phases", &token, Some(start_body(device, book_id, tracks[0], base))).await.status, StatusCode::CREATED);
    assert_eq!(report(&a, &token, book_id, tracks[0], 0, false, base - 10_000).await, StatusCode::NO_CONTENT);
    assert_eq!(report(&a, &token, book_id, tracks[0], TRACK_MS, true, base - 5_000).await, StatusCode::NO_CONTENT);
    assert_eq!(plays_of(&a, anna, book_id, tracks[0]).await, 1);
}
