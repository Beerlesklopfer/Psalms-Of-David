// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:psalm/alarm/alarm_api.dart';
import 'package:psalm/alarm/alarm_model.dart';
import 'package:psalm/alarm/alarm_store.dart';
import 'package:psalm/alarm/alarm_sync.dart';
import 'package:psalm/alarm/alarms_controller.dart';
import 'package:psalm/l10n/app_localizations.dart';
import 'package:psalm/models.dart';
import 'package:psalm/player_controller.dart';
import 'package:psalm/screens/alarms_screen.dart';
import 'package:psalm/screens/sleep_timer_control.dart';
import 'package:psalm/server/api_client.dart' show ApiClient;

const _winter = LibraryItem(
  id: '12',
  title: 'Winter',
  author: 'Follett',
  color: Colors.black,
  tracks: [Track(disc: 1, number: 1, title: 'Chapter 1', length: Duration(minutes: 4), partId: 880)],
);

Alarm _alarm({int id = 5, int weekdays = 0}) => Alarm(
  id: id,
  deviceId: 3,
  name: 'Morning',
  timeOfDay: '07:30',
  weekdays: weekdays,
  sourceKind: 'book',
  sourceId: 12,
  fadeInS: 30,
  volume: 0.5,
  snoozeS: 540,
);

/// The alarm server as the screen sees it: a list that the test sets, and every create, change and delete is recorded.
class FakeAlarmApi implements AlarmApi {
  List<Alarm> listed = [];
  final created = <Alarm>[];
  final updated = <Alarm>[];
  final deleted = <int>[];

  @override
  ApiClient get client => throw UnimplementedError('no network in tests');

  @override
  Future<List<Alarm>> list() async => listed;

  @override
  Future<Alarm> create(Alarm alarm) async {
    created.add(alarm);
    final stored = alarm.copyWith(id: 9);
    listed = [...listed, stored];
    return stored;
  }

  @override
  Future<Alarm> update(Alarm alarm) async {
    updated.add(alarm);
    return alarm;
  }

  @override
  Future<void> delete(int id) async => deleted.add(id);

  @override
  Future<Alarm> sendEvent({required int alarmId, required String kind, required int at}) => throw UnimplementedError();

  @override
  Future<String> setTimeZone(int deviceId, String timeZone) async => timeZone;
}

void main() {
  late Directory dir;
  late FakeAlarmApi api;
  late AlarmSync sync;
  late AlarmsController controller;

  void fixture() {
    dir = Directory.systemTemp.createTempSync('alarms_ui');
    api = FakeAlarmApi();
    sync = AlarmSync(
      store: AlarmStore(File('${dir.path}/alarms.json')),
      eventFile: File('${dir.path}/events.json'),
      schedule: (_) async {},
      takeEvents: () async => const [],
      deviceId: () async => 3,
    )..api = api;
    controller = AlarmsController(sync);
    addTearDown(() {
      controller.dispose();
      dir.deleteSync(recursive: true);
    });
  }

  Future<void> pumpApp(WidgetTester tester, Widget home, {PlayerController? player}) {
    tester.view.physicalSize = const Size(1200, 2000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final p = player ?? PlayerController([_winter]);
    return tester.pumpWidget(
      PlayerScope(
        controller: p,
        child: MaterialApp(
          locale: const Locale('en'),
          localizationsDelegates: AppLocalizations.localizationsDelegates,
          supportedLocales: AppLocalizations.supportedLocales,
          home: home,
        ),
      ),
    );
  }

  Future<void> settle(WidgetTester tester) async {
    for (var i = 0; i < 8; i++) {
      await tester.pump(const Duration(milliseconds: 50));
    }
  }

  group('alarm list', () {
    testWidgets('shows the alarms of the profile with their time, days and source', (tester) async {
      fixture();
      api.listed = [_alarm(id: 5), _alarm(id: 6, weekdays: 0x05)];
      sync.store.replaceAll(api.listed);
      await pumpApp(tester, AlarmsScreen(controller: controller));
      await settle(tester);

      expect(find.byKey(const ValueKey('alarm-row-5')), findsOneWidget);
      expect(find.byKey(const ValueKey('alarm-row-6')), findsOneWidget);
      expect(find.text('07:30'), findsNWidgets(2));
      expect(find.text('Once · Book: Winter'), findsOneWidget);
      expect(find.text('Mon, Wed · Book: Winter'), findsOneWidget);
    });

    testWidgets('creating a one-time alarm saves it through the server and reloads the list', (tester) async {
      fixture();
      await pumpApp(tester, AlarmsScreen(controller: controller));
      await settle(tester);
      expect(find.text('No alarms yet.'), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey('alarm-new')));
      await settle(tester);
      await tester.enterText(find.byKey(const ValueKey('alarm-name')), 'Wake up');
      await tester.tap(find.byKey(const ValueKey('alarm-source')));
      await settle(tester);
      await tester.tap(find.byKey(const ValueKey('alarm-source-book-12')));
      await settle(tester);
      expect(find.text('Book: Winter'), findsOneWidget);

      // The save goes to the server and reads the list again; pumpAndSettle lets that finish before the checks.
      await tester.tap(find.byKey(const ValueKey('alarm-save')));
      await tester.pumpAndSettle();

      expect(api.created, hasLength(1));
      final a = api.created.single;
      expect(a.name, 'Wake up');
      expect(a.weekdays, 0, reason: 'a one-time alarm has the weekday mask 0');
      expect(a.sourceKind, 'book');
      expect(a.sourceId, 12);
      expect(a.deviceId, 3);
      expect(a.id, isNull);
      expect(a.snoozeS, 540, reason: 'the snooze default is 9 minutes');
      // The editor is closed and the list was read again after the save.
      expect(find.byKey(const ValueKey('alarm-save')), findsNothing);
      expect(find.text('Wake up'), findsOneWidget);
    });

    testWidgets('a name and a source are needed before anything is sent', (tester) async {
      fixture();
      await pumpApp(tester, AlarmsScreen(controller: controller));
      await settle(tester);
      await tester.tap(find.byKey(const ValueKey('alarm-new')));
      await settle(tester);
      await tester.tap(find.byKey(const ValueKey('alarm-save')));
      await settle(tester);

      expect(api.created, isEmpty);
      expect(find.text('Please enter a name.'), findsOneWidget);
      expect(find.text('Please choose a source.'), findsOneWidget);
    });

    testWidgets('the warning for the repeated hour shows in the editor', (tester) async {
      fixture();
      final warned = Alarm(
        id: 7,
        deviceId: 3,
        name: 'Fall',
        timeOfDay: '02:30',
        sourceKind: 'book',
        sourceId: 12,
        warning: 'dst_overlap',
      );
      api.listed = [warned];
      sync.store.replaceAll(api.listed);
      await pumpApp(tester, AlarmsScreen(controller: controller));
      await settle(tester);

      await tester.tap(find.byKey(const ValueKey('alarm-row-7')));
      await settle(tester);
      expect(find.byKey(const ValueKey('alarm-dst-warning')), findsOneWidget);
      expect(find.textContaining('twice'), findsOneWidget);
    });
  });

  group('sleep timer button', () {
    testWidgets('choosing 30 minutes starts the timer with that length', (tester) async {
      fixture();
      Duration? started;
      var cancelled = false;
      await pumpApp(
        tester,
        Scaffold(
          body: SleepTimerControl(endsAt: null, onStart: (d) => started = d, onCancel: () => cancelled = true),
        ),
      );
      await settle(tester);

      await tester.tap(find.byKey(const ValueKey('sleep-timer-open')));
      await settle(tester);
      expect(find.byKey(const ValueKey('sleep-timer-15')), findsOneWidget);
      expect(find.byKey(const ValueKey('sleep-timer-60')), findsOneWidget);
      await tester.tap(find.byKey(const ValueKey('sleep-timer-30')));
      await settle(tester);

      expect(started, const Duration(minutes: 30));
      expect(cancelled, isFalse);
    });

    test('a custom length is a whole number from 1 to 720 minutes, anything else is refused', () {
      expect(SleepTimerControl.parseMinutes('1'), 1);
      expect(SleepTimerControl.parseMinutes(' 90 '), 90);
      expect(SleepTimerControl.parseMinutes('720'), 720);
      expect(SleepTimerControl.parseMinutes('0'), isNull);
      expect(SleepTimerControl.parseMinutes('721'), isNull);
      expect(SleepTimerControl.parseMinutes('-5'), isNull);
      expect(SleepTimerControl.parseMinutes('+5'), isNull);
      expect(SleepTimerControl.parseMinutes('2.5'), isNull);
      expect(SleepTimerControl.parseMinutes('abc'), isNull);
      expect(SleepTimerControl.parseMinutes(''), isNull);
    });

    testWidgets('a custom length starts the timer, an invalid one shows a message and starts nothing', (tester) async {
      fixture();
      Duration? started;
      await pumpApp(
        tester,
        Scaffold(
          body: SleepTimerControl(endsAt: null, onStart: (d) => started = d, onCancel: () {}),
        ),
      );
      await settle(tester);

      await tester.tap(find.byKey(const ValueKey('sleep-timer-open')));
      await settle(tester);
      await tester.enterText(find.byKey(const ValueKey('sleep-timer-custom')), '721');
      await tester.tap(find.byKey(const ValueKey('sleep-timer-custom-start')));
      await settle(tester);
      expect(started, isNull);
      expect(find.textContaining('720'), findsOneWidget);

      await tester.enterText(find.byKey(const ValueKey('sleep-timer-custom')), '90');
      await tester.tap(find.byKey(const ValueKey('sleep-timer-custom-start')));
      await settle(tester);
      expect(started, const Duration(minutes: 90));
    });

    testWidgets('while running it shows the time left, and Cancel calls onCancel', (tester) async {
      fixture();
      var cancelled = false;
      await pumpApp(
        tester,
        Scaffold(
          body: SleepTimerControl(
            endsAt: DateTime.now().add(const Duration(minutes: 12, seconds: 5)),
            onStart: (_) => fail('no start while a timer runs'),
            onCancel: () => cancelled = true,
          ),
        ),
      );
      await settle(tester);

      expect(find.byKey(const ValueKey('sleep-timer-open')), findsNothing);
      expect(find.byKey(const ValueKey('sleep-timer-left')), findsOneWidget);
      await tester.tap(find.byKey(const ValueKey('sleep-timer-cancel')));
      await settle(tester);
      expect(cancelled, isTrue);
    });

    testWidgets('the player starts and cancels the timer of the open book', (tester) async {
      fixture();
      final player = PlayerController([_winter]);
      player.open(_winter);
      addTearDown(player.dispose);
      await pumpApp(tester, Scaffold(body: const PlayerSleepTimer()), player: player);
      await settle(tester);

      await tester.tap(find.byKey(const ValueKey('sleep-timer-open')));
      await settle(tester);
      await tester.tap(find.byKey(const ValueKey('sleep-timer-45')));
      await settle(tester);

      final ends = player.sleepEndsAt;
      expect(ends, isNotNull);
      expect(ends!.difference(DateTime.now()).inMinutes, inInclusiveRange(43, 45));
      expect(find.byKey(const ValueKey('sleep-timer-cancel')), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey('sleep-timer-cancel')));
      await settle(tester);
      expect(player.sleepEndsAt, isNull);
      expect(find.byKey(const ValueKey('sleep-timer-open')), findsOneWidget);
    });
  });
}
