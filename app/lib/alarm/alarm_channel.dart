// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later

import 'dart:convert';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// The native alarm on Android (android/app/.../AlarmScheduler.kt, AlarmRingService.kt) and on iOS 26+ (ios/Runner/AlarmBridge.swift,
/// AlarmKit; there the tone rings, and the playlist starts when the app is opened). It rings without the app; this is the thin
/// Dart side. Times come from the server (`next_fire_at`); nothing is computed here. On other platforms every call does nothing.
///
/// On iOS below version 26 [scheduleAll] throws a [PlatformException] with the code `unsupported`.
///
/// [scheduleAll] takes a JSON array, one object per alarm:
/// `{"id": int, "nextFireAt": int (Unix ms), "snoozeS": int, "fadeInS": int, "volume": double,
///   "sourceKind": String, "sourceId": int}`. It replaces the whole list.
///
/// Events (`ring`, `snooze`, `off`, `missed`) come to [onEvent] while the app runs, otherwise they wait natively and come with
/// [takeEvents]. Each event is a map `{alarmId, kind, atMs}`.
class AlarmChannel {
  AlarmChannel._();

  static const _channel = MethodChannel('psalm/alarm');
  static bool _handlerSet = false;

  /// Android and iOS have the channel; elsewhere (web, desktop) the calls do nothing.
  static bool get _supported =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.android || defaultTargetPlatform == TargetPlatform.iOS);

  /// Called for each event while the app runs.
  static void Function(Map<String, Object?> event)? onEvent;

  static void _ensureHandler() {
    if (_handlerSet) return;
    _handlerSet = true;
    _channel.setMethodCallHandler((call) async {
      if (call.method == 'event') {
        final event = Map<String, Object?>.from(jsonDecode(call.arguments as String) as Map);
        onEvent?.call(event);
      }
    });
  }

  /// Replaces all native alarms with [json] (see the class comment).
  static Future<void> scheduleAll(String json) {
    if (!_supported) return Future.value();
    _ensureHandler();
    return _channel.invokeMethod<void>('scheduleAll', json);
  }

  /// Cancels all native alarms.
  static Future<void> cancelAll() {
    if (!_supported) return Future.value();
    _ensureHandler();
    return _channel.invokeMethod<void>('cancelAll');
  }

  /// Silences the tone (the app has started the music). The notification's buttons still work.
  static Future<void> stopRing() {
    if (!_supported) return Future.value();
    _ensureHandler();
    return _channel.invokeMethod<void>('stopRing');
  }

  /// The events kept natively since the last call; they are removed from the store.
  static Future<List<Map<String, Object?>>> takeEvents() async {
    if (!_supported) return const [];
    _ensureHandler();
    final raw = await _channel.invokeMethod<String>('takeEvents');
    if (raw == null) return const [];
    return (jsonDecode(raw) as List)
        .map((e) => Map<String, Object?>.from(e as Map))
        .toList(growable: false);
  }
}
