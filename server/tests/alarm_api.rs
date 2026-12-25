// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Alarms of the apps (`docs/spec-sleep-and-alarm.md`, `src/api_alarms.rs`): CRUD, ownership, shared devices, the sources,
//! the time zone, the limit and the computation of `next_fire_at`.

mod common;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use common::{book, open};
use david_server::alarms::{self, PER_PROFILE_MAX, RETRY_MS, SleepStartInput};
use david_server::api::{ApiState, router};
use david_server::{NewProfile, Role, Store};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};
use serde_json::{Value, json};
use tower::ServiceExt;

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

/// Pairs a device of `user` (shared or not) and returns (session token, device id).
async fn pair(a: &Api, user: i64, shared: bool, n: u8) -> (String, i64) {
    let e = a.store.create_enrollment(user, shared, a.admin).await.unwrap();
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

async fn exec(db: &DatabaseConnection, sql: &str) {
    db.execute_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap();
}

/// A valid body: daily Monday to Friday at 07:00, playing `source_kind` `source_id` on `device`.
fn body(device: i64, source_kind: &str, source_id: i64) -> Value {
    json!({
        "name": "Morgen",
        "device_id": device,
        "time_of_day": "07:00",
        "weekdays": 31,
        "source_kind": source_kind,
        "source_id": source_id,
        "fade_in_s": 30,
        "volume": 0.8,
        "snooze_s": 540,
        "enabled": true,
    })
}

fn with(mut v: Value, key: &str, val: Value) -> Value {
    v[key] = val;
    v
}

fn error_code(r: &Reply) -> &str {
    r.json["error"].as_str().unwrap_or("")
}

/// Imports a released audiobook and returns its id.
async fn released_book(a: &Api, title: &str) -> i64 {
    let b = book("Ken Follett", title, &[1]);
    let folder = b.folder.clone();
    a.store.import_books(vec![b]).await.unwrap();
    let id = a.store.find_book(&folder).await.unwrap().unwrap().id;
    a.store.release_book(id, 0).await.unwrap();
    id
}

/// The instant of a wall-clock time in Europe/Berlin (independent of the code under test).
fn berlin(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
    jiff::civil::date(y, mo, d).at(h, mi, 0, 0).in_tz("Europe/Berlin").unwrap().timestamp().as_millisecond()
}

fn utc(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
    jiff::civil::date(y, mo, d).at(h, mi, 0, 0).in_tz("UTC").unwrap().timestamp().as_millisecond()
}

// ---- next_fire_at (pure) ----

#[test]
fn next_fire_at_takes_the_listed_weekdays() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // Saturday 2026-12-26 12:00: the next Monday to Friday 07:00 is Monday 2026-12-28.
    let now = berlin(2026, 12, 26, 12, 0);
    assert_eq!(alarms::next_fire_at(now, &tz, 7, 0, 31), Some(berlin(2026, 12, 28, 7, 0)));
    // Sunday only (bit 6), from Friday 2026-12-25: Sunday 2026-12-27.
    let fri = berlin(2026, 12, 25, 8, 0);
    assert_eq!(alarms::next_fire_at(fri, &tz, 7, 0, 64), Some(berlin(2026, 12, 27, 7, 0)));
    // Every day (127) from Friday 08:00: Saturday 07:00.
    assert_eq!(alarms::next_fire_at(fri, &tz, 7, 0, 127), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn next_fire_at_one_time_is_the_next_occurrence() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // 0 is one-time: after 07:00 it is tomorrow's 07:00, before it is today's.
    assert_eq!(alarms::next_fire_at(berlin(2026, 12, 25, 8, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 26, 7, 0)));
    assert_eq!(alarms::next_fire_at(berlin(2026, 12, 25, 6, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 25, 7, 0)));
    // A time that is exactly now counts.
    assert_eq!(alarms::next_fire_at(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 25, 7, 0)));
}

#[test]
fn one_time_alarm_at_0700_from_0600_and_0800() {
    // Spec example: a one-time alarm at 07:00, checked at 06:00 (today) and at 08:00 (tomorrow), with no weekday condition.
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    assert_eq!(alarms::next_fire_at(berlin(2026, 12, 25, 6, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 25, 7, 0)));
    assert_eq!(alarms::next_fire_at(berlin(2026, 12, 25, 8, 0), &tz, 7, 0, 0), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn one_time_alarm_has_no_next_ring_after_it_rang() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // It rang on 2026-12-25 at 07:00: nothing follows, the caller switches it off.
    assert_eq!(alarms::next_fire_after(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 0), None);
    // A repeating alarm of the same time does have one.
    assert_eq!(alarms::next_fire_after(berlin(2026, 12, 25, 7, 0), &tz, 7, 0, 127), Some(berlin(2026, 12, 26, 7, 0)));
}

#[test]
fn one_time_alarm_in_the_autumn_overlap_rings_at_the_first_0230() {
    // 2026-10-25 02:30 happens twice in Berlin; a one-time alarm takes the first occurrence (00:30 UTC), not the second.
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let at = alarms::next_fire_at(utc(2026, 10, 24, 10, 0), &tz, 2, 30, 0).unwrap();
    assert_eq!(at, utc(2026, 10, 25, 0, 30));
    assert_ne!(at, utc(2026, 10, 25, 1, 30));
}

#[test]
fn one_time_alarm_warns_only_when_its_ring_is_on_the_switch_day() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // 02:30 on 2026-10-20 is a single ring on a normal day, so the switch on the 25th does not concern it.
    assert_eq!(alarms::dst_warning(berlin(2026, 10, 19, 12, 0), &tz, 2, 30, 0), None);
    // Set on the switch day before the first 02:30 has passed: its one ring is on that day, so it is warned.
    assert_eq!(alarms::dst_warning(utc(2026, 10, 25, 0, 0), &tz, 2, 30, 0), Some("dst_overlap"));
    // After the first 02:30 has passed, the next one-time ring is another day: no warning.
    assert_eq!(alarms::dst_warning(utc(2026, 10, 25, 0, 45), &tz, 2, 30, 0), None);
}

#[test]
fn next_fire_at_follows_winter_and_summer_time_of_berlin() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // Summer (CEST, UTC+2): 06:30 local is 04:30 UTC.
    let summer = alarms::next_fire_at(berlin(2026, 7, 1, 12, 0), &tz, 6, 30, 127).unwrap();
    assert_eq!(summer, berlin(2026, 7, 2, 6, 30));
    assert_eq!(summer, utc(2026, 7, 2, 4, 30));
    // Winter (CET, UTC+1): 06:30 local is 05:30 UTC.
    let winter = alarms::next_fire_at(berlin(2026, 12, 25, 12, 0), &tz, 6, 30, 127).unwrap();
    assert_eq!(winter, berlin(2026, 12, 26, 6, 30));
    assert_eq!(winter, utc(2026, 12, 26, 5, 30));
}

#[test]
fn next_fire_at_uses_the_zone_of_the_device() {
    let ny = jiff::tz::TimeZone::get("America/New_York").unwrap();
    // 12:00 in Berlin on 2026-12-25 is 06:00 in New York, so the next 07:00 there is that same day, 12:00 UTC (Berlin would say 07:00 CET, 06:00 UTC).
    let now = berlin(2026, 12, 25, 12, 0);
    assert_eq!(alarms::next_fire_at(now, &ny, 7, 0, 0), Some(utc(2026, 12, 25, 12, 0)));
    assert_eq!(alarms::next_fire_at(now, &jiff::tz::TimeZone::get("Europe/Berlin").unwrap(), 7, 0, 0), Some(berlin(2026, 12, 26, 7, 0)));
}

/// Local (Berlin) clock reading of an instant, as `(date, hour, minute)`.
fn berlin_clock(ms: i64) -> (String, i8, i8) {
    let z = jiff::Timestamp::from_millisecond(ms).unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Berlin").unwrap());
    (z.date().to_string(), z.hour(), z.minute())
}

/// `n` rings in a row: each one is computed from the previous ring by `next_fire_after`, never by adding a span.
fn rings(start_ms: i64, n: usize, h: i8, m: i8, weekdays: i64) -> Vec<i64> {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let mut out = Vec::new();
    let mut at = alarms::next_fire_at(start_ms, &tz, h, m, weekdays).unwrap();
    out.push(at);
    for _ in 1..n {
        at = alarms::next_fire_after(at, &tz, h, m, weekdays).unwrap();
        out.push(at);
    }
    out
}

#[test]
fn dst_gap_02_30_on_march_29_rings_at_0330() {
    // 2026-03-29 02:30 does not exist in Berlin (02:00 CET jumps to 03:00 CEST). Sunday weekly alarm at 02:30.
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // Shortly before: 01:00 UTC is 02:00 CET on the 29th.
    let just_before = utc(2026, 3, 29, 1, 0);
    let at = alarms::next_fire_at(just_before, &tz, 2, 30, 64).unwrap();
    // The clock shows 03:30 CEST after the jump, which is 01:30 UTC.
    assert_eq!(at, utc(2026, 3, 29, 1, 30));
    assert_eq!(at, berlin(2026, 3, 29, 3, 30));
    assert_eq!(berlin_clock(at), ("2026-03-29".to_owned(), 3, 30));
    // From Saturday 2026-03-28 12:00 CET the same result comes out.
    let saturday = alarms::next_fire_at(utc(2026, 3, 28, 11, 0), &tz, 2, 30, 64).unwrap();
    assert_eq!(saturday, utc(2026, 3, 29, 1, 30));
    // After the ring, the next Sunday is 02:30 CEST (00:30 UTC): the rule is re-applied, not 7 x 24 h added.
    let next = alarms::next_fire_after(at, &tz, 2, 30, 64).unwrap();
    assert_eq!(next, utc(2026, 4, 5, 0, 30));
    assert_eq!(berlin_clock(next), ("2026-04-05".to_owned(), 2, 30));
}

#[test]
fn dst_overlap_02_30_on_october_25_takes_the_first_occurrence() {
    // 2026-10-25 02:30 happens twice in Berlin: 02:30 CEST (00:30 UTC) and 02:30 CET (01:30 UTC). The first one counts.
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    let at = alarms::next_fire_at(utc(2026, 10, 24, 10, 0), &tz, 2, 30, 64).unwrap();
    assert_eq!(at, utc(2026, 10, 25, 0, 30), "the first occurrence, CEST, +02:00 in UTC arithmetic");
    assert_ne!(at, utc(2026, 10, 25, 1, 30), "not the second occurrence");
    assert_eq!(berlin_clock(at), ("2026-10-25".to_owned(), 2, 30));
    // Once the first occurrence has passed (02:45 CEST), the second 02:30 is not used; the next one is the day after.
    let later = alarms::next_fire_at(utc(2026, 10, 25, 0, 45), &tz, 2, 30, 127).unwrap();
    assert_eq!(later, utc(2026, 10, 26, 1, 30), "02:30 CET on the 26th");
}

#[test]
fn weekly_0700_keeps_local_time_across_the_march_switch() {
    // Every day at 07:00 Berlin, from Friday 2026-03-27 12:00 CET. The UTC offset changes on the 29th.
    let r = rings(utc(2026, 3, 27, 11, 0), 4, 7, 0, 127);
    // From Friday 12:00 CET the first ring is Saturday 28 March 07:00 CET = 06:00 UTC.
    assert_eq!(r[0], utc(2026, 3, 28, 6, 0), "28 March 07:00 CET = 06:00 UTC");
    assert_eq!(r[1], utc(2026, 3, 29, 5, 0), "29 March 07:00 CEST = 05:00 UTC (the switch)");
    assert_eq!(r[2], utc(2026, 3, 30, 5, 0), "30 March 07:00 CEST = 05:00 UTC");
    assert_eq!(r[3], utc(2026, 3, 31, 5, 0), "31 March 07:00 CEST = 05:00 UTC");
    for at in &r {
        let (_, h, m) = berlin_clock(*at);
        assert_eq!((h, m), (7, 0), "every ring is at 07:00 local time");
    }
}

#[test]
fn weekly_0700_keeps_local_time_across_the_october_switch() {
    // Every day at 07:00 Berlin, from Friday 2026-10-23 12:00 CEST. The offset changes back on the 25th.
    let r = rings(utc(2026, 10, 23, 10, 0), 4, 7, 0, 127);
    assert_eq!(r[0], utc(2026, 10, 24, 5, 0), "24 October 07:00 CEST = 05:00 UTC");
    assert_eq!(r[1], utc(2026, 10, 25, 6, 0), "25 October 07:00 CET = 06:00 UTC (the switch)");
    assert_eq!(r[2], utc(2026, 10, 26, 6, 0), "26 October 07:00 CET = 06:00 UTC");
    assert_eq!(r[3], utc(2026, 10, 27, 6, 0), "27 October 07:00 CET = 06:00 UTC");
    for at in &r {
        let (_, h, m) = berlin_clock(*at);
        assert_eq!((h, m), (7, 0), "every ring is at 07:00 local time");
    }
}

#[test]
fn recomputing_after_a_ring_gives_the_next_ring_without_a_jump() {
    let tz = jiff::tz::TimeZone::get("Europe/Berlin").unwrap();
    // The ring of Sunday 2026-03-29 07:00 CEST (05:00 UTC) is followed by Monday 07:00 CEST (05:00 UTC), not by 05:00 + 24 h
    // plus a correction, and not by the same instant again.
    let fired = utc(2026, 3, 29, 5, 0);
    assert_eq!(alarms::next_fire_after(fired, &tz, 7, 0, 127), Some(utc(2026, 3, 30, 5, 0)));
    // Ring of Saturday 2026-03-28 07:00 CET (06:00 UTC) with the weekdays Mon to Fri: the next one is Monday 30 March, 07:00 CEST.
    let fired = utc(2026, 3, 28, 6, 0);
    assert_eq!(alarms::next_fire_after(fired, &tz, 7, 0, 31), Some(utc(2026, 3, 30, 5, 0)));
    // Recomputing from a ring is the same as asking for the first instant after it.
    assert_eq!(alarms::next_fire_after(fired, &tz, 7, 0, 31), alarms::next_fire_at(fired + 1, &tz, 7, 0, 31));
}

#[test]
fn parse_time_takes_only_hh_mm() {
    assert_eq!(alarms::parse_time("07:05"), Some((7, 5)));
    assert_eq!(alarms::parse_time("23:59"), Some((23, 59)));
    for bad in ["7:00", "24:00", "07:60", "07-00", "+7:00", "07:0", "07:00 ", "ab:cd"] {
        assert_eq!(alarms::parse_time(bad), None, "{bad} must be refused");
    }
}

// ---- the API ----

#[tokio::test]
async fn crud_round_trip() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();

    let created = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json);
    let id = created.json["id"].as_i64().unwrap();
    assert_eq!(created.json["device_id"], device);
    assert_eq!(created.json["enabled"], true);
    assert_eq!(created.json["time_of_day"], "07:00");
    assert!(created.json["next_fire_at"].as_i64().is_some(), "an enabled alarm has next_fire_at");

    let listed = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.json.as_array().unwrap().len(), 1);
    assert_eq!(listed.json[0]["name"], "Morgen");

    // Replace: switched off, so next_fire_at is cleared.
    let off = call(&a, "PUT", &format!("/api/v1/alarms/{id}"), &token, Some(with(body(device, "playlist", playlist), "enabled", json!(false)))).await;
    assert_eq!(off.status, StatusCode::OK, "{}", off.json);
    assert_eq!(off.json["enabled"], false);
    assert!(off.json["next_fire_at"].is_null());

    let on = call(&a, "PUT", &format!("/api/v1/alarms/{id}"), &token, Some(with(body(device, "playlist", playlist), "name", json!("Früh")))).await;
    assert_eq!(on.status, StatusCode::OK);
    assert_eq!(on.json["name"], "Früh");
    assert!(on.json["next_fire_at"].as_i64().is_some());

    let gone = call(&a, "DELETE", &format!("/api/v1/alarms/{id}"), &token, None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    let again = call(&a, "DELETE", &format!("/api/v1/alarms/{id}"), &token, None).await;
    assert_eq!(again.status, StatusCode::NOT_FOUND);
    assert_eq!(call(&a, "GET", "/api/v1/alarms", &token, None).await.json.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn an_alarm_of_somebody_else_is_not_found() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (anna_token, anna_dev) = pair(&a, anna, false, 1).await;
    let (ben_token, ben_dev) = pair(&a, ben, false, 2).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let alarm = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "playlist", playlist))).await.json["id"].as_i64().unwrap();

    assert_eq!(call(&a, "GET", "/api/v1/alarms", &ben_token, None).await.json.as_array().unwrap().len(), 0);
    let put = call(&a, "PUT", &format!("/api/v1/alarms/{alarm}"), &ben_token, Some(with(body(ben_dev, "playlist", playlist), "name", json!("Mein")))).await;
    assert_eq!(put.status, StatusCode::NOT_FOUND);
    assert_eq!(error_code(&put), "not_found");
    assert_eq!(call(&a, "DELETE", &format!("/api/v1/alarms/{alarm}"), &ben_token, None).await.status, StatusCode::NOT_FOUND);

    // Anna's alarm is untouched.
    let still = call(&a, "GET", "/api/v1/alarms", &anna_token, None).await;
    assert_eq!(still.json[0]["name"], "Morgen");
}

#[tokio::test]
async fn a_device_of_somebody_else_is_refused_unless_shared() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (_anna_token, anna_dev) = pair(&a, anna, false, 1).await;
    let (ben_token, _ben_dev) = pair(&a, ben, false, 2).await;
    let ben_playlist = a.store.create_playlist(ben, "Ben").await.unwrap();

    let r = call(&a, "POST", "/api/v1/alarms", &ben_token, Some(body(anna_dev, "playlist", ben_playlist))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&r), "unknown_device");
}

#[tokio::test]
async fn shared_device_lists_only_the_signed_in_profile() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    // Anna owns the shared device; Ben signs in on it.
    let (anna_token, shared) = pair(&a, anna, true, 1).await;
    let ben_token = a.store.create_session(ben, Role::Member, Some(shared)).await.unwrap();
    let anna_pl = a.store.create_playlist(anna, "Anna").await.unwrap();
    let ben_pl = a.store.create_playlist(ben, "Ben").await.unwrap();

    let anna_alarm = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(shared, "playlist", anna_pl))).await;
    assert_eq!(anna_alarm.status, StatusCode::CREATED, "{}", anna_alarm.json);
    let ben_alarm = call(&a, "POST", "/api/v1/alarms", &ben_token, Some(with(body(shared, "playlist", ben_pl), "name", json!("Ben-Wecker")))).await;
    assert_eq!(ben_alarm.status, StatusCode::CREATED, "{}", ben_alarm.json);
    let ben_id = ben_alarm.json["id"].as_i64().unwrap();

    let anna_list = call(&a, "GET", "/api/v1/alarms", &anna_token, None).await;
    assert_eq!(anna_list.json.as_array().unwrap().len(), 1);
    assert_eq!(anna_list.json[0]["name"], "Morgen");
    let ben_list = call(&a, "GET", "/api/v1/alarms", &ben_token, None).await;
    assert_eq!(ben_list.json.as_array().unwrap().len(), 1);
    assert_eq!(ben_list.json[0]["name"], "Ben-Wecker");

    // Anna cannot change Ben's alarm on the same device.
    let r = call(&a, "PUT", &format!("/api/v1/alarms/{ben_id}"), &anna_token, Some(body(shared, "playlist", anna_pl))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sources_must_belong_to_the_profile_or_be_visible() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (anna_token, anna_dev) = pair(&a, anna, false, 1).await;
    let ben_playlist = a.store.create_playlist(ben, "Ben").await.unwrap();
    let released = released_book(&a, "Kinder der Freiheit").await;
    let unreleased = {
        let b = book("Ken Follett", "Nicht freigegeben", &[1]);
        let folder = b.folder.clone();
        a.store.import_books(vec![b]).await.unwrap();
        a.store.find_book(&folder).await.unwrap().unwrap().id
    };

    // A playlist of somebody else, and a playlist that does not exist.
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "playlist", ben_playlist))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&r), "unknown_source");
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "playlist", 999_999))).await;
    assert_eq!(error_code(&r), "unknown_source");

    // A book that is not released for the profile.
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "book", unreleased))).await;
    assert_eq!(error_code(&r), "unknown_source");

    // An audiobook as album, and an album as book: the kind must fit.
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "album", released))).await;
    assert_eq!(error_code(&r), "unknown_source");
    let db = raw(&a).await;
    exec(&db, &format!("UPDATE book SET kind = 'music' WHERE id = {released}")).await;
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "book", released))).await;
    assert_eq!(error_code(&r), "unknown_source");
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "album", released))).await;
    assert_eq!(r.status, StatusCode::CREATED, "a released album is a valid source: {}", r.json);

    // A released audiobook is a valid source.
    let audiobook = released_book(&a, "Die Säulen der Erde").await;
    let r = call(&a, "POST", "/api/v1/alarms", &anna_token, Some(body(anna_dev, "book", audiobook))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
}

#[tokio::test]
async fn an_invalid_time_zone_of_the_device_is_422() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    exec(&raw(&a).await, &format!("UPDATE device SET time_zone = 'Mars/Olympus' WHERE id = {device}")).await;

    let r = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&r), "invalid_time_zone");
}

#[tokio::test]
async fn a_profile_may_have_fifty_alarms() {
    assert_eq!(PER_PROFILE_MAX, 50);
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();

    for n in 0..50 {
        let r = call(&a, "POST", "/api/v1/alarms", &token, Some(with(body(device, "playlist", playlist), "name", json!(format!("W{n:02}"))))).await;
        assert_eq!(r.status, StatusCode::CREATED, "alarm {n}: {}", r.json);
    }
    let r = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&r), "too_many_alarms");

    // Deleting one makes room again.
    let first = call(&a, "GET", "/api/v1/alarms", &token, None).await.json[0]["id"].as_i64().unwrap();
    assert_eq!(call(&a, "DELETE", &format!("/api/v1/alarms/{first}"), &token, None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await.status, StatusCode::CREATED);
}

#[tokio::test]
async fn field_limits_are_422_and_the_bounds_are_accepted() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let p = |k: &str, v: Value| with(body(device, "playlist", playlist), k, v);

    let cases = [
        (p("name", json!("")), "invalid_name"),
        (p("name", json!("   ")), "invalid_name"),
        (p("name", json!("x".repeat(101))), "invalid_name"),
        (p("time_of_day", json!("7:00")), "invalid_time"),
        (p("time_of_day", json!("24:00")), "invalid_time"),
        (p("time_of_day", json!("07:60")), "invalid_time"),
        (p("weekdays", json!(128)), "invalid_weekdays"),
        (p("weekdays", json!(-1)), "invalid_weekdays"),
        (p("source_kind", json!("podcast")), "invalid_source_kind"),
        (p("fade_in_s", json!(601)), "invalid_fade_in"),
        (p("fade_in_s", json!(-1)), "invalid_fade_in"),
        (p("volume", json!(0)), "invalid_volume"),
        (p("volume", json!(1.5)), "invalid_volume"),
        (p("snooze_s", json!(59)), "invalid_snooze"),
        (p("snooze_s", json!(3601)), "invalid_snooze"),
    ];
    for (v, code) in cases {
        let r = call(&a, "POST", "/api/v1/alarms", &token, Some(v.clone())).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{v} must be refused");
        assert_eq!(error_code(&r), code, "{v}");
    }
    // A missing device is refused by the request itself.
    let mut no_device = body(device, "playlist", playlist);
    no_device.as_object_mut().unwrap().remove("device_id");
    let r = call(&a, "POST", "/api/v1/alarms", &token, Some(no_device)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // The bounds themselves are fine: snooze 60 and 3600, fade-in 0 and 600, weekdays 0 and 127.
    for (k, v) in [("snooze_s", 60), ("snooze_s", 3600), ("fade_in_s", 600), ("fade_in_s", 0), ("weekdays", 0), ("weekdays", 127)] {
        let r = call(&a, "POST", "/api/v1/alarms", &token, Some(p(k, json!(v)))).await;
        assert_eq!(r.status, StatusCode::CREATED, "{k}={v}: {}", r.json);
    }
    let r = call(&a, "POST", "/api/v1/alarms", &token, Some(p("volume", json!(1.0)))).await;
    assert_eq!(r.status, StatusCode::CREATED);
}

#[tokio::test]
async fn next_fire_at_from_the_api_is_the_local_time_of_the_device() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();

    let r = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    let at = r.json["next_fire_at"].as_i64().unwrap();
    let now = david_server::now_ms();
    assert!(at >= now, "the next ring is not in the past");
    assert!(at - now <= 8 * 24 * 3600 * 1000, "Monday to Friday comes within a week");
    let local = jiff::Timestamp::from_millisecond(at).unwrap().to_zoned(jiff::tz::TimeZone::get("Europe/Berlin").unwrap());
    assert_eq!((local.hour(), local.minute()), (7, 0));
    assert!(local.weekday().to_monday_zero_offset() < 5, "a Monday to Friday alarm rings on a weekday");
}

// ---- time zone of the device (PUT /api/v1/devices/{id}/time-zone) ----

fn time_zone_path(device: i64) -> String {
    format!("/api/v1/devices/{device}/time-zone")
}

async fn stored_zone(a: &Api, device: i64) -> String {
    let row = raw(a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT time_zone FROM device WHERE id = {device}"))).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

#[tokio::test]
async fn a_new_time_zone_is_stored_and_the_alarms_are_worked_out_again() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    // 07:00, Monday to Friday, in Europe/Berlin (the default of a new device).
    let created = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    let alarm = created.json["id"].as_i64().unwrap();
    assert_eq!(stored_zone(&a, device).await, "Europe/Berlin");

    let before = david_server::now_ms();
    let r = call(&a, "PUT", &time_zone_path(device), &token, Some(json!({ "time_zone": "America/New_York" }))).await;
    let after = david_server::now_ms();
    assert_eq!(r.status, StatusCode::OK, "{}", r.json);
    assert_eq!(r.json["time_zone"], "America/New_York");
    assert_eq!(stored_zone(&a, device).await, "America/New_York");

    // The ring is 07:00 New York time on a weekday, at the first such instant from now. It is 11:00 UTC (summer) or 12:00 UTC (winter).
    let listed = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    let at = listed.json.as_array().unwrap().iter().find(|x| x["id"] == alarm).unwrap()["next_fire_at"].as_i64().unwrap();
    let ny = jiff::tz::TimeZone::get("America/New_York").unwrap();
    let local = jiff::Timestamp::from_millisecond(at).unwrap().to_zoned(ny.clone());
    assert_eq!((local.hour(), local.minute()), (7, 0));
    assert!(local.weekday().to_monday_zero_offset() < 5);
    let utc_hour = jiff::Timestamp::from_millisecond(at).unwrap().to_zoned(jiff::tz::TimeZone::UTC).hour();
    assert!(utc_hour == 11 || utc_hour == 12, "07:00 New York is 11:00 or 12:00 UTC, got {utc_hour}");
    // Same result as the rule computed directly for the instant before and after the request.
    let lo = alarms::next_fire_at(before, &ny, 7, 0, 31).unwrap();
    let hi = alarms::next_fire_at(after, &ny, 7, 0, 31).unwrap();
    assert!(lo <= at && at <= hi, "{lo} <= {at} <= {hi}");
    // Not the Berlin instant of the same clock time (which is 5 or 6 hours earlier in UTC).
    assert_ne!(at, alarms::next_fire_at(before, &jiff::tz::TimeZone::get("Europe/Berlin").unwrap(), 7, 0, 31).unwrap());
}

#[tokio::test]
async fn an_unknown_time_zone_is_422_and_nothing_changes() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;

    for name in ["Mars/Olympus", "", "Europe/Berlin; DROP", "+02:00"] {
        let r = call(&a, "PUT", &time_zone_path(device), &token, Some(json!({ "time_zone": name }))).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{name:?}: {}", r.json);
        assert_eq!(error_code(&r), "invalid_time_zone");
    }
    assert_eq!(stored_zone(&a, device).await, "Europe/Berlin");
}

#[tokio::test]
async fn another_devices_time_zone_is_not_found() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (anna_token, anna_dev) = pair(&a, anna, false, 1).await;
    let (_ben_token, ben_dev) = pair(&a, ben, false, 2).await;

    // Anna's session names Ben's device: 404, and Ben's zone stays as it was.
    let r = call(&a, "PUT", &time_zone_path(ben_dev), &anna_token, Some(json!({ "time_zone": "America/New_York" }))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(error_code(&r), "not_found");
    assert_eq!(stored_zone(&a, ben_dev).await, "Europe/Berlin");

    // Anna's own device is her own: the same call on it works.
    let own = call(&a, "PUT", &time_zone_path(anna_dev), &anna_token, Some(json!({ "time_zone": "America/New_York" }))).await;
    assert_eq!(own.status, StatusCode::OK);
}

#[tokio::test]
async fn a_browser_session_has_no_device_and_gets_not_found() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (_token, device) = pair(&a, anna, false, 1).await;
    let browser = a.store.create_session(anna, Role::Member, None).await.unwrap();
    let r = call(&a, "PUT", &time_zone_path(device), &browser, Some(json!({ "time_zone": "America/New_York" }))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(stored_zone(&a, device).await, "Europe/Berlin");
}

#[tokio::test]
async fn the_same_time_zone_changes_nothing() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let alarm = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await.json["id"].as_i64().unwrap();

    let before = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    let before = before.json.as_array().unwrap().iter().find(|x| x["id"] == alarm).unwrap().clone();
    let r = call(&a, "PUT", &time_zone_path(device), &token, Some(json!({ "time_zone": "Europe/Berlin" }))).await;
    assert_eq!(r.status, StatusCode::OK);
    let after = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    let after = after.json.as_array().unwrap().iter().find(|x| x["id"] == alarm).unwrap().clone();
    // No write at all: the alarm's own update time and its next ring are the same.
    assert_eq!(before["updated_at"], after["updated_at"]);
    assert_eq!(before["next_fire_at"], after["next_fire_at"]);
}

#[tokio::test]
async fn a_revoked_device_cannot_change_its_time_zone() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    a.store.revoke_device(device).await.unwrap();
    // Revoking ends the session of the device, so the request has no valid token: 401 from the sign-in check, not 404.
    let r = call(&a, "PUT", &time_zone_path(device), &token, Some(json!({ "time_zone": "America/New_York" }))).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(stored_zone(&a, device).await, "Europe/Berlin");
}

// ---- warning "dst_overlap" (a rule that falls twice on a daylight-saving switch) ----

fn berlin_zone() -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get("Europe/Berlin").unwrap()
}

#[test]
fn dst_warning_02_30_every_day_before_the_october_switch() {
    let now = berlin(2026, 10, 20, 12, 0);
    assert_eq!(alarms::dst_warning(now, &berlin_zone(), 2, 30, 127), Some("dst_overlap"));
    // The warning is a property of the rule: the same rule is warned about on the day of the switch itself.
    assert_eq!(alarms::dst_warning(berlin(2026, 10, 25, 0, 30), &berlin_zone(), 2, 30, 127), Some("dst_overlap"));
}

#[test]
fn dst_warning_ends_after_the_switch_day() {
    // The next clock change after the switch is the spring one (2027-03-28): no repeated hour is pending.
    assert_eq!(alarms::dst_warning(berlin(2026, 10, 26, 12, 0), &berlin_zone(), 2, 30, 127), None);
    assert_eq!(alarms::dst_warning(berlin(2026, 12, 25, 12, 0), &berlin_zone(), 2, 30, 127), None);
}

#[test]
fn dst_warning_is_none_for_an_ordinary_time_and_for_a_day_without_switch() {
    let now = berlin(2026, 10, 20, 12, 0);
    assert_eq!(alarms::dst_warning(now, &berlin_zone(), 7, 0, 127), None, "07:00 is never doubled");
    // Monday only: the switch days are Sundays, so the Monday 02:30 never falls twice in the horizon.
    assert_eq!(alarms::dst_warning(now, &berlin_zone(), 2, 30, 1), None);
}

#[tokio::test]
async fn warning_is_on_the_alarm_and_follows_the_rule() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();

    // The clock of the run decides whether the next autumn change is near; the API must give the same answer as the rule
    // (the rule itself is pinned by the pure tests above).
    let zone = berlin_zone();
    let now = david_server::now_ms();
    let night = with(with(body(device, "playlist", playlist), "time_of_day", json!("02:30")), "weekdays", json!(127));
    let expected = alarms::dst_warning(now, &zone, 2, 30, 127);
    let created = call(&a, "POST", "/api/v1/alarms", &token, Some(night.clone())).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.json);
    assert_eq!(created.json["warning"].as_str(), expected, "{}", created.json);
    let id = created.json["id"].as_i64().unwrap();

    let listed = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    assert_eq!(listed.json[0]["warning"].as_str(), expected);

    let replaced = call(&a, "PUT", &format!("/api/v1/alarms/{id}"), &token, Some(night)).await;
    assert_eq!(replaced.json["warning"].as_str(), expected);

    // 07:00 never has a warning.
    let morning = call(&a, "POST", "/api/v1/alarms", &token, Some(body(device, "playlist", playlist))).await;
    assert!(morning.json["warning"].is_null(), "{}", morning.json);
}

// ---- alarm events, the one repeat and "missed" (docs/spec-sleep-and-alarm.md, decision 2026-12-25) ----

/// Monday to Friday 07:00 Berlin, with `next_fire_at` set to `next` (the test decides the instant of the ring).
async fn weekly_alarm_due(a: &Api, token: &str, device: i64, playlist: i64, next: i64) -> i64 {
    let id = call(a, "POST", "/api/v1/alarms", token, Some(body(device, "playlist", playlist))).await.json["id"].as_i64().unwrap();
    exec(&raw(a).await, &format!("UPDATE alarm SET next_fire_at = {next} WHERE id = {id}")).await;
    id
}

async fn next_of(a: &Api, id: i64) -> Option<i64> {
    let row = raw(a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT next_fire_at FROM alarm WHERE id = {id}"))).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

async fn enabled_of(a: &Api, id: i64) -> i64 {
    let row = raw(a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT enabled FROM alarm WHERE id = {id}"))).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

async fn events_of(a: &Api, id: i64, kind: &str) -> i64 {
    let row = raw(a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT count(*) FROM alarm_event WHERE alarm_id = {id} AND kind = '{kind}'"))).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

fn event(alarm: i64, kind: &str, at: i64) -> Value {
    json!({ "alarm_id": alarm, "kind": kind, "at": at })
}

/// Monday 2026-12-28 07:00 Berlin and the days after it.
fn monday_ring() -> i64 {
    berlin(2026, 12, 28, 7, 0)
}

#[tokio::test]
async fn ring_confirms_and_plans_the_next_weekday() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &token, device, playlist, ring).await;

    let r = call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(alarm, "ring", ring))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(r.json["id"], alarm);
    assert_eq!(r.json["next_fire_at"], berlin(2026, 12, 29, 7, 0), "the next weekday ring, from the rule");
    assert_eq!(events_of(&a, alarm, "ring").await, 1);
    assert_eq!(enabled_of(&a, alarm).await, 1);
}

#[tokio::test]
async fn snooze_rings_again_after_snooze_s_and_is_not_due_before() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &token, device, playlist, ring).await;

    let at = ring + 60_000;
    let r = call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(alarm, "snooze", at))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    let next = at + 540 * 1000;
    assert_eq!(next_of(&a, alarm).await, Some(next), "snooze_s (540 s) after the snooze");
    assert_eq!(events_of(&a, alarm, "snooze").await, 1);
    assert_eq!(enabled_of(&a, alarm).await, 1, "snoozing does not switch the alarm off");
    assert!(a.store.process_due(next - 1, Some(anna)).await.unwrap().is_empty(), "not due before the snooze is over");
}

#[tokio::test]
async fn off_of_a_one_time_alarm_switches_it_off_and_a_weekly_one_plans_the_next() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();

    let once = call(&a, "POST", "/api/v1/alarms", &token, Some(with(body(device, "playlist", playlist), "weekdays", json!(0)))).await.json["id"].as_i64().unwrap();
    exec(&raw(&a).await, &format!("UPDATE alarm SET next_fire_at = {ring} WHERE id = {once}")).await;
    let r = call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(once, "off", ring))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(enabled_of(&a, once).await, 0);
    assert_eq!(next_of(&a, once).await, None);
    assert_eq!(r.json["enabled"], false);

    let weekly = weekly_alarm_due(&a, &token, device, playlist, ring).await;
    let r = call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(weekly, "off", ring))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(enabled_of(&a, weekly).await, 1);
    assert_eq!(next_of(&a, weekly).await, Some(berlin(2026, 12, 29, 7, 0)));
}

#[tokio::test]
async fn an_unanswered_alarm_rings_once_more_five_minutes_later_and_is_then_missed() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let book = released_book(&a, "Kinder der Freiheit").await;
    let track = a.store.tracks_of(book).await.unwrap()[0].id;
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &token, device, playlist, ring).await;
    // An open sleep phase of Anna's since an hour before the ring.
    let phase = a
        .store
        .start_sleep_phase(anna, &SleepStartInput { device_id: device, book_id: book, track_id: track, position_ms: 0, at: ring - 3_600_000, client_key: None })
        .await
        .unwrap()
        .0
        .id;

    // First due: no answer, so one repeat, five minutes later.
    let first = a.store.process_due(ring, Some(anna)).await.unwrap();
    assert_eq!(first, vec![alarms::Due { alarm_id: alarm, action: "retry", next_fire_at: Some(ring + RETRY_MS) }]);
    assert_eq!(next_of(&a, alarm).await, Some(ring + RETRY_MS));
    assert_eq!(enabled_of(&a, alarm).await, 1);
    // Not due again before the repeat.
    assert!(a.store.process_due(ring + RETRY_MS - 1, Some(anna)).await.unwrap().is_empty());
    // The repeat is due and nobody answered: missed.
    let missed = a.store.process_due(ring + RETRY_MS, Some(anna)).await.unwrap();
    assert_eq!(missed, vec![alarms::Due { alarm_id: alarm, action: "missed", next_fire_at: None }]);
    let listed = call(&a, "GET", "/api/v1/alarms", &token, None).await;
    assert_eq!(listed.status, StatusCode::OK);
    assert_eq!(listed.json[0]["enabled"], false, "missed: switched off");
    assert!(listed.json[0]["next_fire_at"].is_null());
    assert_eq!(events_of(&a, alarm, "missed").await, 1);
    let marked: Option<i64> = raw(&a).await.query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT missed_alarm_id FROM sleep_phase WHERE id = {phase}"))).await.unwrap().unwrap().try_get_by_index(0).unwrap();
    assert_eq!(marked, Some(alarm), "the open phase names the missed alarm");
    // Nothing more happens afterwards.
    assert!(a.store.process_due(ring + 10 * RETRY_MS, Some(anna)).await.unwrap().is_empty());
}

#[tokio::test]
async fn a_ring_after_the_repeat_is_not_missed() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &token, device, playlist, ring).await;

    assert_eq!(a.store.process_due(ring, Some(anna)).await.unwrap().len(), 1);
    // The device rings late, within the repeat, and confirms.
    let r = call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(alarm, "ring", ring + 2 * 60_000))).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.json);
    assert_eq!(r.json["next_fire_at"], berlin(2026, 12, 29, 7, 0));
    assert!(a.store.process_due(ring + RETRY_MS, Some(anna)).await.unwrap().is_empty());
    assert_eq!(events_of(&a, alarm, "missed").await, 0);
    assert_eq!(enabled_of(&a, alarm).await, 1);
}

#[tokio::test]
async fn a_snoozed_alarm_that_is_not_answered_is_repeated_once_and_then_missed() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let (token, device) = pair(&a, anna, false, 1).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &token, device, playlist, ring).await;

    assert_eq!(call(&a, "POST", "/api/v1/alarm-events", &token, Some(event(alarm, "snooze", ring))).await.status, StatusCode::CREATED);
    let snoozed = ring + 540 * 1000;
    // The snoozed ring is not answered: its repeat, then the missed.
    let repeat = a.store.process_due(snoozed, Some(anna)).await.unwrap();
    assert_eq!(repeat, vec![alarms::Due { alarm_id: alarm, action: "retry", next_fire_at: Some(snoozed + RETRY_MS) }]);
    let missed = a.store.process_due(snoozed + RETRY_MS, Some(anna)).await.unwrap();
    assert_eq!(missed, vec![alarms::Due { alarm_id: alarm, action: "missed", next_fire_at: None }]);
    assert_eq!(enabled_of(&a, alarm).await, 0);
}

#[tokio::test]
async fn alarm_events_of_others_and_unknown_alarms_are_404_and_a_bad_kind_is_422() {
    let a = api().await;
    let anna = a.store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let ben = a.store.create_user(NewProfile::new("Ben", Role::Member)).await.unwrap();
    let (anna_token, anna_dev) = pair(&a, anna, false, 1).await;
    let (ben_token, _) = pair(&a, ben, false, 2).await;
    let playlist = a.store.create_playlist(anna, "Abend").await.unwrap();
    let ring = monday_ring();
    let alarm = weekly_alarm_due(&a, &anna_token, anna_dev, playlist, ring).await;

    let r = call(&a, "POST", "/api/v1/alarm-events", &ben_token, Some(event(alarm, "ring", ring))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(error_code(&r), "not_found");
    let r = call(&a, "POST", "/api/v1/alarm-events", &anna_token, Some(event(999_999, "ring", ring))).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = call(&a, "POST", "/api/v1/alarm-events", &anna_token, Some(event(alarm, "bogus", ring))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(error_code(&r), "invalid_kind");
    // A browser session has no device: it cannot report a ring.
    let browser = a.store.create_session(anna, Role::Member, None).await.unwrap();
    assert_eq!(call(&a, "POST", "/api/v1/alarm-events", &browser, Some(event(alarm, "ring", ring))).await.status, StatusCode::NOT_FOUND);
    // Nothing was written for the refused events.
    assert_eq!(events_of(&a, alarm, "ring").await, 0);
    assert_eq!(next_of(&a, alarm).await, Some(ring));
}
