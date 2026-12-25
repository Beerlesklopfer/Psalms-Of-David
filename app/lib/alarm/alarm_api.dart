// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:convert';

import '../server/api_client.dart' show ApiClient, ApiException;
import 'alarm_model.dart';

/// The kinds of an alarm event the device reports (`POST /api/v1/alarm-events`).
abstract final class AlarmEventKind {
  static const ring = 'ring';
  static const snooze = 'snooze';
  static const off = 'off';
  static const missed = 'missed';
}

/// The alarm calls of `docs/spec-sleep-and-alarm.md` and `server/src/api_alarms.rs`, over the same client and sign-in as the rest of the app
/// (`ApiClient.sendRaw` adds the bearer token). Errors come back as [ApiException] with the server's code (`invalid_time`, `not_found`, ...).
///
/// The server sends no `ETag` for the alarm calls, so there is no conditional request here; each list is read in full.
class AlarmApi {
  AlarmApi(this.client);

  final ApiClient client;

  /// The alarms of the signed-in profile, on all devices (`GET /api/v1/alarms`). This call also lets the server plan repeats of
  /// unanswered alarms.
  Future<List<Alarm>> list() async {
    final j = await _json('GET', '/api/v1/alarms');
    if (j is! List) throw FormatException('alarms: not a list');
    return [for (final e in j) Alarm.fromJson(Map<String, Object?>.from(e as Map))];
  }

  /// Creates an alarm (`POST /api/v1/alarms`, `201`). Returns it as the server stored it, with `id` and `next_fire_at`.
  Future<Alarm> create(Alarm alarm) async {
    final j = await _json('POST', '/api/v1/alarms', body: _input(alarm));
    return Alarm.fromJson(Map<String, Object?>.from(j as Map));
  }

  /// Changes an alarm (`PUT /api/v1/alarms/{id}`). [Alarm.id] must be set. Returns the alarm as now stored.
  Future<Alarm> update(Alarm alarm) async {
    final id = alarm.id;
    if (id == null) throw ArgumentError('update needs the server id of the alarm');
    final j = await _json('PUT', '/api/v1/alarms/$id', body: _input(alarm));
    return Alarm.fromJson(Map<String, Object?>.from(j as Map));
  }

  /// Deletes an alarm (`DELETE /api/v1/alarms/{id}`, `204`).
  Future<void> delete(int id) => _json('DELETE', '/api/v1/alarms/$id');

  /// Tells the server the time zone of this device, an IANA name such as `Europe/Berlin`
  /// (`PUT /api/v1/devices/{id}/time-zone`). The server recomputes the rings of the device's alarms if the zone changed.
  /// Returns the zone the server stored.
  Future<String> setTimeZone(int deviceId, String timeZone) async {
    final j = await _json('PUT', '/api/v1/devices/$deviceId/time-zone', body: {'time_zone': timeZone});
    final zone = (j as Map)['time_zone'];
    if (zone is! String) throw FormatException('time zone: no answer');
    return zone;
  }

  /// Reports what happened to an alarm: [AlarmEventKind] `ring`, `snooze`, `off` or `missed`, at [at] (Unix ms on the device).
  /// Returns the alarm after the event (`POST /api/v1/alarm-events`, `201`).
  Future<Alarm> sendEvent({required int alarmId, required String kind, required int at}) async {
    final j = await _json('POST', '/api/v1/alarm-events', body: {'alarm_id': alarmId, 'kind': kind, 'at': at});
    return Alarm.fromJson(Map<String, Object?>.from(j as Map));
  }

  /// The body of a create or change: the server's input fields only (no `id`, `next_fire_at`, `warning`).
  static Map<String, Object?> _input(Alarm a) => a.toJson()
    ..remove('id')
    ..remove('next_fire_at')
    ..remove('warning');

  Future<Object?> _json(String method, String path, {Object? body}) async {
    final res = await client.sendRaw(method, path, body: body);
    final text = await utf8.decodeStream(res);
    if (res.statusCode >= 400) throw _error(res.statusCode, text);
    return text.isEmpty ? null : jsonDecode(text);
  }

  static ApiException _error(int status, String text) {
    var code = 'error';
    Map<String, dynamic>? body;
    try {
      final j = jsonDecode(text);
      if (j is Map<String, dynamic>) {
        body = j;
        code = j['error'] as String? ?? code;
      }
    } on FormatException {
      // not JSON: keep the generic code
    }
    return ApiException(status, code, body);
  }
}
