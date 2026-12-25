// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:convert';
import 'dart:io';

import 'alarm_model.dart';

/// The alarms of this device, kept as a JSON file in the app folder so that they ring without a network (`docs/spec-sleep-and-alarm.md`).
/// The file holds the list the server gave at the last sync; the server stays the one who decides. A sync replaces the whole list ([replaceAll]).
/// Same pattern as the outbox (`lib/offline/outbox.dart`): written to a temporary file first, then renamed.
class AlarmStore {
  AlarmStore(this.file);

  final File file;

  /// The saved alarms. A missing or damaged file gives an empty list (nothing is lost that the server does not still have).
  List<Alarm> load() {
    try {
      final j = jsonDecode(file.readAsStringSync());
      if (j is! List) return const [];
      final out = <Alarm>[];
      for (final e in j) {
        if (e is! Map) continue;
        try {
          out.add(Alarm.fromJson(Map<String, Object?>.from(e)));
        } on FormatException {
          // A damaged entry is skipped; the next sync brings it back from the server.
        }
      }
      return out;
    } on Object {
      return const [];
    }
  }

  /// Replaces the whole saved list with [alarms]. A write that fails is reported as `false`; the list is then not changed on disk.
  bool replaceAll(List<Alarm> alarms) {
    try {
      file.parent.createSync(recursive: true);
      final temp = File('${file.path}.tmp');
      temp.writeAsStringSync(jsonEncode([for (final a in alarms) a.toJson()]));
      temp.renameSync(file.path);
      return true;
    } on FileSystemException {
      return false;
    }
  }
}
