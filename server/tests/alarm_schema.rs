// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Schema 0073 (`docs/spec-sleep-and-alarm.md`): the migration runs up on top of 0072, and its constraints refuse bad rows.

mod common;

use common::{book, open};
use david_server::{NewDevice, NewProfile, Role, Store};
use sea_orm::{ConnectionTrait, Database, DatabaseConnection, DbBackend, Statement};

async fn raw(dir: &tempfile::TempDir) -> DatabaseConnection {
    Database::connect(format!("sqlite://{}?mode=rw", dir.path().join("david.db").display())).await.unwrap()
}

fn key(n: u8) -> String {
    let letters = b"AEIMQUYcgkosw048";
    format!("{}{}=", "B".repeat(42), letters[n as usize % letters.len()] as char)
}

/// One profile, one device of that profile, and the id of each.
async fn profile_and_device(store: &Store) -> (i64, i64) {
    let anna = store.create_user(NewProfile::new("Anna", Role::Member)).await.unwrap();
    let device = store
        .add_device(NewDevice { user_id: anna, name: "Handy".into(), wg_pubkey: key(1), tunnel_ip: "10.8.0.2".into(), shared: false, created_by: None })
        .await
        .unwrap();
    (anna, device)
}

async fn exec(db: &DatabaseConnection, sql: &str) -> Result<sea_orm::ExecResult, sea_orm::DbErr> {
    db.execute_raw(Statement::from_string(DbBackend::Sqlite, sql)).await
}

async fn scalar(db: &DatabaseConnection, sql: &str) -> i64 {
    let row = db.query_one_raw(Statement::from_string(DbBackend::Sqlite, sql)).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

#[tokio::test]
async fn migration_0073_runs_up_and_sets_the_new_columns() {
    let (dir, store) = open().await;
    let (_anna, device) = profile_and_device(&store).await;
    let db = raw(&dir).await;

    // user_version counts the entries of MIGRATIONS, not the file numbers: there is no 0049, so 0073 is entry 72.
    assert_eq!(scalar(&db, "PRAGMA user_version").await, 72);
    let tz: String = db
        .query_one_raw(Statement::from_string(DbBackend::Sqlite, format!("SELECT time_zone FROM device WHERE id = {device}")))
        .await
        .unwrap()
        .unwrap()
        .try_get_by_index(0)
        .unwrap();
    assert_eq!(tz, "Europe/Berlin");
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM pragma_table_info('sleep_phase') WHERE name = 'client_key'").await, 1);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'alarm_event'").await, 1);
}

#[tokio::test]
async fn alarm_snooze_outside_60_to_3600_is_refused() {
    let (dir, store) = open().await;
    let (anna, device) = profile_and_device(&store).await;
    store.import_books(vec![book("Ken Follett", "Kinder der Freiheit", &[1])]).await.unwrap();
    let db = raw(&dir).await;
    let insert = |snooze: i64| {
        format!(
            "INSERT INTO alarm (profile_id, device_id, name, time_of_day, source_kind, source_id, snooze_s) \
             VALUES ({anna}, {device}, 'Morgen', '07:00', 'playlist', 1, {snooze})"
        )
    };
    assert!(exec(&db, &insert(59)).await.is_err(), "59 s must be refused");
    assert!(exec(&db, &insert(3601)).await.is_err(), "3601 s must be refused");
    assert!(exec(&db, &insert(60)).await.is_ok(), "60 s is the lower bound");
    assert!(exec(&db, &insert(3600)).await.is_ok(), "3600 s is the upper bound");
}

#[tokio::test]
async fn sleep_phase_end_before_start_is_refused_and_client_key_is_unique() {
    let (dir, store) = open().await;
    let (anna, device) = profile_and_device(&store).await;
    store.import_books(vec![book("Ken Follett", "Kinder der Freiheit", &[1])]).await.unwrap();
    let b = store.find_book("Ken Follett/Kinder der Freiheit").await.unwrap().unwrap();
    let track = store.tracks_of(b.id).await.unwrap()[0].id;
    let db = raw(&dir).await;
    let phase = |start: i64, end: i64, key: &str| {
        format!(
            "INSERT INTO sleep_phase (profile_id, device_id, book_id, start_track_id, start_position_ms, start_at, end_at, end_reason, client_key) \
             VALUES ({anna}, {device}, {}, {track}, 0, {start}, {end}, 'user', '{key}')",
            b.id
        )
    };
    assert!(exec(&db, &phase(1_000, 500, "a")).await.is_err(), "end_at before start_at must be refused");
    assert!(exec(&db, &phase(1_000, 2_000, "k1")).await.is_ok());
    assert!(exec(&db, &phase(3_000, 4_000, "k1")).await.is_err(), "same client_key on the same device must be refused");
    assert!(exec(&db, &phase(3_000, 4_000, "k2")).await.is_ok(), "another key is fine");
}
