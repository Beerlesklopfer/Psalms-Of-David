// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import '../models.dart' show dateFromMs;

/// The default snooze time of an alarm in seconds (`SNOOZE_DEFAULT_S` on the server, 9 minutes).
const defaultSnoozeS = 540;

/// An alarm as the server gives it (`docs/spec-sleep-and-alarm.md`, `server/src/api_alarms.rs`). The field names follow the server's JSON.
class Alarm {
  const Alarm({
    this.id,
    required this.deviceId,
    required this.name,
    required this.timeOfDay,
    this.weekdays = 0,
    required this.sourceKind,
    required this.sourceId,
    this.fadeInS = 0,
    this.volume = 1.0,
    this.snoozeS = defaultSnoozeS,
    this.enabled = true,
    this.nextFireAt,
    this.warning,
  });

  /// The id on the server; null for an alarm that the server has not taken yet.
  final int? id;
  final int deviceId;
  final String name;

  /// `HH:MM`, the local time of the device.
  final String timeOfDay;

  /// 0 = one-time alarm; otherwise a bit mask 1..127, bit 0 = Monday, bit 6 = Sunday.
  final int weekdays;

  /// `playlist`, `book` or `album`.
  final String sourceKind;
  final int sourceId;
  final int fadeInS;
  final double volume;
  final int snoozeS;
  final bool enabled;

  /// Unix milliseconds of the next ring, computed by the server; null if disabled or not known yet.
  final DateTime? nextFireAt;

  /// `null` or `"dst_overlap"` (the rule falls twice on one day of the autumn clock change).
  final String? warning;

  factory Alarm.fromJson(Map<String, Object?> j) {
    final id = j['id'];
    final deviceId = j['device_id'];
    final name = j['name'];
    final timeOfDay = j['time_of_day'];
    final sourceKind = j['source_kind'];
    final sourceId = j['source_id'];
    if (id != null && id is! int) throw FormatException('alarm id: $id');
    if (deviceId is! int || name is! String || timeOfDay is! String || sourceKind is! String || sourceId is! int) {
      throw FormatException('alarm without the required fields: $j');
    }
    final volume = j['volume'];
    final warning = j['warning'];
    return Alarm(
      id: id as int?,
      deviceId: deviceId,
      name: name,
      timeOfDay: timeOfDay,
      weekdays: (j['weekdays'] as int?) ?? 0,
      sourceKind: sourceKind,
      sourceId: sourceId,
      fadeInS: (j['fade_in_s'] as int?) ?? 0,
      volume: volume is num ? volume.toDouble() : 1.0,
      snoozeS: (j['snooze_s'] as int?) ?? defaultSnoozeS,
      enabled: (j['enabled'] as bool?) ?? true,
      nextFireAt: dateFromMs(j['next_fire_at']),
      warning: warning is String ? warning : null,
    );
  }

  /// The whole alarm in the server's field names. The app sends a create or change without `id`, `next_fire_at` and `warning`
  /// (see `AlarmApi`); `fromJson(toJson())` gives the same alarm back.
  Map<String, Object?> toJson() => {
    'id': id,
    'device_id': deviceId,
    'name': name,
    'time_of_day': timeOfDay,
    'weekdays': weekdays,
    'source_kind': sourceKind,
    'source_id': sourceId,
    'fade_in_s': fadeInS,
    'volume': volume,
    'snooze_s': snoozeS,
    'enabled': enabled,
    'next_fire_at': nextFireAt?.millisecondsSinceEpoch,
    'warning': warning,
  };

  Alarm copyWith({
    int? id,
    int? deviceId,
    String? name,
    String? timeOfDay,
    int? weekdays,
    String? sourceKind,
    int? sourceId,
    int? fadeInS,
    double? volume,
    int? snoozeS,
    bool? enabled,
    DateTime? nextFireAt,
    String? warning,
  }) => Alarm(
    id: id ?? this.id,
    deviceId: deviceId ?? this.deviceId,
    name: name ?? this.name,
    timeOfDay: timeOfDay ?? this.timeOfDay,
    weekdays: weekdays ?? this.weekdays,
    sourceKind: sourceKind ?? this.sourceKind,
    sourceId: sourceId ?? this.sourceId,
    fadeInS: fadeInS ?? this.fadeInS,
    volume: volume ?? this.volume,
    snoozeS: snoozeS ?? this.snoozeS,
    enabled: enabled ?? this.enabled,
    nextFireAt: nextFireAt ?? this.nextFireAt,
    warning: warning ?? this.warning,
  );
}

/// `(hour, minute)` of an `HH:MM` text with two digits each (00:00 to 23:59), as the server reads it; null for anything else.
(int, int)? parseTimeOfDay(String s) {
  final shape = RegExp(r'^\d{2}:\d{2}$');
  if (!shape.hasMatch(s)) return null;
  final hour = int.parse(s.substring(0, 2));
  final minute = int.parse(s.substring(3, 5));
  if (hour > 23 || minute > 59) return null;
  return (hour, minute);
}

/// The next time [a] rings at or after [nowLocal], by the same rule as the server (`alarms::next_fire_at`):
/// a one-time alarm (weekdays 0) rings at its time of day next, a repeating one on its next matching weekday.
/// A time that is already past today is taken for the next day. Null if the alarm is disabled or the time is not valid.
///
/// Time zone: the zone of the device, as Dart's local [DateTime] has it. The days are counted on the calendar
/// (`DateTime(y, m, d + n, h, min)`), never by adding 24 h, so the clock hour of the alarm stays the same.
///
/// Daylight saving time is NOT handled exactly here. [DateTime] carries no zone rules, so on a day when the clock changes
/// ([clockChangesOn] is true) the result can be off by an hour, and a repeated hour cannot be told apart at all
/// (the server's rule, "first occurrence", and the warning `dst_overlap` are its own). The rule is exact on other days.
/// The server's `next_fire_at` is the authority: after each sync the device uses the time the server last gave, and this
/// function is only the fallback for ringing without a network.
DateTime? nextFireLocal(Alarm a, DateTime nowLocal) {
  if (!a.enabled) return null;
  final hm = parseTimeOfDay(a.timeOfDay);
  if (hm == null) return null;
  final (hour, minute) = hm;
  // Eight days cover every weekday mask; a one-time alarm finds its day within two.
  for (var n = 0; n <= 8; n++) {
    final day = DateTime(nowLocal.year, nowLocal.month, nowLocal.day + n);
    if (a.weekdays != 0 && (a.weekdays & (1 << (day.weekday - 1))) == 0) continue;
    final candidate = DateTime(day.year, day.month, day.day, hour, minute);
    if (!candidate.isBefore(nowLocal)) return candidate;
  }
  return null;
}

/// True if the clock of the device changes on the calendar day of [day] (summer or winter time). Then [nextFireLocal] is not exact
/// for that day. Compares the zone offset at the start and the end of the day.
bool clockChangesOn(DateTime day) {
  final start = DateTime(day.year, day.month, day.day);
  final end = DateTime(day.year, day.month, day.day, 23, 59);
  return start.timeZoneOffset != end.timeZoneOffset;
}
