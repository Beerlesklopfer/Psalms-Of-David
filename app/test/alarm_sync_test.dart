// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/alarm/alarm_api.dart';
import 'package:psalm/alarm/alarm_model.dart';
import 'package:psalm/alarm/alarm_store.dart';
import 'package:psalm/alarm/alarm_sync.dart';
import 'package:psalm/alarm/sleep_sync.dart';
import 'package:psalm/player/state_machine.dart';
import 'package:psalm/server/api_client.dart' show ApiClient, ApiException;

final _at = DateTime.fromMillisecondsSinceEpoch(1793000000000);

Alarm _alarm(int id, {bool enabled = true, DateTime? next}) => Alarm(
  id: id,
  deviceId: 3,
  name: 'Wecker $id',
  timeOfDay: '07:30',
  sourceKind: 'playlist',
  sourceId: 12,
  enabled: enabled,
  nextFireAt: next,
);

/// An alarm server that answers from scripts: [listAnswer] is a list of alarms or an [ApiException]; [eventAnswer] null takes the event.
class FakeAlarmApi implements AlarmApi {
  Object? listAnswer;
  Object? eventAnswer;
  final sentEvents = <String>[];
  final timeZoneCalls = <(int, String)>[];

  @override
  ApiClient get client => throw UnimplementedError('no network in tests');

  @override
  Future<List<Alarm>> list() async {
    final a = listAnswer;
    if (a is ApiException) throw a;
    return a as List<Alarm>;
  }

  @override
  Future<Alarm> sendEvent({required int alarmId, required String kind, required int at}) async {
    final e = eventAnswer;
    if (e is ApiException) throw e;
    sentEvents.add('$kind:$alarmId:$at');
    return _alarm(alarmId);
  }

  @override
  Future<String> setTimeZone(int deviceId, String timeZone) async {
    timeZoneCalls.add((deviceId, timeZone));
    return timeZone;
  }

  @override
  Future<Alarm> create(Alarm alarm) => throw UnimplementedError();
  @override
  Future<Alarm> update(Alarm alarm) => throw UnimplementedError();
  @override
  Future<void> delete(int id) => throw UnimplementedError();
}

/// A sleep-phase server. Each call takes the next scripted answer: an id or null for start, null or an exception for end.
class FakeSleepApi implements SleepPhaseApi {
  /// While true, every call fails as if the server could not be reached.
  bool offline = false;
  final startAnswers = <Object?>[];
  final endAnswers = <Object?>[];
  final startCalls = <Map<String, Object?>>[];
  final endCalls = <String>[];

  @override
  Future<int> start({
    required int deviceId,
    required int bookId,
    required int trackId,
    required int positionMs,
    required int at,
    required String clientKey,
  }) async {
    startCalls.add({'device': deviceId, 'book': bookId, 'track': trackId, 'pos': positionMs, 'at': at, 'key': clientKey});
    if (offline) throw ApiException(0, 'network');
    final a = startAnswers.isEmpty ? 42 : startAnswers.removeAt(0);
    if (a is ApiException) throw a;
    return a as int;
  }

  @override
  Future<void> end(int id, {required int trackId, required int positionMs, required int at, required String reason}) async {
    endCalls.add('$id:$trackId:$positionMs:$at:$reason');
    if (offline) throw ApiException(0, 'network');
    final a = endAnswers.isEmpty ? null : endAnswers.removeAt(0);
    if (a is ApiException) throw a;
  }
}

void main() {
  late Directory dir;
  late AlarmStore store;
  late List<String> scheduled;
  late List<Map<String, Object?>> nativeEvents;
  late List<String> reports;

  AlarmSync makeAlarmSync({FakeAlarmApi? api, Future<String?> Function()? zone, Future<int?> Function()? device}) {
    final sync = AlarmSync(
      store: store,
      eventFile: File('${dir.path}/events.json'),
      schedule: (json) async => scheduled.add(json),
      takeEvents: () async => nativeEvents,
      deviceId: device,
      timeZone: zone,
      report: reports.add,
    );
    sync.api = api;
    return sync;
  }

  setUp(() {
    dir = Directory.systemTemp.createTempSync('alarm_sync_test');
    store = AlarmStore(File('${dir.path}/alarms.json'));
    scheduled = [];
    nativeEvents = [];
    reports = [];
  });

  tearDown(() => dir.deleteSync(recursive: true));

  group('Wecker-Synchronisation', () {
    test('Liste vom Server ersetzt die lokale Kopie; nur aktive Wecker mit Klingelzeit werden eingeplant', () async {
      final api = FakeAlarmApi()
        ..listAnswer = [
          _alarm(1, next: _at),
          _alarm(2, enabled: false, next: _at),
          _alarm(3), // no ring time yet
        ];
      final sync = makeAlarmSync(api: api);
      await sync.syncAll();

      expect(store.load().map((a) => a.id), [1, 2, 3]);
      expect(scheduled, hasLength(1));
      final planned = jsonDecode(scheduled.single) as List;
      expect(planned, hasLength(1));
      expect((planned.single as Map)['id'], 1);
      expect((planned.single as Map)['nextFireAt'], _at.millisecondsSinceEpoch);
      expect((planned.single as Map)['sourceKind'], 'playlist');
    });

    test('offline: die lokale Kopie bleibt, nichts wird gelöscht oder neu eingeplant', () async {
      store.replaceAll([_alarm(7, next: _at)]);
      final api = FakeAlarmApi()..listAnswer = ApiException(0, 'network');
      final sync = makeAlarmSync(api: api);
      await sync.syncAll();

      expect(store.load().map((a) => a.id), [7]);
      expect(scheduled, isEmpty);
      expect(reports.single, contains('lokale Kopie bleibt'));
    });

    test('ohne angemeldeten Server passiert nichts', () async {
      store.replaceAll([_alarm(7, next: _at)]);
      final sync = makeAlarmSync();
      await sync.syncAll();
      expect(store.load().map((a) => a.id), [7]);
      expect(scheduled, isEmpty);
    });
  });

  group('Ereignisse vom Gerät', () {
    test('Ereignisse aus der nativen Seite werden gesendet', () async {
      nativeEvents = [
        {'alarmId': 1, 'kind': 'ring', 'atMs': 100},
        {'alarmId': 1, 'kind': 'off', 'atMs': 200},
      ];
      final api = FakeAlarmApi()..listAnswer = <Alarm>[];
      final sync = makeAlarmSync(api: api);
      await sync.syncAll();

      expect(api.sentEvents, ['ring:1:100', 'off:1:200']);
      expect(sync.pendingEvents, isEmpty);
    });

    test('offline: das Ereignis wartet in der Datei und wird beim nächsten Start gesendet', () async {
      nativeEvents = [
        {'alarmId': 5, 'kind': 'snooze', 'atMs': 300},
        {'alarmId': 5, 'kind': 'off', 'atMs': 400},
      ];
      final api = FakeAlarmApi()
        ..eventAnswer = ApiException(0, 'network')
        ..listAnswer = <Alarm>[];
      final first = makeAlarmSync(api: api);
      await first.syncAll();
      expect(api.sentEvents, isEmpty);
      expect(first.pendingEvents, hasLength(2));

      // Next start: a new object reads the same file; the server is back.
      final api2 = FakeAlarmApi()..listAnswer = <Alarm>[];
      nativeEvents = [];
      final second = makeAlarmSync(api: api2);
      expect(second.pendingEvents, hasLength(2));
      await second.syncAll();
      expect(api2.sentEvents, ['snooze:5:300', 'off:5:400']);
      expect(second.pendingEvents, isEmpty);
    });

    test('ein vom Server abgelehnter Ereignis (404) wird verworfen und gemeldet, die übrigen gehen weiter', () async {
      nativeEvents = [
        {'alarmId': 9, 'kind': 'ring', 'atMs': 1},
        {'alarmId': 10, 'kind': 'ring', 'atMs': 2},
      ];
      final api = FakeAlarmApi()
        ..eventAnswer = ApiException(404, 'not_found')
        ..listAnswer = <Alarm>[];
      final sync = makeAlarmSync(api: api);
      await sync.syncAll();
      expect(sync.pendingEvents, isEmpty);
      expect(reports.where((r) => r.contains('abgelehnt')), hasLength(2));
    });

    test('recordEvent (Ereignis bei laufender App) wird sofort gesendet', () async {
      final api = FakeAlarmApi();
      final sync = makeAlarmSync(api: api);
      await sync.recordEvent({'alarmId': 4, 'kind': 'ring', 'atMs': 50});
      expect(api.sentEvents, ['ring:4:50']);
    });

    test('recordEvent offline bleibt in der Warteschlange, bis der Server wieder antwortet', () async {
      final api = FakeAlarmApi()..eventAnswer = ApiException(0, 'network');
      final sync = makeAlarmSync(api: api);
      await sync.recordEvent({'alarmId': 4, 'kind': 'off', 'atMs': 60});
      expect(sync.pendingEvents, hasLength(1));
      api.eventAnswer = null;
      await sync.recordEvent({'alarmId': 4, 'kind': 'missed', 'atMs': 70});
      expect(api.sentEvents, ['off:4:60', 'missed:4:70']);
      expect(sync.pendingEvents, isEmpty);
    });
  });

  group('Zeitzone', () {
    test('ohne Geräte-ID wird nichts gesendet', () async {
      final api = FakeAlarmApi()..listAnswer = <Alarm>[];
      final sync = makeAlarmSync(api: api, zone: () async => 'Europe/Berlin', device: () async => null);
      await sync.syncAll();
      expect(api.timeZoneCalls, isEmpty);
    });

    test('mit Geräte-ID und Zone wird die Zone gemeldet', () async {
      final api = FakeAlarmApi()..listAnswer = <Alarm>[];
      final sync = makeAlarmSync(api: api, zone: () async => 'Europe/Berlin', device: () async => 7);
      await sync.syncAll();
      expect(api.timeZoneCalls, [(7, 'Europe/Berlin')]);
    });

    test('ohne Zone (der Aufrufer hat keine) wird nichts gesendet, auch mit Geräte-ID', () async {
      final api = FakeAlarmApi()..listAnswer = <Alarm>[];
      final sync = makeAlarmSync(api: api, device: () async => 7);
      await sync.syncAll();
      expect(api.timeZoneCalls, isEmpty);
    });
  });

  group('Schlaf-Phasen-Warteschlange', () {
    StartSleepPhase start(int at) => StartSleepPhase('7', 11, 9000, at);
    EndSleepPhase end(int at, SleepEndReason reason) => EndSleepPhase(at, 12, 30000, reason);

    test('Start offline, dann Ende: die Reihenfolge stimmt und beide gehen nach dem Start', () async {
      final api = FakeSleepApi()..offline = true;
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3, report: reports.add)..api = api;

      q.handle(start(1000));
      await q.drain();
      expect(api.startCalls, isNotEmpty);
      expect(q.entries.single.isStart, isTrue);
      expect(q.entries.single.serverId, isNull);

      q.handle(end(2000, SleepEndReason.alarm));
      await q.drain();
      // Still offline for the start: the end waits behind it and is not sent.
      expect(api.endCalls, isEmpty);
      expect(q.entries, hasLength(2));

      // Back online: the start goes first, then the end with the id the server gave.
      api.offline = false;
      await q.drain();
      expect(api.startCalls.last['device'], 3);
      expect(api.startCalls.last['book'], 7);
      expect(api.startCalls.last['track'], 11);
      expect(api.startCalls.last['pos'], 9000);
      expect(api.startCalls.last['at'], 1000);
      expect(api.endCalls, ['42:12:30000:2000:alarm']);
      expect(q.entries, isEmpty);
      expect(File('${dir.path}/sleep.json').readAsStringSync(), '[]');
    });

    test('der client_key ist beim erneuten Senden derselbe (kein Doppelstart)', () async {
      final api = FakeSleepApi()..offline = true;
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3)..api = api;
      q.handle(start(1000));
      await q.drain();
      await q.drain();
      expect(api.startCalls.map((c) => c['key']).toSet(), hasLength(1));
      expect(api.startCalls.first['key'] as String, matches(RegExp(r'^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$')));
    });

    test('ohne Geräte-ID wird kein Start gesendet; die Phase wartet in der Datei', () async {
      final api = FakeSleepApi();
      int? deviceNow;
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => deviceNow)..api = api;
      q.handle(start(1000));
      await q.drain();
      expect(api.startCalls, isEmpty);
      expect(q.entries, hasLength(1));

      // A new object after a restart, with the device id known.
      deviceNow = 5;
      final q2 = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => deviceNow)..api = api;
      expect(q2.entries, hasLength(1));
      await q2.drain();
      expect(api.startCalls.single['device'], 5);
    });

    test('409 already_ended gilt als erledigt, ohne Meldung', () async {
      final api = FakeSleepApi()..endAnswers.add(ApiException(409, 'already_ended'));
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3, report: reports.add)..api = api;
      q.handle(start(1000));
      await q.drain();
      q.handle(end(2000, SleepEndReason.user));
      await q.drain();
      expect(q.entries, isEmpty);
      expect(reports, isEmpty);
    });

    test('404 beim Ende wird verworfen und gemeldet', () async {
      final api = FakeSleepApi()..endAnswers.add(ApiException(404, 'not_found'));
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3, report: reports.add)..api = api;
      q.handle(start(1000));
      await q.drain();
      q.handle(end(2000, SleepEndReason.exit));
      await q.drain();
      expect(q.entries, isEmpty);
      expect(reports.single, contains('404'));
    });

    test('Ende ohne offenen Anfang wird nicht gesendet, sondern gemeldet', () async {
      final api = FakeSleepApi();
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3, report: reports.add)..api = api;
      q.handle(end(2000, SleepEndReason.user));
      await q.drain();
      expect(api.endCalls, isEmpty);
      expect(q.entries, isEmpty);
      expect(reports, hasLength(1));
    });

    test('andere Effekte und Stücke ohne Server-Id bleiben außen vor', () async {
      final api = FakeSleepApi();
      final q = SleepSync(file: File('${dir.path}/sleep.json'), deviceId: () async => 3, report: reports.add)..api = api;
      q.handle(const EmitSnapshot());
      q.handle(const StartSleepPhase('7', null, 0, 1));
      await q.drain();
      expect(api.startCalls, isEmpty);
      expect(q.entries, isEmpty);
      expect(reports, hasLength(1));
    });

    test('thisDeviceIdFrom liest das Gerät mit this=true', () {
      expect(
        thisDeviceIdFrom([
          {'id': 1, 'this': false},
          {'id': 4, 'this': true},
        ]),
        4,
      );
      expect(
        thisDeviceIdFrom([
          {'id': 1, 'this': false},
        ]),
        isNull,
      );
      expect(thisDeviceIdFrom({'id': 1}), isNull);
    });
  });
}
