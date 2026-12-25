// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/alarm/alarm_model.dart';

Alarm _alarm({int weekdays = 0, String time = '07:30', bool enabled = true}) => Alarm(
  id: 7,
  deviceId: 3,
  name: 'Morgen',
  timeOfDay: time,
  weekdays: weekdays,
  sourceKind: 'playlist',
  sourceId: 12,
  enabled: enabled,
);

void main() {
  group('fromJson / toJson', () {
    test('reads the server field names', () {
      final a = Alarm.fromJson({
        'id': 7,
        'name': 'Morgen',
        'device_id': 3,
        'device_name': 'Handy',
        'time_of_day': '06:45',
        'weekdays': 31,
        'source_kind': 'book',
        'source_id': 17,
        'fade_in_s': 30,
        'volume': 0.6,
        'snooze_s': 300,
        'enabled': true,
        'next_fire_at': 1793000000000,
        'updated_at': 1793000000000,
        'warning': 'dst_overlap',
      });
      expect(a.id, 7);
      expect(a.deviceId, 3);
      expect(a.timeOfDay, '06:45');
      expect(a.weekdays, 31);
      expect(a.sourceKind, 'book');
      expect(a.sourceId, 17);
      expect(a.fadeInS, 30);
      expect(a.volume, 0.6);
      expect(a.snoozeS, 300);
      expect(a.enabled, isTrue);
      expect(a.nextFireAt, DateTime.fromMillisecondsSinceEpoch(1793000000000));
      expect(a.warning, 'dst_overlap');
    });

    test('defaults and nulls: snooze 540, volume 1.0, no next ring, no warning', () {
      final a = Alarm.fromJson({
        'id': null,
        'name': 'Neu',
        'device_id': 3,
        'time_of_day': '23:00',
        'source_kind': 'playlist',
        'source_id': 1,
        'enabled': false,
        'next_fire_at': null,
        'warning': null,
      });
      expect(a.id, isNull);
      expect(a.weekdays, 0);
      expect(a.fadeInS, 0);
      expect(a.volume, 1.0);
      expect(a.snoozeS, 540);
      expect(a.enabled, isFalse);
      expect(a.nextFireAt, isNull);
      expect(a.warning, isNull);
    });

    test('a volume given as an integer is read as a double', () {
      final a = Alarm.fromJson({'name': 'x', 'device_id': 1, 'time_of_day': '01:00', 'source_kind': 'album', 'source_id': 2, 'volume': 1});
      expect(a.volume, 1.0);
      expect(a.volume, isA<double>());
    });

    test('missing required fields throw FormatException', () {
      expect(() => Alarm.fromJson({'device_id': 1, 'time_of_day': '01:00', 'source_kind': 'album', 'source_id': 2}), throwsFormatException);
      expect(() => Alarm.fromJson({'name': 'x', 'device_id': 'eins', 'time_of_day': '01:00', 'source_kind': 'album', 'source_id': 2}), throwsFormatException);
    });

    test('toJson gives back the same alarm', () {
      final a = _alarm(weekdays: 96).copyWith(
        fadeInS: 20,
        volume: 0.25,
        snoozeS: 120,
        nextFireAt: DateTime.fromMillisecondsSinceEpoch(1793000000000),
        warning: 'dst_overlap',
      );
      final json = a.toJson();
      expect(json['device_id'], 3);
      expect(json['time_of_day'], '07:30');
      expect(json['weekdays'], 96);
      expect(json['source_kind'], 'playlist');
      expect(json['next_fire_at'], 1793000000000);
      final back = Alarm.fromJson(json);
      expect(back.id, a.id);
      expect(back.deviceId, a.deviceId);
      expect(back.name, a.name);
      expect(back.timeOfDay, a.timeOfDay);
      expect(back.weekdays, a.weekdays);
      expect(back.sourceKind, a.sourceKind);
      expect(back.sourceId, a.sourceId);
      expect(back.fadeInS, a.fadeInS);
      expect(back.volume, a.volume);
      expect(back.snoozeS, a.snoozeS);
      expect(back.enabled, a.enabled);
      expect(back.nextFireAt, a.nextFireAt);
      expect(back.warning, a.warning);
    });
  });

  group('parseTimeOfDay', () {
    test('accepts HH:MM only', () {
      expect(parseTimeOfDay('00:00'), (0, 0));
      expect(parseTimeOfDay('23:59'), (23, 59));
      expect(parseTimeOfDay('24:00'), isNull);
      expect(parseTimeOfDay('7:30'), isNull);
      expect(parseTimeOfDay('07:60'), isNull);
      expect(parseTimeOfDay('07.30'), isNull);
    });
  });

  group('nextFireLocal', () {
    // 2026-12-25 is a Friday. The dates are in the middle of a month, away from any clock change.
    test('one-time alarm: today if the time is still ahead', () {
      final now = DateTime(2026, 12, 25, 6, 0);
      expect(nextFireLocal(_alarm(time: '07:30'), now), DateTime(2026, 12, 25, 7, 30));
    });

    test('one-time alarm: tomorrow if the time has passed', () {
      final now = DateTime(2026, 12, 25, 8, 0);
      expect(nextFireLocal(_alarm(time: '07:30'), now), DateTime(2026, 12, 26, 7, 30));
    });

    test('exactly at the ring time counts as the next ring (as the server, >= now)', () {
      final now = DateTime(2026, 12, 25, 7, 30);
      expect(nextFireLocal(_alarm(time: '07:30'), now), DateTime(2026, 12, 25, 7, 30));
    });

    test('one-time alarm across the end of the year', () {
      final now = DateTime(2026, 12, 31, 23, 0);
      expect(nextFireLocal(_alarm(time: '00:15'), now), DateTime(2027, 1, 1, 0, 15));
    });

    test('Monday only, asked on Friday: the coming Monday', () {
      final now = DateTime(2026, 12, 25, 10, 0);
      final next = nextFireLocal(_alarm(weekdays: 1), now)!;
      expect(next, DateTime(2026, 12, 28, 7, 30));
      expect(next.weekday, DateTime.monday);
    });

    test('Saturday and Sunday (bits 5 and 6): the coming Saturday', () {
      final now = DateTime(2026, 12, 25, 10, 0);
      final next = nextFireLocal(_alarm(weekdays: 32 | 64), now)!;
      expect(next, DateTime(2026, 12, 26, 7, 30));
      expect(next.weekday, DateTime.saturday);
    });

    test('Friday before the ring time: today', () {
      final now = DateTime(2026, 12, 25, 6, 0);
      expect(nextFireLocal(_alarm(weekdays: 16), now), DateTime(2026, 12, 25, 7, 30));
    });

    test('all seven days: the next day', () {
      final now = DateTime(2026, 12, 25, 8, 0);
      expect(nextFireLocal(_alarm(weekdays: 127), now), DateTime(2026, 12, 26, 7, 30));
    });

    test('disabled alarm has no next ring; invalid time has none either', () {
      final now = DateTime(2026, 12, 25, 6, 0);
      expect(nextFireLocal(_alarm(enabled: false), now), isNull);
      expect(nextFireLocal(_alarm(time: '25:00'), now), isNull);
    });

    test('summer time, no clock change on the day: the clock hour stays', () {
      final now = DateTime(2026, 7, 14, 12, 0);
      expect(clockChangesOn(now), isFalse);
      expect(nextFireLocal(_alarm(time: '02:30'), now), DateTime(2026, 7, 15, 2, 30));
      expect(nextFireLocal(_alarm(weekdays: 64, time: '02:30'), now), DateTime(2026, 7, 19, 2, 30));
    });

    test('winter time, no clock change on the day: the clock hour stays', () {
      final now = DateTime(2026, 1, 14, 12, 0);
      expect(clockChangesOn(now), isFalse);
      expect(nextFireLocal(_alarm(time: '02:30'), now), DateTime(2026, 1, 15, 2, 30));
    });
  });
}
