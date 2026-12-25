// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:material_ui/material_ui.dart';

import '../alarm/alarm_model.dart';
import '../alarm/alarms_controller.dart';
import '../l10n/app_localizations.dart';
import '../models.dart';
import '../player_controller.dart';
import '../playlists.dart' show kPlaylistBookPrefix, kPlaylistKind;

/// The source of an alarm: a book, an album or a playlist of the library, with the kind the server knows (`book`, `album`, `playlist`).
class AlarmSource {
  const AlarmSource(this.kind, this.id, this.title);

  final String kind;
  final int id;
  final String title;

  /// The source of a library item, or null for items that cannot ring (podcasts, radio, the offline book of a playlist).
  static AlarmSource? of(LibraryItem item) {
    if (item.kind == kPlaylistKind) {
      final id = int.tryParse(item.id.replaceFirst(kPlaylistBookPrefix, ''));
      return id == null ? null : AlarmSource('playlist', id, item.title);
    }
    final id = int.tryParse(item.id);
    if (id == null) return null;
    return switch (item.kind) {
      'audiobook' => AlarmSource('book', id, item.title),
      'music' => AlarmSource('album', id, item.title),
      _ => null,
    };
  }

  /// The library item this source stands for, if it is in [library].
  static LibraryItem? find(Iterable<LibraryItem> library, AlarmSource s) {
    for (final item in library) {
      final mine = AlarmSource.of(item);
      if (mine != null && mine.kind == s.kind && mine.id == s.id) return item;
    }
    return null;
  }
}

/// Creates an alarm ([alarm] null) or changes one. Name, time, one-time or weekdays, source, snooze, fade-in and volume.
/// Saves through [AlarmsController] (the server, then a sync) and pops with `true` when the alarm is stored.
class AlarmEditScreen extends StatefulWidget {
  const AlarmEditScreen({super.key, required this.controller, this.alarm});

  final AlarmsController controller;

  /// The alarm to change; null for a new one.
  final Alarm? alarm;

  @override
  State<AlarmEditScreen> createState() => _AlarmEditScreenState();
}

class _AlarmEditScreenState extends State<AlarmEditScreen> {
  late final TextEditingController _name;
  late TimeOfDay _time;
  late bool _once;
  late int _weekdays;
  AlarmSource? _source;
  late int _snoozeMin;
  late int _fadeInS;
  late int _volumePercent;
  bool _saving = false;
  bool _showNameError = false;
  bool _showSourceError = false;

  @override
  void initState() {
    super.initState();
    final a = widget.alarm;
    _name = TextEditingController(text: a?.name ?? '');
    final hm = a == null ? null : parseTimeOfDay(a.timeOfDay);
    _time = hm == null ? const TimeOfDay(hour: 7, minute: 0) : TimeOfDay(hour: hm.$1, minute: hm.$2);
    _once = a == null || a.weekdays == 0;
    _weekdays = a?.weekdays ?? 0;
    _source = a == null ? null : AlarmSource(a.sourceKind, a.sourceId, '');
    _snoozeMin = ((a?.snoozeS ?? defaultSnoozeS) / 60).round().clamp(1, 60);
    _fadeInS = (a?.fadeInS ?? 0).clamp(0, 600);
    _volumePercent = ((a?.volume ?? 1.0) * 100).round().clamp(0, 100);
  }

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  String get _timeText => '${_time.hour.toString().padLeft(2, '0')}:${_time.minute.toString().padLeft(2, '0')}';

  String _kindLabel(AppLocalizations l, String kind) => switch (kind) {
    'book' => l.alarmsSourceBook,
    'album' => l.alarmsSourceAlbum,
    _ => l.alarmsSourcePlaylist,
  };

  Future<void> _pickTime() async {
    final picked = await showTimePicker(context: context, initialTime: _time);
    if (picked != null) setState(() => _time = picked);
  }

  Future<void> _pickSource() async {
    final library = PlayerScope.maybeOf(context)?.fullLibrary ?? const <LibraryItem>[];
    final picked = await showDialog<AlarmSource>(
      context: context,
      builder: (_) => _SourcePicker(library: library),
    );
    if (picked != null) {
      setState(() {
        _source = picked;
        _showSourceError = false;
      });
    }
  }

  Future<void> _save() async {
    final l = AppLocalizations.of(context);
    final messenger = ScaffoldMessenger.maybeOf(context);
    final name = _name.text.trim();
    setState(() {
      _showNameError = name.isEmpty;
      _showSourceError = _source == null;
    });
    if (name.isEmpty || _source == null) return;
    setState(() => _saving = true);
    final source = _source!;
    try {
      final device = widget.alarm?.deviceId ?? await widget.controller.thisDevice();
      if (device == null) {
        messenger?.showSnackBar(SnackBar(content: Text(l.alarmsNoDevice)));
        return;
      }
      final old = widget.alarm;
      final alarm = Alarm(
        id: old?.id,
        deviceId: device,
        name: name,
        timeOfDay: _timeText,
        // A one-time alarm has the mask 0; a repeating one with no day chosen is taken for one-time, as the server reads 0.
        weekdays: _once ? 0 : _weekdays,
        sourceKind: source.kind,
        sourceId: source.id,
        fadeInS: _fadeInS,
        volume: _volumePercent / 100,
        snoozeS: _snoozeMin * 60,
        enabled: old?.enabled ?? true,
      );
      await widget.controller.save(alarm);
      if (mounted) Navigator.of(context).pop(true);
    } on Object {
      messenger?.showSnackBar(SnackBar(content: Text(l.alarmsSaveFailed)));
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final cs = Theme.of(context).colorScheme;
    final text = Theme.of(context).textTheme;
    final dst = widget.alarm?.warning == 'dst_overlap';
    final library = PlayerScope.maybeOf(context)?.fullLibrary ?? const <LibraryItem>[];
    final sourceItem = _source == null ? null : AlarmSource.find(library, _source!);
    final sourceName = _source == null
        ? l.alarmsNoSource
        : sourceItem == null
            ? l.alarmsSourceMissing
            : l.alarmsSourceLine(_kindLabel(l, _source!.kind), sourceItem.title);

    return Scaffold(
      appBar: AppBar(title: Text(widget.alarm == null ? l.alarmsNew : l.alarmsEdit)),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 560),
          child: ListView(
            padding: const EdgeInsets.all(16),
            children: [
              if (dst)
                Card(
                  key: const ValueKey('alarm-dst-warning'),
                  color: cs.tertiaryContainer,
                  margin: const EdgeInsets.only(bottom: 16),
                  child: Padding(
                    padding: const EdgeInsets.all(12),
                    child: Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Icon(Icons.schedule, color: cs.onTertiaryContainer),
                        const SizedBox(width: 12),
                        Expanded(child: Text(l.alarmsDstWarning, style: text.bodyMedium?.copyWith(color: cs.onTertiaryContainer))),
                      ],
                    ),
                  ),
                ),
              TextField(
                key: const ValueKey('alarm-name'),
                controller: _name,
                decoration: InputDecoration(labelText: l.alarmsName, errorText: _showNameError ? l.alarmsNameRequired : null),
                onChanged: (_) {
                  if (_showNameError) setState(() => _showNameError = false);
                },
              ),
              const SizedBox(height: 8),
              ListTile(
                key: const ValueKey('alarm-time'),
                contentPadding: EdgeInsets.zero,
                title: Text(l.alarmsTime),
                trailing: Text(_timeText, style: text.titleLarge),
                onTap: _pickTime,
              ),
              SwitchListTile(
                key: const ValueKey('alarm-once'),
                contentPadding: EdgeInsets.zero,
                title: Text(l.alarmsOnce),
                subtitle: Text(l.alarmsOnceHint),
                value: _once,
                onChanged: (v) => setState(() => _once = v),
              ),
              if (!_once) ...[
                Text(l.alarmsWeekdays, style: text.titleSmall),
                const SizedBox(height: 8),
                Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    for (var i = 0; i < 7; i++)
                      FilterChip(
                        key: ValueKey('alarm-day-$i'),
                        label: Text(_dayLabel(l, i)),
                        selected: (_weekdays & (1 << i)) != 0,
                        onSelected: (on) => setState(() {
                          _weekdays = on ? (_weekdays | (1 << i)) : (_weekdays & ~(1 << i));
                        }),
                      ),
                  ],
                ),
                const SizedBox(height: 8),
              ],
              const Divider(height: 24),
              ListTile(
                key: const ValueKey('alarm-source'),
                contentPadding: EdgeInsets.zero,
                leading: const Icon(Icons.library_music_outlined),
                title: Text(l.alarmsSource),
                subtitle: Text(
                  _showSourceError ? l.alarmsSourceRequired : sourceName,
                  style: _showSourceError ? TextStyle(color: cs.error) : null,
                ),
                trailing: const Icon(Icons.chevron_right),
                onTap: _pickSource,
              ),
              const Divider(height: 24),
              _SliderRow(
                key: const ValueKey('alarm-snooze'),
                label: l.alarmsSnooze,
                value: _snoozeMin.toDouble(),
                min: 1,
                max: 60,
                divisions: 59,
                valueText: l.sleepTimerMinutes(_snoozeMin),
                onChanged: (v) => setState(() => _snoozeMin = v.round()),
              ),
              _SliderRow(
                key: const ValueKey('alarm-fade'),
                label: l.alarmsFadeIn,
                value: _fadeInS.toDouble(),
                min: 0,
                max: 600,
                divisions: 600,
                valueText: l.alarmsSeconds(_fadeInS),
                onChanged: (v) => setState(() => _fadeInS = v.round()),
              ),
              _SliderRow(
                key: const ValueKey('alarm-volume'),
                label: l.alarmsVolume,
                value: _volumePercent.toDouble(),
                min: 0,
                max: 100,
                divisions: 20,
                valueText: l.alarmsPercent(_volumePercent),
                onChanged: (v) => setState(() => _volumePercent = v.round()),
              ),
              const SizedBox(height: 24),
              FilledButton(
                key: const ValueKey('alarm-save'),
                onPressed: _saving ? null : _save,
                child: Text(l.alarmsSave),
              ),
            ],
          ),
        ),
      ),
    );
  }

  /// The chip label of weekday [i] (bit i of [Alarm.weekdays]; bit 0 is Monday).
  String _dayLabel(AppLocalizations l, int i) => switch (i) {
    0 => l.alarmsDayMon,
    1 => l.alarmsDayTue,
    2 => l.alarmsDayWed,
    3 => l.alarmsDayThu,
    4 => l.alarmsDayFri,
    5 => l.alarmsDaySat,
    _ => l.alarmsDaySun,
  };
}

class _SliderRow extends StatelessWidget {
  const _SliderRow({
    super.key,
    required this.label,
    required this.value,
    required this.min,
    required this.max,
    required this.divisions,
    required this.valueText,
    required this.onChanged,
  });

  final String label;
  final double value;
  final double min;
  final double max;
  final int divisions;
  final String valueText;
  final ValueChanged<double> onChanged;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Expanded(child: Text(label, style: text.titleSmall)),
            Text(valueText, style: text.bodyMedium),
          ],
        ),
        Slider(value: value, min: min, max: max, divisions: divisions, label: valueText, onChanged: onChanged),
      ],
    );
  }
}

/// The library, searched by name, to choose the source of an alarm.
class _SourcePicker extends StatefulWidget {
  const _SourcePicker({required this.library});

  final List<LibraryItem> library;

  @override
  State<_SourcePicker> createState() => _SourcePickerState();
}

class _SourcePickerState extends State<_SourcePicker> {
  String _query = '';

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final q = _query.trim().toLowerCase();
    final items = [
      for (final item in widget.library)
        if (AlarmSource.of(item) case final s? when q.isEmpty || s.title.toLowerCase().contains(q) || item.author.toLowerCase().contains(q)) (item, s),
    ];
    return AlertDialog(
      title: Text(l.alarmsChooseSource),
      content: SizedBox(
        width: 480,
        height: 420,
        child: Column(
          children: [
            TextField(
              key: const ValueKey('alarm-source-search'),
              decoration: InputDecoration(prefixIcon: const Icon(Icons.search), hintText: l.alarmsSearchHint),
              onChanged: (v) => setState(() => _query = v),
            ),
            const SizedBox(height: 8),
            Expanded(
              child: items.isEmpty
                  ? Center(child: Text(l.alarmsNothingFound))
                  : ListView(
                      children: [
                        for (final (item, s) in items)
                          ListTile(
                            key: ValueKey('alarm-source-${s.kind}-${s.id}'),
                            title: Text(item.title),
                            subtitle: Text(item.author),
                            onTap: () => Navigator.pop(context, s),
                          ),
                      ],
                    ),
            ),
          ],
        ),
      ),
      actions: [TextButton(onPressed: () => Navigator.pop(context), child: Text(l.cancel))],
    );
  }
}
