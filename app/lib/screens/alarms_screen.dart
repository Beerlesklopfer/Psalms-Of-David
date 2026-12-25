// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:material_ui/material_ui.dart';

import '../alarm/alarm_model.dart';
import '../alarm/alarms_controller.dart';
import '../l10n/app_localizations.dart';
import '../models.dart';
import '../player_controller.dart';
import '../server/api_client.dart' show ApiException;
import 'alarm_edit_screen.dart';
import 'confirm_dialog.dart';

/// The alarms of this device and profile: name, time, days or once, source, on and off, and delete with a question first.
/// A tap on a row opens the editor; the button adds one.
class AlarmsScreen extends StatefulWidget {
  const AlarmsScreen({super.key, required this.controller});

  final AlarmsController controller;

  @override
  State<AlarmsScreen> createState() => _AlarmsScreenState();
}

class _AlarmsScreenState extends State<AlarmsScreen> {
  @override
  void initState() {
    super.initState();
    widget.controller.load();
    // The list of the server, read again when the screen opens; the saved copy shows until then.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && widget.controller.api != null) _refresh();
    });
  }

  Future<void> _refresh() async {
    try {
      await widget.controller.reload();
    } on Object {
      // Offline or refused: the saved copy stays on the screen.
    }
  }

  Future<void> _open([Alarm? alarm]) async {
    await Navigator.of(context).push<bool>(
      MaterialPageRoute(builder: (_) => AlarmEditScreen(controller: widget.controller, alarm: alarm)),
    );
  }

  Future<void> _toggle(Alarm alarm, bool on) async {
    await _run(() => widget.controller.setEnabled(alarm, on));
  }

  Future<void> _delete(Alarm alarm) async {
    final l = AppLocalizations.of(context);
    final yes = await confirmRemoval(
      context,
      title: l.alarmsDeleteTitle,
      text: l.alarmsDeleteBody(alarm.name),
      action: l.alarmsDelete,
    );
    if (yes) await _run(() => widget.controller.delete(alarm));
  }

  Future<void> _run(Future<void> Function() change) async {
    final l = AppLocalizations.of(context);
    final messenger = ScaffoldMessenger.maybeOf(context);
    try {
      await change();
    } on ApiException {
      messenger?.showSnackBar(SnackBar(content: Text(l.alarmsSaveFailed)));
    } on StateError {
      messenger?.showSnackBar(SnackBar(content: Text(l.alarmsNoServer)));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final library = PlayerScope.maybeOf(context)?.fullLibrary ?? const <LibraryItem>[];
    final text = Theme.of(context).textTheme;
    final cs = Theme.of(context).colorScheme;

    return Scaffold(
      appBar: AppBar(title: Text(l.alarmsTitle)),
      floatingActionButton: widget.controller.api == null
          ? null
          : FloatingActionButton.extended(
              key: const ValueKey('alarm-new'),
              icon: const Icon(Icons.add),
              label: Text(l.alarmsNew),
              onPressed: () => _open(),
            ),
      body: ListenableBuilder(
        listenable: widget.controller,
        builder: (context, _) {
          final alarms = widget.controller.alarms;
          if (widget.controller.api == null && alarms.isEmpty) {
            return Center(child: Padding(padding: const EdgeInsets.all(24), child: Text(l.alarmsNoServer, textAlign: TextAlign.center)));
          }
          if (alarms.isEmpty) {
            return Center(child: Text(l.alarmsEmpty, style: text.bodyLarge?.copyWith(color: cs.onSurfaceVariant)));
          }
          return Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: ListView(
                padding: const EdgeInsets.all(12),
                children: [
                  for (final a in alarms)
                    Card(
                      key: ValueKey('alarm-row-${a.id}'),
                      margin: const EdgeInsets.only(bottom: 8),
                      clipBehavior: Clip.antiAlias,
                      child: ListTile(
                        title: Text(a.name),
                        subtitle: Text('${_scheduleText(l, a)} · ${_sourceText(l, a, library)}'),
                        leading: Text(a.timeOfDay, style: text.titleLarge),
                        onTap: () => _open(a),
                        trailing: Row(
                          mainAxisSize: MainAxisSize.min,
                          children: [
                            Tooltip(
                              message: l.alarmsEnabledTooltip,
                              child: Switch(
                                key: ValueKey('alarm-switch-${a.id}'),
                                value: a.enabled,
                                onChanged: (on) => _toggle(a, on),
                              ),
                            ),
                            IconButton(
                              key: ValueKey('alarm-delete-${a.id}'),
                              tooltip: l.alarmsDelete,
                              icon: const Icon(Icons.delete_outline),
                              onPressed: () => _delete(a),
                            ),
                          ],
                        ),
                      ),
                    ),
                ],
              ),
            ),
          );
        },
      ),
    );
  }

  /// "Once", or the chosen days in order ("Mo, Di, Fr").
  String _scheduleText(AppLocalizations l, Alarm a) {
    if (a.weekdays == 0) return l.alarmsOnce;
    final names = [l.alarmsDayMon, l.alarmsDayTue, l.alarmsDayWed, l.alarmsDayThu, l.alarmsDayFri, l.alarmsDaySat, l.alarmsDaySun];
    return [for (var i = 0; i < 7; i++) if ((a.weekdays & (1 << i)) != 0) names[i]].join(', ');
  }

  String _sourceText(AppLocalizations l, Alarm a, List<LibraryItem> library) {
    final source = AlarmSource(a.sourceKind, a.sourceId, '');
    final item = AlarmSource.find(library, source);
    final kind = switch (a.sourceKind) {
      'book' => l.alarmsSourceBook,
      'album' => l.alarmsSourceAlbum,
      _ => l.alarmsSourcePlaylist,
    };
    return item == null ? l.alarmsSourceMissing : l.alarmsSourceLine(kind, item.title);
  }
}
