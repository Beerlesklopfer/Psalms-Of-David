// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:flutter/foundation.dart';

import 'alarm_api.dart';
import 'alarm_model.dart';
import 'alarm_sync.dart';

/// The alarm list of the settings page and its editor (`docs/spec-sleep-and-alarm.md`). The list is read from the saved copy
/// ([AlarmSync.store]); every change goes to the server ([AlarmApi]) and is followed by a full sync, so the saved copy and the
/// native alarms are brought up to date at once.
class AlarmsController extends ChangeNotifier {
  AlarmsController(this.sync);

  final AlarmSync sync;

  List<Alarm> _alarms = const [];

  /// The alarms of this device as last saved, in the order of their time of day.
  List<Alarm> get alarms => _alarms;

  /// The server, or null while nobody is signed in.
  AlarmApi? get api => sync.api;

  /// This device's id on the server, or null if it is not known.
  Future<int?> thisDevice() async {
    final lookup = sync.deviceId;
    return lookup == null ? null : await lookup();
  }

  /// Reads the saved list again (no network).
  void load() {
    _alarms = [...sync.store.load()]..sort((a, b) => a.timeOfDay.compareTo(b.timeOfDay));
    notifyListeners();
  }

  /// Sends the server's list again and reads it back. Used after every change.
  Future<void> reload() async {
    await sync.syncAll();
    load();
  }

  /// Creates the alarm (no id) or changes it (with id). Throws [ApiException] when the server refuses, and [StateError] without a server.
  Future<void> save(Alarm alarm) async {
    final api = this.api ?? (throw StateError('no server'));
    if (alarm.id == null) {
      await api.create(alarm);
    } else {
      await api.update(alarm);
    }
    await reload();
  }

  /// Switches an alarm on or off.
  Future<void> setEnabled(Alarm alarm, bool enabled) => save(alarm.copyWith(enabled: enabled));

  /// Deletes an alarm with its id from the server.
  Future<void> delete(Alarm alarm) async {
    final id = alarm.id;
    final api = this.api ?? (throw StateError('no server'));
    if (id == null) throw StateError('alarm without id');
    await api.delete(id);
    await reload();
  }
}
