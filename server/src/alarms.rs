// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Alarms (`docs/spec-sleep-and-alarm.md`, schema 0072 and 0073). An alarm belongs to one profile and to one device, and starts
//! one source: a playlist of the profile, an audiobook or an album the profile may see. The server works out `next_fire_at` (Unix ms)
//! from the time of day, the weekdays and the time zone of the device; the device plans the ringing itself. Every function takes the
//! profile that owns the alarm, so an alarm of somebody else is simply not found.
//!
//! Decisions (project owner, 2026-12-24/25): a device belongs to its profile (`device.user_id`); a shared device (`device.shared = 1`)
//! may carry the alarms of any profile that is signed in on it. Alarms are listed per profile, never per device.

use sea_orm::{ConnectionTrait, DbBackend, FromQueryResult, Statement, TransactionTrait, Value};
use serde::{Deserialize, Serialize};

use crate::store::{Store, VISIBLE, now_ms};

pub use psalm_alarm::{RETRY_MS, dst_warning, next_fire_after, next_fire_at, parse_time};

/// Longest name of an alarm, in characters.
pub const NAME_MAX: usize = 100;
/// Most alarms of one profile.
pub const PER_PROFILE_MAX: i64 = 50;
/// Snooze time in seconds: the default, and the bounds of the schema.
pub const SNOOZE_DEFAULT_S: i64 = 540;
pub const SNOOZE_MIN_S: i64 = 60;
pub const SNOOZE_MAX_S: i64 = 3600;
/// Longest fade-in in seconds.
pub const FADE_IN_MAX_S: i64 = 600;
/// The ways a sleep phase can end (`sleep_phase.end_reason`). `timer` is accepted as input and stored as sent; the server never writes it.
pub const END_REASONS: [&str; 6] = ["timer", "alarm", "user", "end_of_book", "exit", "cancel"];
/// The kinds of alarm event a device reports.
pub const EVENT_KINDS: [&str; 4] = ["ring", "snooze", "off", "missed"];

#[derive(Debug, thiserror::Error)]
pub enum AlarmError {
    #[error("no such alarm")]
    NotFound,
    /// A field is out of range; the code names it for the app.
    #[error("the alarm is invalid: {0}")]
    Invalid(&'static str),
    #[error("the source does not exist or the profile may not hear it")]
    UnknownSource,
    #[error("the device does not exist or the profile may not use it")]
    UnknownDevice,
    #[error("the time zone of the device is not a known IANA name")]
    InvalidTimeZone,
    #[error("a profile may have at most {PER_PROFILE_MAX} alarms")]
    TooMany,
    /// A write that does not fit the state (a second open sleep phase, a phase that has ended already).
    #[error("conflict: {0}")]
    Conflict(&'static str),
    #[error("database: {0}")]
    Db(String),
}

impl From<sea_orm::DbErr> for AlarmError {
    fn from(e: sea_orm::DbErr) -> Self {
        AlarmError::Db(e.to_string())
    }
}

type Result<T> = std::result::Result<T, AlarmError>;

/// What the app sends for an alarm (create and replace). Optional fields have the defaults of the schema.
#[derive(Debug, Clone, Deserialize)]
pub struct AlarmInput {
    pub name: String,
    pub device_id: i64,
    /// `HH:MM` in the local time of the device.
    pub time_of_day: String,
    /// `0` is a one-time alarm (it rings once, then is switched off); otherwise a bit mask `1..=127`, bit 0 Monday to bit 6 Sunday.
    #[serde(default)]
    pub weekdays: i64,
    /// `playlist`, `book` or `album`.
    pub source_kind: String,
    pub source_id: i64,
    #[serde(default)]
    pub fade_in_s: i64,
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default = "default_snooze")]
    pub snooze_s: i64,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_volume() -> f64 {
    1.0
}
fn default_snooze() -> i64 {
    SNOOZE_DEFAULT_S
}
fn default_enabled() -> bool {
    true
}

/// One alarm of a profile as the app sees it.
#[derive(Debug, Clone, Serialize, FromQueryResult)]
pub struct AlarmView {
    pub id: i64,
    pub name: String,
    pub device_id: i64,
    pub device_name: String,
    pub time_of_day: String,
    pub weekdays: i64,
    pub source_kind: String,
    pub source_id: i64,
    pub fade_in_s: i64,
    pub volume: f64,
    pub snooze_s: i64,
    /// 0 or 1, as stored.
    pub enabled: i64,
    pub next_fire_at: Option<i64>,
    pub updated_at: i64,
    /// The IANA zone of the device; not part of the JSON, the warning is worked out from it (`warning_of`).
    #[serde(skip)]
    pub time_zone: String,
}

/// The warning of an alarm as the API shows it (`null` when there is none), for the moment `now_ms`.
pub fn warning_of(a: &AlarmView, now_ms: i64) -> Option<&'static str> {
    let zone = jiff::tz::TimeZone::get(&a.time_zone).ok()?;
    let (hour, minute) = parse_time(&a.time_of_day)?;
    dst_warning(now_ms, &zone, hour, minute, a.weekdays)
}

/// Checks the fields that do not need the database. Returns the cleaned name and the time of day.
pub fn check(input: &AlarmInput) -> Result<(String, i8, i8)> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control) {
        return Err(AlarmError::Invalid("invalid_name"));
    }
    let (hour, minute) = parse_time(&input.time_of_day).ok_or(AlarmError::Invalid("invalid_time"))?;
    if !(0..=127).contains(&input.weekdays) {
        return Err(AlarmError::Invalid("invalid_weekdays"));
    }
    if !matches!(input.source_kind.as_str(), "playlist" | "book" | "album") {
        return Err(AlarmError::Invalid("invalid_source_kind"));
    }
    if !(0..=FADE_IN_MAX_S).contains(&input.fade_in_s) {
        return Err(AlarmError::Invalid("invalid_fade_in"));
    }
    if !(input.volume > 0.0 && input.volume <= 1.0) {
        return Err(AlarmError::Invalid("invalid_volume"));
    }
    if !(SNOOZE_MIN_S..=SNOOZE_MAX_S).contains(&input.snooze_s) {
        return Err(AlarmError::Invalid("invalid_snooze"));
    }
    Ok((name.to_owned(), hour, minute))
}

fn sql(text: impl Into<String>, values: impl IntoIterator<Item = Value>) -> Statement {
    Statement::from_sql_and_values(DbBackend::Sqlite, text, values)
}

/// Checks everything that needs the database for a write and works out `next_fire_at`. Runs inside the transaction of the write.
async fn prepare(txn: &impl ConnectionTrait, profile: i64, input: &AlarmInput) -> Result<(String, Option<i64>)> {
    let (name, hour, minute) = check(input)?;

    // The device must be the profile's, or a shared one (any profile signed in on it may set alarms there).
    let dev = txn
        .query_one_raw(sql(
            "SELECT time_zone FROM device WHERE id = ? AND revoked_at IS NULL AND (user_id = ? OR shared = 1)",
            [input.device_id.into(), profile.into()],
        ))
        .await?
        .ok_or(AlarmError::UnknownDevice)?;
    let zone_name: String = dev.try_get_by_index(0)?;
    let zone = jiff::tz::TimeZone::get(&zone_name).map_err(|_| AlarmError::InvalidTimeZone)?;

    // The source: a playlist of the profile; an audiobook or an album the profile may see now.
    let source_ok = match input.source_kind.as_str() {
        "playlist" => {
            txn.query_one_raw(sql("SELECT 1 FROM playlist WHERE id = ? AND profile_id = ?", [input.source_id.into(), profile.into()])).await?
        }
        kind => {
            let book_kind = if kind == "album" { "music" } else { "audiobook" };
            txn.query_one_raw(sql(
                format!("SELECT 1 FROM book b JOIN profile p ON p.id = ? WHERE b.id = ? AND b.kind = ? AND {VISIBLE}"),
                [profile.into(), input.source_id.into(), book_kind.into()],
            ))
            .await?
        }
    };
    if source_ok.is_none() {
        return Err(AlarmError::UnknownSource);
    }

    let next = if input.enabled {
        Some(next_fire_at(now_ms(), &zone, hour, minute, input.weekdays).ok_or(AlarmError::Invalid("invalid_time"))?)
    } else {
        None
    };
    Ok((name, next))
}

impl Store {
    /// The alarms of one profile, all devices, ordered by time of day.
    pub async fn alarms_of(&self, profile: i64) -> Result<Vec<AlarmView>> {
        let text = "SELECT a.id AS id, a.name AS name, a.device_id AS device_id, d.name AS device_name, a.time_of_day AS time_of_day, \
                    a.weekdays AS weekdays, a.source_kind AS source_kind, a.source_id AS source_id, a.fade_in_s AS fade_in_s, \
                    a.volume AS volume, a.snooze_s AS snooze_s, a.enabled AS enabled, a.next_fire_at AS next_fire_at, a.updated_at AS updated_at, \
                    d.time_zone AS time_zone FROM alarm a JOIN device d ON d.id = a.device_id WHERE a.profile_id = ? ORDER BY a.time_of_day, a.id";
        Ok(AlarmView::find_by_statement(sql(text, [profile.into()])).all(&self.db.reader).await?)
    }

    /// One alarm of the profile; `None` if it is not there or belongs to somebody else.
    pub async fn alarm_view(&self, id: i64, profile: i64) -> Result<Option<AlarmView>> {
        Ok(self.alarms_of(profile).await?.into_iter().find(|a| a.id == id))
    }

    /// Makes an alarm for the profile and returns its id.
    pub async fn create_alarm(&self, profile: i64, input: &AlarmInput) -> Result<i64> {
        let txn = self.db.writer.begin().await?;
        let n = txn
            .query_one_raw(sql("SELECT count(*) FROM alarm WHERE profile_id = ?", [profile.into()]))
            .await?
            .map(|r| r.try_get_by_index::<i64>(0))
            .transpose()?
            .unwrap_or(0);
        if n >= PER_PROFILE_MAX {
            return Err(AlarmError::TooMany);
        }
        let (name, next) = prepare(&txn, profile, input).await?;
        let res = txn
            .execute_raw(sql(
                "INSERT INTO alarm (profile_id, device_id, name, time_of_day, weekdays, source_kind, source_id, fade_in_s, volume, snooze_s, enabled, next_fire_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                [
                    profile.into(),
                    input.device_id.into(),
                    name.into(),
                    input.time_of_day.clone().into(),
                    input.weekdays.into(),
                    input.source_kind.clone().into(),
                    input.source_id.into(),
                    input.fade_in_s.into(),
                    input.volume.into(),
                    input.snooze_s.into(),
                    i64::from(input.enabled).into(),
                    next.into(),
                ],
            ))
            .await?;
        txn.commit().await?;
        Ok(res.last_insert_id() as i64)
    }

    /// Replaces the settings of an alarm of the profile. `NotFound` for an alarm of somebody else.
    pub async fn update_alarm(&self, id: i64, profile: i64, input: &AlarmInput) -> Result<()> {
        let txn = self.db.writer.begin().await?;
        let owned = txn.query_one_raw(sql("SELECT 1 FROM alarm WHERE id = ? AND profile_id = ?", [id.into(), profile.into()])).await?;
        if owned.is_none() {
            return Err(AlarmError::NotFound);
        }
        let (name, next) = prepare(&txn, profile, input).await?;
        txn.execute_raw(sql(
            "UPDATE alarm SET device_id = ?, name = ?, time_of_day = ?, weekdays = ?, source_kind = ?, source_id = ?, fade_in_s = ?, volume = ?, \
             snooze_s = ?, enabled = ?, next_fire_at = ? WHERE id = ? AND profile_id = ?",
            [
                input.device_id.into(),
                name.into(),
                input.time_of_day.clone().into(),
                input.weekdays.into(),
                input.source_kind.clone().into(),
                input.source_id.into(),
                input.fade_in_s.into(),
                input.volume.into(),
                input.snooze_s.into(),
                i64::from(input.enabled).into(),
                next.into(),
                id.into(),
                profile.into(),
            ],
        ))
        .await?;
        txn.commit().await?;
        Ok(())
    }

    /// Sets the time zone of a device of the profile and works out `next_fire_at` again for its enabled alarms, from their rule
    /// (time of day, weekdays, zone). Nothing is written if the zone is the one stored already. `NotFound` for a device of
    /// somebody else or a revoked one; `InvalidTimeZone` for a name jiff does not know (checked before anything is written).
    pub async fn set_device_time_zone(&self, device: i64, profile: i64, zone_name: &str) -> Result<String> {
        let zone = jiff::tz::TimeZone::get(zone_name).map_err(|_| AlarmError::InvalidTimeZone)?;
        let canonical = zone.iana_name().unwrap_or(zone_name).to_owned();

        let txn = self.db.writer.begin().await?;
        let row = txn
            .query_one_raw(sql(
                "SELECT time_zone FROM device WHERE id = ? AND user_id = ? AND revoked_at IS NULL",
                [device.into(), profile.into()],
            ))
            .await?
            .ok_or(AlarmError::NotFound)?;
        let stored: String = row.try_get_by_index(0)?;
        if stored == canonical {
            txn.commit().await?;
            return Ok(canonical);
        }

        txn.execute_raw(sql("UPDATE device SET time_zone = ? WHERE id = ?", [canonical.clone().into(), device.into()])).await?;
        let alarms = txn
            .query_all_raw(sql("SELECT id, time_of_day, weekdays FROM alarm WHERE device_id = ? AND enabled = 1", [device.into()]))
            .await?;
        let now = now_ms();
        for a in alarms {
            let id: i64 = a.try_get_by_index(0)?;
            let time_of_day: String = a.try_get_by_index(1)?;
            let weekdays: i64 = a.try_get_by_index(2)?;
            let (hour, minute) = parse_time(&time_of_day).ok_or(AlarmError::Invalid("invalid_time"))?;
            let next = next_fire_at(now, &zone, hour, minute, weekdays).ok_or(AlarmError::Invalid("invalid_time"))?;
            txn.execute_raw(sql("UPDATE alarm SET next_fire_at = ? WHERE id = ?", [next.into(), id.into()])).await?;
        }
        txn.commit().await?;
        Ok(canonical)
    }

    pub async fn delete_alarm(&self, id: i64, profile: i64) -> Result<()> {
        let res = self.db.writer.execute_raw(sql("DELETE FROM alarm WHERE id = ? AND profile_id = ?", [id.into(), profile.into()])).await?;
        if res.rows_affected() == 0 {
            return Err(AlarmError::NotFound);
        }
        Ok(())
    }
}

// ---- sleep phases (docs/spec-sleep-and-alarm.md, decisions E1 and E2) ----

/// A sleep phase as the API shows it. `end_*` are `None` while it is open.
#[derive(Debug, Clone, Serialize, FromQueryResult)]
pub struct SleepPhaseView {
    pub id: i64,
    pub device_id: i64,
    pub book_id: i64,
    pub start_track_id: i64,
    pub start_position_ms: i64,
    pub start_at: i64,
    pub end_track_id: Option<i64>,
    pub end_position_ms: Option<i64>,
    pub end_at: Option<i64>,
    pub end_reason: Option<String>,
    pub missed_alarm_id: Option<i64>,
}

const PHASE_SELECT: &str = "SELECT id, device_id, book_id, start_track_id, start_position_ms, start_at, end_track_id, end_position_ms, end_at, \
                            end_reason, missed_alarm_id FROM sleep_phase";

/// What the device sends to start a sleep phase. `at` is Unix ms on the device; `client_key` is set for a phase written offline.
#[derive(Debug, Clone, Deserialize)]
pub struct SleepStartInput {
    pub device_id: i64,
    pub book_id: i64,
    pub track_id: i64,
    pub position_ms: i64,
    pub at: i64,
    #[serde(default)]
    pub client_key: Option<String>,
}

/// What the device sends to end a sleep phase.
#[derive(Debug, Clone, Deserialize)]
pub struct SleepEndInput {
    pub end_track_id: i64,
    pub end_position_ms: i64,
    pub end_at: i64,
    pub end_reason: String,
}

/// What `process_due` did to one alarm: `retry` (it rings again at `next_fire_at`) or `missed` (it is switched off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Due {
    pub alarm_id: i64,
    pub action: &'static str,
    pub next_fire_at: Option<i64>,
}

/// Is the pending instant `p` a repeat (rather than a first ring)? A first ring is a rule instant, or the ring after a snooze, which the
/// server writes as `snooze + snooze_ms` (`snooze` is the time of the last snooze, if the last event was one). Every other pending
/// instant is a repeat: the server only writes one after a ring that nobody answered.
fn is_retry(p: i64, snooze: Option<i64>, snooze_ms: i64, is_rule: impl Fn(i64) -> bool) -> bool {
    if is_rule(p) {
        return false;
    }
    !snooze.is_some_and(|s| p == s + snooze_ms)
}

impl Store {
    /// Starts a sleep phase of the profile on `input.device_id` (the caller has checked that it is the session's device). Returns the
    /// phase and `true` if it was made now. A start with a `client_key` the device has used before gives the old phase back (`false`).
    /// `Conflict("already_open")` while the profile has an open phase for this book.
    pub async fn start_sleep_phase(&self, profile: i64, input: &SleepStartInput) -> Result<(SleepPhaseView, bool)> {
        if input.position_ms < 0 {
            return Err(AlarmError::Invalid("invalid_position"));
        }
        if input.at < 1 {
            return Err(AlarmError::Invalid("invalid_at"));
        }
        if let Some(key) = &input.client_key {
            if key.trim().is_empty() || key.chars().count() > 100 {
                return Err(AlarmError::Invalid("invalid_client_key"));
            }
        }
        let txn = self.db.writer.begin().await?;
        if let Some(key) = &input.client_key {
            let found = SleepPhaseView::find_by_statement(sql(
                format!("{PHASE_SELECT} WHERE device_id = ? AND client_key = ?"),
                [input.device_id.into(), key.clone().into()],
            ))
            .one(&txn)
            .await?;
            if let Some(view) = found {
                txn.commit().await?;
                return Ok((view, false));
            }
        }
        if txn
            .query_one_raw(sql("SELECT 1 FROM track WHERE id = ? AND book_id = ?", [input.track_id.into(), input.book_id.into()]))
            .await?
            .is_none()
        {
            return Err(AlarmError::Invalid("invalid_track"));
        }
        if txn
            .query_one_raw(sql(
                "SELECT 1 FROM sleep_phase WHERE profile_id = ? AND book_id = ? AND end_at IS NULL",
                [profile.into(), input.book_id.into()],
            ))
            .await?
            .is_some()
        {
            return Err(AlarmError::Conflict("already_open"));
        }
        let res = txn
            .execute_raw(sql(
                "INSERT INTO sleep_phase (profile_id, device_id, book_id, start_track_id, start_position_ms, start_at, client_key) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
                [
                    profile.into(),
                    input.device_id.into(),
                    input.book_id.into(),
                    input.track_id.into(),
                    input.position_ms.into(),
                    input.at.into(),
                    input.client_key.clone().into(),
                ],
            ))
            .await?;
        let id = res.last_insert_id() as i64;
        let view = SleepPhaseView::find_by_statement(sql(format!("{PHASE_SELECT} WHERE id = ?"), [id.into()]))
            .one(&txn)
            .await?
            .ok_or(AlarmError::NotFound)?;
        txn.commit().await?;
        Ok((view, true))
    }

    /// Ends a sleep phase that the profile started on `device`. `NotFound` for another profile's or device's phase; `Conflict("already_ended")`
    /// if it has an end already. The server does not decide the end itself; it takes what the device reports.
    pub async fn end_sleep_phase(&self, id: i64, profile: i64, device: i64, input: &SleepEndInput) -> Result<SleepPhaseView> {
        if !END_REASONS.contains(&input.end_reason.as_str()) {
            return Err(AlarmError::Invalid("invalid_end_reason"));
        }
        if input.end_position_ms < 0 {
            return Err(AlarmError::Invalid("invalid_position"));
        }
        let txn = self.db.writer.begin().await?;
        let row = txn
            .query_one_raw(sql(
                "SELECT book_id, start_at, end_at FROM sleep_phase WHERE id = ? AND profile_id = ? AND device_id = ?",
                [id.into(), profile.into(), device.into()],
            ))
            .await?
            .ok_or(AlarmError::NotFound)?;
        let book: i64 = row.try_get_by_index(0)?;
        let start_at: i64 = row.try_get_by_index(1)?;
        let ended: Option<i64> = row.try_get_by_index(2)?;
        if ended.is_some() {
            return Err(AlarmError::Conflict("already_ended"));
        }
        if input.end_at < start_at {
            return Err(AlarmError::Invalid("invalid_end_at"));
        }
        if txn
            .query_one_raw(sql("SELECT 1 FROM track WHERE id = ? AND book_id = ?", [input.end_track_id.into(), book.into()]))
            .await?
            .is_none()
        {
            return Err(AlarmError::Invalid("invalid_track"));
        }
        let res = txn
            .execute_raw(sql(
                "UPDATE sleep_phase SET end_track_id = ?, end_position_ms = ?, end_at = ?, end_reason = ? WHERE id = ? AND end_at IS NULL",
                [input.end_track_id.into(), input.end_position_ms.into(), input.end_at.into(), input.end_reason.clone().into(), id.into()],
            ))
            .await?;
        if res.rows_affected() == 0 {
            return Err(AlarmError::Conflict("already_ended"));
        }
        let view = SleepPhaseView::find_by_statement(sql(format!("{PHASE_SELECT} WHERE id = ?"), [id.into()]))
            .one(&txn)
            .await?
            .ok_or(AlarmError::NotFound)?;
        txn.commit().await?;
        Ok(view)
    }

    /// True if a sleep phase of the profile for this book was open at `at` (Unix ms): from its start up to its end, or still open.
    /// A position report sent for such a time does not count as a play (`PUT /api/v1/progress`).
    pub async fn asleep_at(&self, profile: i64, book: i64, at: i64) -> Result<bool> {
        let row = self
            .db
            .reader
            .query_one_raw(sql(
                "SELECT 1 FROM sleep_phase WHERE profile_id = ? AND book_id = ? AND start_at <= ? AND (end_at IS NULL OR ? < end_at)",
                [profile.into(), book.into(), at.into(), at.into()],
            ))
            .await?;
        Ok(row.is_some())
    }

    /// Writes one alarm event of the profile's alarm, reported by `device` (the session's device), and moves the alarm on:
    /// `ring` confirms the ring (a weekly alarm gets its next ring, a one-time alarm none); `snooze` rings again at `at + snooze_s`;
    /// `off` ends the alarm (a one-time alarm is switched off, a weekly one gets its next ring); `missed` is only written.
    /// The alarm's schedule changes only while it is enabled. `NotFound` for another profile's or an unknown alarm.
    pub async fn record_alarm_event(&self, profile: i64, device: i64, alarm: i64, kind: &str, at: i64) -> Result<()> {
        if !EVENT_KINDS.contains(&kind) {
            return Err(AlarmError::Invalid("invalid_kind"));
        }
        if at < 1 {
            return Err(AlarmError::Invalid("invalid_at"));
        }
        let txn = self.db.writer.begin().await?;
        let row = txn
            .query_one_raw(sql(
                "SELECT a.time_of_day, a.weekdays, a.snooze_s, a.enabled, a.next_fire_at, d.time_zone FROM alarm a \
                 JOIN device d ON d.id = a.device_id WHERE a.id = ? AND a.profile_id = ?",
                [alarm.into(), profile.into()],
            ))
            .await?
            .ok_or(AlarmError::NotFound)?;
        let time_of_day: String = row.try_get_by_index(0)?;
        let weekdays: i64 = row.try_get_by_index(1)?;
        let snooze_s: i64 = row.try_get_by_index(2)?;
        let enabled: i64 = row.try_get_by_index(3)?;
        let next: Option<i64> = row.try_get_by_index(4)?;
        let zone_name: String = row.try_get_by_index(5)?;
        txn.execute_raw(sql(
            "INSERT INTO alarm_event (alarm_id, device_id, kind, at) VALUES (?, ?, ?, ?)",
            [alarm.into(), device.into(), kind.into(), at.into()],
        ))
        .await?;

        if enabled == 1 {
            let (hour, minute) = parse_time(&time_of_day).ok_or(AlarmError::Invalid("invalid_time"))?;
            let zone = jiff::tz::TimeZone::get(&zone_name).map_err(|_| AlarmError::InvalidTimeZone)?;
            let set_next = |value: Option<i64>| sql("UPDATE alarm SET next_fire_at = ? WHERE id = ?", [value.into(), alarm.into()]);
            match kind {
                "ring" => {
                    // The base is the later of the report and the planned ring, so a device that rings a little early does not get the same ring again.
                    let base = next.map_or(at, |n| n.max(at));
                    let following = if weekdays == 0 { None } else { next_fire_after(base, &zone, hour, minute, weekdays) };
                    txn.execute_raw(set_next(following)).await?;
                }
                "snooze" => {
                    txn.execute_raw(set_next(Some(at.saturating_add(snooze_s.saturating_mul(1000))))).await?;
                }
                "off" if weekdays == 0 => {
                    txn.execute_raw(sql("UPDATE alarm SET enabled = 0, next_fire_at = NULL WHERE id = ?", [alarm.into()])).await?;
                }
                "off" => {
                    let following = next_fire_after(at, &zone, hour, minute, weekdays);
                    txn.execute_raw(set_next(following)).await?;
                }
                _ => {}
            }
        }
        txn.commit().await?;
        Ok(())
    }

    /// Finds the enabled alarms that are due at `now` (`next_fire_at <= now`) and not answered, and plans their repeat, once
    /// (decision 2026-12-25). Each call moves an alarm one step at most; the next call sees the repeat. A first unanswered ring gets `next_fire_at` = due + `RETRY_MS` (`retry`). A repeat that is unanswered
    /// too makes the alarm `missed`: a `missed` event is written, the alarm is switched off, and the open sleep phase of the profile
    /// gets `missed_alarm_id`. `profile` limits the check to one profile. Nothing runs in the background; the caller decides when.
    pub async fn process_due(&self, now: i64, profile: Option<i64>) -> Result<Vec<Due>> {
        let mut text = "SELECT a.id, a.profile_id, a.device_id, a.time_of_day, a.weekdays, a.snooze_s, a.next_fire_at, d.time_zone FROM alarm a \
                        JOIN device d ON d.id = a.device_id WHERE a.enabled = 1 AND a.next_fire_at IS NOT NULL AND a.next_fire_at <= ?"
            .to_owned();
        let mut values: Vec<Value> = vec![now.into()];
        if let Some(p) = profile {
            text.push_str(" AND a.profile_id = ?");
            values.push(p.into());
        }
        text.push_str(" ORDER BY a.id");

        let txn = self.db.writer.begin().await?;
        let rows = txn.query_all_raw(sql(text, values)).await?;
        let mut out = Vec::new();
        for r in rows {
            let alarm_id: i64 = r.try_get_by_index(0)?;
            let owner: i64 = r.try_get_by_index(1)?;
            let device: i64 = r.try_get_by_index(2)?;
            let time_of_day: String = r.try_get_by_index(3)?;
            let weekdays: i64 = r.try_get_by_index(4)?;
            let snooze_s: i64 = r.try_get_by_index(5)?;
            let first: Option<i64> = r.try_get_by_index(6)?;
            let zone_name: String = r.try_get_by_index(7)?;
            let (hour, minute) = parse_time(&time_of_day).ok_or(AlarmError::Invalid("invalid_time"))?;
            let zone = jiff::tz::TimeZone::get(&zone_name).map_err(|_| AlarmError::InvalidTimeZone)?;
            let is_rule = |t: i64| next_fire_at(t, &zone, hour, minute, weekdays) == Some(t);

            // One step per alarm and call: a repeat, or the switch-off after an unanswered repeat.
            if let Some(p) = first.filter(|p| *p <= now) {
                // The last event tells whether the alarm is on a snooze.
                let last = txn
                    .query_one_raw(sql("SELECT kind, at FROM alarm_event WHERE alarm_id = ? ORDER BY at DESC, id DESC LIMIT 1", [alarm_id.into()]))
                    .await?;
                let snooze = match last {
                    Some(l) if l.try_get_by_index::<String>(0)? == "snooze" => Some(l.try_get_by_index::<i64>(1)?),
                    _ => None,
                };
                if is_retry(p, snooze, snooze_s.saturating_mul(1000), &is_rule) {
                    txn.execute_raw(sql(
                        "INSERT INTO alarm_event (alarm_id, device_id, kind, at) VALUES (?, ?, 'missed', ?)",
                        [alarm_id.into(), device.into(), now.into()],
                    ))
                    .await?;
                    txn.execute_raw(sql("UPDATE alarm SET enabled = 0, next_fire_at = NULL WHERE id = ?", [alarm_id.into()])).await?;
                    txn.execute_raw(sql(
                        "UPDATE sleep_phase SET missed_alarm_id = ? WHERE id = \
                         (SELECT id FROM sleep_phase WHERE profile_id = ? AND end_at IS NULL ORDER BY start_at DESC, id DESC LIMIT 1)",
                        [alarm_id.into(), owner.into()],
                    ))
                    .await?;
                    out.push(Due { alarm_id, action: "missed", next_fire_at: None });
                } else {
                    let again = p.saturating_add(RETRY_MS);
                    txn.execute_raw(sql("UPDATE alarm SET next_fire_at = ? WHERE id = ?", [again.into(), alarm_id.into()])).await?;
                    out.push(Due { alarm_id, action: "retry", next_fire_at: Some(again) });
                }
            }
        }
        txn.commit().await?;
        Ok(out)
    }
}
