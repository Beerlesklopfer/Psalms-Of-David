// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';

import '../player/state_machine.dart';
import '../server/api_client.dart' show ApiClient, ApiException;
import 'alarm_sync.dart';

/// The calls for sleep phases (`docs/spec-sleep-and-alarm.md`, `server/src/api_alarms.rs`). An interface, so that the queue can be tested without a network.
abstract class SleepPhaseApi {
  /// `POST /api/v1/sleep-phases`. Returns the id the server gave the phase. Sending the same [clientKey] again gives the same phase.
  Future<int> start({
    required int deviceId,
    required int bookId,
    required int trackId,
    required int positionMs,
    required int at,
    required String clientKey,
  });

  /// `PUT /api/v1/sleep-phases/{id}`.
  Future<void> end(int id, {required int trackId, required int positionMs, required int at, required String reason});
}

/// The server behind [SleepPhaseApi], over the same client and sign-in as the rest of the app (`ApiClient.sendRaw` adds the bearer token).
class ServerSleepPhaseApi implements SleepPhaseApi {
  ServerSleepPhaseApi(this.client);

  final ApiClient client;

  @override
  Future<int> start({
    required int deviceId,
    required int bookId,
    required int trackId,
    required int positionMs,
    required int at,
    required String clientKey,
  }) async {
    final j = await _json('POST', '/api/v1/sleep-phases', {
      'device_id': deviceId,
      'book_id': bookId,
      'track_id': trackId,
      'position_ms': positionMs,
      'at': at,
      'client_key': clientKey,
    });
    final id = j is Map ? j['id'] : null;
    if (id is! int) throw const FormatException('sleep phase: no id');
    return id;
  }

  @override
  Future<void> end(int id, {required int trackId, required int positionMs, required int at, required String reason}) async {
    await _json('PUT', '/api/v1/sleep-phases/$id', {
      'end_track_id': trackId,
      'end_position_ms': positionMs,
      'end_at': at,
      'end_reason': reason,
    });
  }

  Future<Object?> _json(String method, String path, Map<String, Object?> body) async {
    final res = await client.sendRaw(method, path, body: body);
    final text = await utf8.decodeStream(res);
    if (res.statusCode >= 400) {
      var code = 'error';
      try {
        final j = jsonDecode(text);
        if (j is Map && j['error'] is String) code = j['error'] as String;
      } on FormatException {
        // not JSON: the generic code
      }
      throw ApiException(res.statusCode, code);
    }
    return text.isEmpty ? null : jsonDecode(text);
  }
}

/// The id of this device on the server: the entry of `GET /api/v1/me/devices` that has `this: true`. Null if it cannot be found.
Future<int?> thisDeviceId(ApiClient client) async {
  try {
    final res = await client.sendRaw('GET', '/api/v1/me/devices');
    final text = await utf8.decodeStream(res);
    if (res.statusCode >= 400) return null;
    return thisDeviceIdFrom(jsonDecode(text));
  } on Object {
    return null;
  }
}

/// The `id` of the entry marked `this` in a `/me/devices` answer; null for any other shape.
int? thisDeviceIdFrom(Object? j) {
  if (j is! List) return null;
  for (final d in j) {
    if (d is Map && d['this'] == true && d['id'] is int) return d['id'] as int;
  }
  return null;
}

/// A new client key: a random version 4 UUID (text form). The server keeps it with the phase, so a repeated start gives the same phase.
String newClientKey() {
  final r = Random.secure();
  final b = List<int>.generate(16, (_) => r.nextInt(256));
  b[6] = (b[6] & 0x0f) | 0x40;
  b[8] = (b[8] & 0x3f) | 0x80;
  final h = [for (final x in b) x.toRadixString(16).padLeft(2, '0')].join();
  return '${h.substring(0, 8)}-${h.substring(8, 12)}-${h.substring(12, 16)}-${h.substring(16, 20)}-${h.substring(20)}';
}

/// One entry of the sleep queue: the start of a phase or its end. The start keeps its [serverId] once the server took it.
class SleepEntry {
  SleepEntry.start({required this.key, required this.bookId, required this.trackId, required this.positionMs, required this.at})
    : isStart = true,
      reason = null;

  SleepEntry.end({required this.key, required this.trackId, required this.positionMs, required this.at, required this.reason})
    : isStart = false,
      bookId = null;

  /// The client key of the phase: it joins the start and the end.
  final String key;
  final bool isStart;

  /// Start only: the book (server id), and the track (server id) of the start.
  final int? bookId;

  /// Start: the track where the phase began. End: the track where it ended (null if the file has no server id).
  final int? trackId;
  final int positionMs;
  final int at;

  /// End only: the wire name of the reason (`user`, `end_of_book`, `exit`, `alarm`).
  final String? reason;

  /// Start only: the id the server gave, once it has taken the start.
  int? serverId;

  Map<String, Object?> toJson() => {
    'kind': isStart ? 'start' : 'end',
    'key': key,
    'book_id': bookId,
    'track_id': trackId,
    'position_ms': positionMs,
    'at': at,
    'reason': reason,
    'server_id': serverId,
  };

  static SleepEntry? fromJson(Object? j) {
    if (j is! Map || j['key'] is! String || j['at'] is! int || j['position_ms'] is! int) return null;
    final key = j['key'] as String;
    final at = j['at'] as int;
    final positionMs = j['position_ms'] as int;
    final trackId = j['track_id'] is int ? j['track_id'] as int : null;
    if (j['kind'] == 'start') {
      if (j['book_id'] is! int) return null;
      final e = SleepEntry.start(key: key, bookId: j['book_id'] as int, trackId: trackId, positionMs: positionMs, at: at);
      e.serverId = j['server_id'] is int ? j['server_id'] as int : null;
      return e;
    }
    if (j['kind'] == 'end' && j['reason'] is String) {
      return SleepEntry.end(key: key, trackId: trackId, positionMs: positionMs, at: at, reason: j['reason'] as String);
    }
    return null;
  }
}

/// The sleep phases the device has to report (`docs/spec-sleep-and-alarm.md`, "Offline gestartete Phasen").
///
/// [handle] takes the effects of the player (`PlayerEngine.onSleepPhase`): a start is queued and sent at once; an end is queued
/// behind its start. [drain] works the queue in order and runs at every start and resume. The queue is a file in the app folder.
///
/// A start the server does not take yet (offline) keeps its end behind it. A `409 already_ended` counts as done; a `404` (or another
/// refusal) drops the phase and is reported. Without a device id nothing is sent: a start needs it.
class SleepSync {
  SleepSync({required File file, this.deviceId, this.report})
    : _file = file,
      _items = _load(file),
      _runner = SerialRunner(report);

  final File _file;

  /// The device id on the server, null if it is not known yet.
  final Future<int?> Function()? deviceId;

  final void Function(String message)? report;

  /// The server, or null while nobody is signed in (then the queue waits).
  SleepPhaseApi? api;

  final SerialRunner _runner;
  final List<SleepEntry> _items;

  /// The queue, oldest first (for tests and diagnostics).
  List<SleepEntry> get entries => List.unmodifiable(_items);

  static List<SleepEntry> _load(File file) {
    final j = readJsonFile(file);
    if (j is! List) return [];
    return [
      for (final e in j)
        ?SleepEntry.fromJson(e),
    ];
  }

  void _save() => writeJsonAtomic(_file, [for (final e in _items) e.toJson()]);

  /// The effects of the player. Other effects are not sleep phases and are ignored.
  void handle(Effect fx) {
    switch (fx) {
      case StartSleepPhase():
        final bookId = int.tryParse(fx.bookId);
        if (bookId == null || fx.trackId == null) {
          report?.call('Schlaf-Phase nicht gemeldet: Buch oder Stück ohne Server-Id.');
          return;
        }
        final key = newClientKey();
        _items.add(SleepEntry.start(key: key, bookId: bookId, trackId: fx.trackId, positionMs: fx.positionMs, at: fx.atMs));
        _save();
        unawaited(drain());
      case EndSleepPhase():
        final key = _openKey();
        if (key == null) {
          report?.call('Ende einer Schlaf-Phase ohne Anfang in der Warteschlange; nicht gemeldet.');
          return;
        }
        if (fx.trackId == null) {
          report?.call('Ende der Schlaf-Phase nicht gemeldet: Stück ohne Server-Id.');
          return;
        }
        _items.add(
          SleepEntry.end(key: key, trackId: fx.trackId, positionMs: fx.positionMs, at: fx.atMs, reason: fx.reason.wire),
        );
        _save();
        unawaited(drain());
      default:
        return;
    }
  }

  /// The key of the newest start that has no end in the queue yet.
  String? _openKey() {
    final ended = {for (final e in _items) if (!e.isStart) e.key};
    for (final e in _items.reversed) {
      if (e.isStart && !ended.contains(e.key)) return e.key;
    }
    return null;
  }

  /// Works the queue in order. Runs at start and resume; it never runs two times at once.
  Future<void> drain() => _runner.run(_drainNow);

  Future<void> _drainNow() async {
    final api = this.api;
    if (api == null) return;
    for (final e in List<SleepEntry>.of(_items)) {
      if (!_items.contains(e)) continue; // dropped earlier in this round
      if (e.isStart) {
        if (e.serverId != null) continue; // open phase: its end comes later
        final dev = await deviceId?.call();
        if (dev == null) return; // no device id: nothing can be sent yet
        try {
          e.serverId = await api.start(
            deviceId: dev,
            bookId: e.bookId!,
            trackId: e.trackId!,
            positionMs: e.positionMs,
            at: e.at,
            clientKey: e.key,
          );
          _save();
        } on ApiException catch (ex) {
          if (isUnreachable(ex) || ex.status >= 500) return; // stays queued
          _drop(e.key);
          report?.call('Schlaf-Phase vom Server abgelehnt (${ex.status} ${ex.code}); verworfen.');
        } on FormatException catch (ex) {
          _drop(e.key);
          report?.call('Schlaf-Phase: Antwort unlesbar ($ex); verworfen.');
        }
      } else {
        final start = _items.where((s) => s.isStart && s.key == e.key).firstOrNull;
        if (start == null) {
          _items.remove(e);
          _save();
          continue;
        }
        if (start.serverId == null) return; // the start has not gone yet
        try {
          await api.end(start.serverId!, trackId: e.trackId!, positionMs: e.positionMs, at: e.at, reason: e.reason!);
          _items.remove(e);
          _items.remove(start);
          _save();
        } on ApiException catch (ex) {
          if (isUnreachable(ex) || ex.status >= 500) return; // stays queued
          if (ex.status == 409 && ex.code == 'already_ended') {
            _items.remove(e);
            _items.remove(start);
            _save();
            continue;
          }
          _drop(e.key);
          report?.call('Ende der Schlaf-Phase vom Server abgelehnt (${ex.status} ${ex.code}); verworfen.');
        } on FormatException catch (ex) {
          report?.call('Ende der Schlaf-Phase: Antwort unlesbar ($ex).');
          return;
        }
      }
    }
  }

  /// Removes a phase (its start and its end) from the queue.
  void _drop(String key) {
    _items.removeWhere((x) => x.key == key);
    _save();
  }
}
