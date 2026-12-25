// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:convert';
import 'dart:io';

import '../server/api_client.dart' show ApiException;
import 'alarm_api.dart';
import 'alarm_model.dart';
import 'alarm_store.dart';

/// Reads a JSON file; null if it is missing or damaged (nothing waits then).
Object? readJsonFile(File file) {
  try {
    return jsonDecode(file.readAsStringSync());
  } on Object {
    return null;
  }
}

/// Writes [json] to [file] in one piece: a temporary file, then renamed (the same pattern as `alarm_store.dart`). False if that failed.
bool writeJsonAtomic(File file, Object json) {
  try {
    file.parent.createSync(recursive: true);
    final temp = File('${file.path}.tmp');
    temp.writeAsStringSync(jsonEncode(json));
    temp.renameSync(file.path);
    return true;
  } on FileSystemException {
    return false;
  }
}

/// True if the server could not be reached at all (no answer, TLS failure): the work stays in its queue for the next start or resume.
bool isUnreachable(ApiException e) => e.status == 0;

/// Runs [job] after every job queued before it, so that two syncs never interleave on the same queue. Errors go to [report].
class SerialRunner {
  SerialRunner(this.report);

  final void Function(String message)? report;
  Future<void> _tail = Future<void>.value();

  Future<void> run(Future<void> Function() job) {
    final next = _tail.then((_) => job()).catchError((Object e) => report?.call('Synchronisation: $e'));
    _tail = next;
    return next;
  }
}

/// Keeps the alarms of this device in step with the server (`docs/spec-sleep-and-alarm.md`).
///
/// [syncAll] runs at the start and at every resume: it sends the alarm events kept natively (and those waiting in the queue), reads the
/// alarm list, keeps it in [AlarmStore] and hands the enabled alarms with a `next_fire_at` to the native side. The ring times are
/// the server's; nothing is computed here. If the server cannot be reached, the saved list stays and nothing is removed.
///
/// Events go to the server with [AlarmApi.sendEvent]. One that fails because the server is out of reach waits in the event queue
/// (a file in the app folder) and is sent at the next start or resume; an event the server refuses is dropped and reported.
class AlarmSync {
  AlarmSync({
    required this.store,
    required File eventFile,
    required this.schedule,
    required this.takeEvents,
    this.deviceId,
    this.timeZone,
    this.report,
  }) : _eventFile = eventFile,
       _events = _loadEvents(eventFile),
       _runner = SerialRunner(report);

  final AlarmStore store;
  final File _eventFile;

  /// Replaces the native alarms with this JSON array (`AlarmChannel.scheduleAll`).
  final Future<void> Function(String json) schedule;

  /// The events kept natively since the last call (`AlarmChannel.takeEvents`); each `{alarmId, kind, atMs}`.
  final Future<List<Map<String, Object?>>> Function() takeEvents;

  /// The id of this device on the server, null if it is not known. Needed for the time zone.
  final Future<int?> Function()? deviceId;

  /// The IANA name of the time zone of this device, null if the platform gives none.
  final Future<String?> Function()? timeZone;

  final void Function(String message)? report;

  /// The server, or null while nobody is signed in (then nothing is sent or read).
  AlarmApi? api;

  final SerialRunner _runner;
  final List<Map<String, Object?>> _events;

  /// Events waiting for the server, oldest first.
  List<Map<String, Object?>> get pendingEvents => List.unmodifiable(_events);

  static List<Map<String, Object?>> _loadEvents(File file) {
    final j = readJsonFile(file);
    if (j is! List) return [];
    return [
      for (final e in j)
        if (e is Map && e['alarm_id'] is int && e['kind'] is String && e['at'] is int) Map<String, Object?>.from(e),
    ];
  }

  void _saveEvents() => writeJsonAtomic(_eventFile, _events);

  /// Start and resume: events first, then the alarm list, then the time zone.
  Future<void> syncAll() => _runner.run(() async {
    await _takeNative();
    await _sendEvents();
    await _reloadAlarms();
    await _syncTimeZone();
  });

  /// An event while the app runs (`AlarmChannel.onEvent`): queued and sent at once.
  Future<void> recordEvent(Map<String, Object?> event) {
    _queue(event);
    return _runner.run(_sendEvents);
  }

  Future<void> _takeNative() async {
    final List<Map<String, Object?>> native;
    try {
      native = await takeEvents();
    } on Object {
      return; // no native side on this platform, or it is not reachable: nothing to take
    }
    for (final e in native) {
      _queue(e);
    }
  }

  /// Adds one event to the queue if it has the right shape; a damaged one is reported and dropped.
  void _queue(Map<String, Object?> e) {
    final alarmId = e['alarmId'];
    final kind = e['kind'];
    final atMs = e['atMs'];
    if (alarmId is! int || kind is! String || atMs is! int) {
      report?.call('Wecker-Ereignis verworfen (Format): $e');
      return;
    }
    _events.add({'alarm_id': alarmId, 'kind': kind, 'at': atMs});
    _saveEvents();
  }

  Future<void> _sendEvents() async {
    final api = this.api;
    if (api == null) return;
    while (_events.isNotEmpty) {
      final e = _events.first;
      try {
        await api.sendEvent(alarmId: e['alarm_id']! as int, kind: e['kind']! as String, at: e['at']! as int);
      } on ApiException catch (ex) {
        if (isUnreachable(ex) || ex.status >= 500) return; // stays queued
        report?.call('Wecker-Ereignis vom Server abgelehnt (${ex.status} ${ex.code}): ${e['kind']} zu Wecker ${e['alarm_id']}');
      }
      _events.removeAt(0);
      _saveEvents();
    }
  }

  Future<void> _reloadAlarms() async {
    final api = this.api;
    if (api == null) return;
    final List<Alarm> alarms;
    try {
      alarms = await api.list();
    } on ApiException catch (ex) {
      // Offline or refused: the saved copy stays as it is.
      report?.call('Weckerliste nicht geladen (${ex.code}); die lokale Kopie bleibt.');
      return;
    } on FormatException catch (ex) {
      report?.call('Weckerliste unlesbar: $ex; die lokale Kopie bleibt.');
      return;
    }
    if (!store.replaceAll(alarms)) report?.call('Weckerliste konnte nicht gespeichert werden.');
    try {
      await schedule(scheduleJson(alarms));
    } on Object catch (e) {
      report?.call('Wecker konnten nicht eingeplant werden: $e');
    }
  }

  /// The native form of the alarms that ring: enabled and with a time from the server. Replaces the whole list on the native side.
  static String scheduleJson(List<Alarm> alarms) => jsonEncode([
    for (final a in alarms)
      if (a.id != null && a.enabled && a.nextFireAt != null)
        {
          'id': a.id,
          'nextFireAt': a.nextFireAt!.millisecondsSinceEpoch,
          'snoozeS': a.snoozeS,
          'fadeInS': a.fadeInS,
          'volume': a.volume,
          'sourceKind': a.sourceKind,
          'sourceId': a.sourceId,
        },
  ]);

  /// Sends the time zone of this device, only if both the zone and the device id are known.
  Future<void> _syncTimeZone() async {
    final api = this.api;
    final zoneOf = timeZone;
    if (api == null || zoneOf == null) return;
    final zone = await zoneOf();
    if (zone == null || zone.isEmpty) return;
    final id = await deviceId?.call();
    if (id == null) return; // no device id: nothing is sent
    try {
      await api.setTimeZone(id, zone);
    } on ApiException catch (ex) {
      report?.call('Zeitzone nicht gemeldet (${ex.code}).');
    }
  }
}
