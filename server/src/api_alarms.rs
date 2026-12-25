// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
//! Alarms for the apps, under `/api/v1` (`docs/spec-sleep-and-alarm.md`); the pattern is `docs/spec-playlists.md`.
//!
//! | Request | Answer |
//! |---|---|
//! | `GET /alarms` | the alarms of the profile, all devices; a list |
//! | `POST /alarms` `{name, device_id, time_of_day, weekdays?, source_kind, source_id, fade_in_s?, volume?, snooze_s?, enabled?}` | `201` with the alarm |
//! | `PUT /alarms/{id}` (same body) | `200` with the alarm; `404 not_found` for an alarm of somebody else |
//! | `DELETE /alarms/{id}` | `204`; `404 not_found` for an alarm of somebody else |
//!
//! Errors are `422` with a code: `invalid_name`, `invalid_time`, `invalid_weekdays`, `invalid_source_kind`, `invalid_fade_in`,
//! `invalid_volume`, `invalid_snooze`, `unknown_device`, `unknown_source`, `invalid_time_zone`, `too_many_alarms`.
//!
//! | Request | Answer |
//! |---|---|
//! | `POST /alarm-events` `{alarm_id, kind, at}` (`kind` ring, snooze, off, missed; the device of the session) | `201` with the alarm after the event; `404` for an alarm of another profile or an unknown one |
//! | `POST /sleep-phases` `{device_id, book_id, track_id, position_ms, at, client_key?}` | `201` with the phase; `200` with the old phase if the device sent this `client_key` before; `409 already_open` if the profile has an open phase for this book |
//! | `PUT /sleep-phases/{id}` `{end_track_id, end_position_ms, end_at, end_reason}` | `200` with the phase; `404` for another profile's or device's phase; `409 already_ended` |
//!
//! Sleep phases and alarm events are described in `docs/spec-sleep-and-alarm.md`. `GET /alarms` first plans the repeats of unanswered
//! alarms that are due (`Store::process_due`); there is no background task.
//!
//! | `PUT /devices/{id}/time-zone` `{time_zone}` (IANA name) | `200` `{id, time_zone}`; the alarms of the device are worked out again if the zone changed. Only the device of the session: any other `id` (another's, revoked, or none) is `404 not_found`; an unknown name is `422 invalid_time_zone` |

use axum::Json;
use axum::Router;
use axum::extract::{Path as UrlPath, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::alarms::{self, AlarmError, AlarmInput, AlarmView, SleepEndInput, SleepStartInput};
use crate::api::{ApiError, ApiResult, ApiState, Device, local_time};
use crate::store::{Access, now_ms};

pub fn routes() -> Router<ApiState> {
    Router::new()
        .route("/api/v1/alarms", get(list).post(create))
        .route("/api/v1/alarms/{id}", put(replace).delete(remove))
        .route("/api/v1/alarm-events", post(alarm_event))
        .route("/api/v1/sleep-phases", post(start_phase))
        .route("/api/v1/sleep-phases/{id}", put(end_phase))
        .route("/api/v1/devices/{id}/time-zone", put(set_time_zone))
}

#[derive(Deserialize)]
pub struct AlarmEventRequest {
    pub alarm_id: i64,
    /// `ring`, `snooze`, `off` or `missed`.
    pub kind: String,
    /// When it happened (Unix ms on the device).
    pub at: i64,
}

#[derive(Deserialize)]
pub struct TimeZoneRequest {
    /// IANA name, e.g. `Europe/Berlin`, as `TimeZone.getDefault().id` on Android or `TimeZone.current.identifier` on iOS sends it.
    pub time_zone: String,
}

/// The device's own time zone. The device is the one the session was paired with; the id in the path must match it.
async fn set_time_zone(State(s): State<ApiState>, d: Device, UrlPath(id): UrlPath<i64>, Json(req): Json<TimeZoneRequest>) -> ApiResult<Json<Value>> {
    if d.device_id != Some(id) {
        return Err(AlarmError::NotFound.into());
    }
    let zone = s.store.set_device_time_zone(id, d.user_id, req.time_zone.trim()).await?;
    Ok(Json(json!({ "id": id, "time_zone": zone })))
}

impl From<AlarmError> for ApiError {
    fn from(e: AlarmError) -> Self {
        let (status, code) = match e {
            AlarmError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            AlarmError::Invalid(code) => (StatusCode::UNPROCESSABLE_ENTITY, code),
            AlarmError::UnknownSource => (StatusCode::UNPROCESSABLE_ENTITY, "unknown_source"),
            AlarmError::UnknownDevice => (StatusCode::UNPROCESSABLE_ENTITY, "unknown_device"),
            AlarmError::InvalidTimeZone => (StatusCode::UNPROCESSABLE_ENTITY, "invalid_time_zone"),
            AlarmError::TooMany => (StatusCode::UNPROCESSABLE_ENTITY, "too_many_alarms"),
            AlarmError::Conflict(code) => (StatusCode::CONFLICT, code),
            AlarmError::Db(message) => {
                tracing::error!(error = %message, "alarm request failed");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        ApiError(status, code)
    }
}

/// The JSON of one alarm. `warning` is `null` or `"dst_overlap"` (the rule falls twice on a day of a daylight-saving switch).
pub fn alarm_json(a: &AlarmView) -> Value {
    json!({
        "id": a.id,
        "name": a.name,
        "device_id": a.device_id,
        "device_name": a.device_name,
        "time_of_day": a.time_of_day,
        "weekdays": a.weekdays,
        "source_kind": a.source_kind,
        "source_id": a.source_id,
        "fade_in_s": a.fade_in_s,
        "volume": a.volume,
        "snooze_s": a.snooze_s,
        "enabled": a.enabled != 0,
        "next_fire_at": a.next_fire_at,
        "updated_at": a.updated_at,
        "warning": alarms::warning_of(a, now_ms()),
    })
}

async fn one(s: &ApiState, d: &Device, id: i64) -> ApiResult<Json<Value>> {
    let a = s.store.alarm_view(id, d.user_id).await?.ok_or(AlarmError::NotFound)?;
    Ok(Json(alarm_json(&a)))
}

/// Records what the device reported about one of its profile's alarms (`ring`, `snooze`, `off`, `missed`). The answer is the alarm as it is now.
async fn alarm_event(State(s): State<ApiState>, d: Device, Json(req): Json<AlarmEventRequest>) -> ApiResult<(StatusCode, Json<Value>)> {
    let device = d.device_id.ok_or(ApiError(StatusCode::NOT_FOUND, "not_found"))?;
    s.store.record_alarm_event(d.user_id, device, req.alarm_id, &req.kind, req.at).await?;
    let a = s.store.alarm_view(req.alarm_id, d.user_id).await?.ok_or(AlarmError::NotFound)?;
    Ok((StatusCode::CREATED, Json(alarm_json(&a))))
}

/// Starts a sleep phase on the session's device. The device must be the one of the session (any other id is `404`).
async fn start_phase(State(s): State<ApiState>, d: Device, Json(req): Json<SleepStartInput>) -> ApiResult<(StatusCode, Json<Value>)> {
    if d.device_id != Some(req.device_id) {
        return Err(ApiError(StatusCode::NOT_FOUND, "not_found"));
    }
    // Same visibility rule as the progress report: a book the profile may not hear now is not found.
    let (weekday, minute) = local_time(&s.store).await;
    if s.store.access(d.user_id, req.book_id, weekday, minute).await? == Access::NotVisible {
        return Err(ApiError(StatusCode::NOT_FOUND, "not_found"));
    }
    let (phase, created) = s.store.start_sleep_phase(d.user_id, &req).await?;
    let status = if created { StatusCode::CREATED } else { StatusCode::OK };
    Ok((status, Json(json!(phase))))
}

/// Ends a sleep phase of the profile that was started on the session's device.
async fn end_phase(State(s): State<ApiState>, d: Device, UrlPath(id): UrlPath<i64>, Json(req): Json<SleepEndInput>) -> ApiResult<Json<Value>> {
    let device = d.device_id.ok_or(ApiError(StatusCode::NOT_FOUND, "not_found"))?;
    let phase = s.store.end_sleep_phase(id, d.user_id, device, &req).await?;
    Ok(Json(json!(phase)))
}

async fn list(State(s): State<ApiState>, d: Device) -> ApiResult<Json<Value>> {
    s.store.process_due(now_ms(), Some(d.user_id)).await?;
    let alarms: Vec<Value> = s.store.alarms_of(d.user_id).await?.iter().map(alarm_json).collect();
    Ok(Json(Value::Array(alarms)))
}

async fn create(State(s): State<ApiState>, d: Device, Json(input): Json<AlarmInput>) -> ApiResult<(StatusCode, Json<Value>)> {
    let id = s.store.create_alarm(d.user_id, &input).await?;
    let a = s.store.alarm_view(id, d.user_id).await?.ok_or(AlarmError::NotFound)?;
    Ok((StatusCode::CREATED, Json(alarm_json(&a))))
}

async fn replace(State(s): State<ApiState>, d: Device, UrlPath(id): UrlPath<i64>, Json(input): Json<AlarmInput>) -> ApiResult<Json<Value>> {
    s.store.update_alarm(id, d.user_id, &input).await?;
    one(&s, &d, id).await
}

async fn remove(State(s): State<ApiState>, d: Device, UrlPath(id): UrlPath<i64>) -> ApiResult<StatusCode> {
    s.store.delete_alarm(id, d.user_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
