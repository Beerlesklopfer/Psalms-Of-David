// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/alarm/alarm_model.dart';
import 'package:psalm/alarm/alarm_store.dart';

Alarm _alarm(int id, {String name = 'Morgen', int weekdays = 0}) => Alarm(
  id: id,
  deviceId: 3,
  name: name,
  timeOfDay: '07:30',
  weekdays: weekdays,
  sourceKind: 'playlist',
  sourceId: 12,
  fadeInS: 15,
  volume: 0.5,
  snoozeS: 300,
  nextFireAt: DateTime.fromMillisecondsSinceEpoch(1793000000000),
  warning: id == 2 ? 'dst_overlap' : null,
);

void main() {
  late Directory dir;
  late File file;

  setUp(() {
    dir = Directory.systemTemp.createTempSync('alarm_store_test');
    // A folder that does not exist yet: the store creates it, as the outbox does.
    file = File('${dir.path}/sub/alarms.json');
  });

  tearDown(() {
    if (dir.existsSync()) dir.deleteSync(recursive: true);
  });

  test('a missing file gives an empty list', () {
    expect(AlarmStore(file).load(), isEmpty);
  });

  test('writes and reads back the alarms', () {
    final store = AlarmStore(file);
    expect(store.replaceAll([_alarm(1, weekdays: 31), _alarm(2, name: 'Sonntag')]), isTrue);

    final back = AlarmStore(file).load();
    expect(back.map((a) => a.id), [1, 2]);
    expect(back[0].weekdays, 31);
    expect(back[0].name, 'Morgen');
    expect(back[0].fadeInS, 15);
    expect(back[0].volume, 0.5);
    expect(back[0].snoozeS, 300);
    expect(back[0].nextFireAt, DateTime.fromMillisecondsSinceEpoch(1793000000000));
    expect(back[1].name, 'Sonntag');
    expect(back[1].warning, 'dst_overlap');
  });

  test('replaceAll replaces the whole list, nothing is kept from before', () {
    final store = AlarmStore(file)..replaceAll([_alarm(1), _alarm(2), _alarm(3)]);
    expect(store.load(), hasLength(3));

    store.replaceAll([_alarm(9, name: 'Neu')]);
    final back = store.load();
    expect(back, hasLength(1));
    expect(back.single.id, 9);
    expect(back.single.name, 'Neu');
  });

  test('replaceAll with an empty list leaves an empty list behind', () {
    final store = AlarmStore(file)..replaceAll([_alarm(1)]);
    store.replaceAll([]);
    expect(store.load(), isEmpty);
  });

  test('no temporary file is left behind after a write', () {
    AlarmStore(file).replaceAll([_alarm(1)]);
    expect(File('${file.path}.tmp').existsSync(), isFalse);
    expect(file.existsSync(), isTrue);
  });

  test('a damaged file gives an empty list, and a damaged entry is skipped', () {
    file.parent.createSync(recursive: true);
    file.writeAsStringSync('{ das ist kein JSON');
    expect(AlarmStore(file).load(), isEmpty);

    file.writeAsStringSync('[{"id": 1, "name": "ok", "device_id": 3, "time_of_day": "07:30", "source_kind": "playlist", "source_id": 1}, {"id": 2}]');
    final back = AlarmStore(file).load();
    expect(back.map((a) => a.id), [1]);
  });
}
