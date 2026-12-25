// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../format.dart';
import '../l10n/app_localizations.dart';
import '../player_controller.dart';

/// The sleep timer of the player (`docs/spec-sleep-and-alarm.md`): a button that opens a sheet with the shortcuts 15, 30, 45 and 60 minutes and a field for any length from 1 to 720 minutes. While the timer runs
/// it shows the time left and a Cancel button. The widget only shows and reports; the engine is reached through [onStart] and [onCancel].
class SleepTimerControl extends StatefulWidget {
  const SleepTimerControl({super.key, required this.endsAt, required this.onStart, required this.onCancel});

  /// The shortcuts in minutes, as offered as chips in the sheet.
  static const choices = [15, 30, 45, 60];

  /// The longest timer the user can enter, in minutes.
  static const maxMinutes = 720;

  /// Reads a custom length: a whole number from 1 to [maxMinutes] (digits only, no sign, no decimals). Anything else is null.
  static int? parseMinutes(String text) {
    final t = text.trim();
    if (!RegExp(r'^[0-9]+$').hasMatch(t)) return null;
    final n = int.parse(t);
    return n >= 1 && n <= maxMinutes ? n : null;
  }

  /// When the timer stops the playback; null without a running timer.
  final DateTime? endsAt;

  /// Called with the chosen length.
  final ValueChanged<Duration> onStart;

  /// Called when Cancel is pressed.
  final VoidCallback onCancel;

  @override
  State<SleepTimerControl> createState() => _SleepTimerControlState();
}

class _SleepTimerControlState extends State<SleepTimerControl> {
  Timer? _tick;

  @override
  void initState() {
    super.initState();
    _sync();
  }

  @override
  void didUpdateWidget(covariant SleepTimerControl oldWidget) {
    super.didUpdateWidget(oldWidget);
    _sync();
  }

  // The remaining time is shown to the second while a timer runs.
  void _sync() {
    if (widget.endsAt == null) {
      _tick?.cancel();
      _tick = null;
    } else {
      _tick ??= Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) setState(() {});
      });
    }
  }

  @override
  void dispose() {
    _tick?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final cs = Theme.of(context).colorScheme;
    final ends = widget.endsAt;
    final left = ends?.difference(DateTime.now());
    if (ends != null && left != null && left > Duration.zero) {
      return Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Icon(Icons.bedtime_outlined, color: cs.primary, size: 20),
          const SizedBox(width: 8),
          Text(
            l.sleepTimerRemaining(formatDuration(left)),
            key: const ValueKey('sleep-timer-left'),
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          TextButton(
            key: const ValueKey('sleep-timer-cancel'),
            onPressed: widget.onCancel,
            child: Text(l.cancel),
          ),
        ],
      );
    }
    return OutlinedButton.icon(
      key: const ValueKey('sleep-timer-open'),
      icon: const Icon(Icons.bedtime_outlined),
      label: Text(l.sleepTimerButton),
      onPressed: () => _choose(context),
    );
  }

  Future<void> _choose(BuildContext context) async {
    final minutes = await showModalBottomSheet<int>(
      context: context,
      isScrollControlled: true,
      builder: (sheet) => const _SleepSheet(),
    );
    if (minutes != null) widget.onStart(Duration(minutes: minutes));
  }
}

/// The sheet of the sleep timer: shortcut chips and a field for a custom length. It pops the chosen minutes.
class _SleepSheet extends StatefulWidget {
  const _SleepSheet();

  @override
  State<_SleepSheet> createState() => _SleepSheetState();
}

class _SleepSheetState extends State<_SleepSheet> {
  final _input = TextEditingController();
  String? _error;

  @override
  void dispose() {
    _input.dispose();
    super.dispose();
  }

  void _startCustom() {
    final minutes = SleepTimerControl.parseMinutes(_input.text);
    if (minutes == null) {
      setState(() => _error = AppLocalizations.of(context).sleepTimerInvalid(SleepTimerControl.maxMinutes));
      return;
    }
    Navigator.pop(context, minutes);
  }

  @override
  Widget build(BuildContext context) {
    final l = AppLocalizations.of(context);
    final text = Theme.of(context).textTheme;
    return SafeArea(
      child: Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(20, 16, 20, 16),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(l.sleepTimerButton, style: text.titleMedium),
              const SizedBox(height: 4),
              Text(l.sleepTimerHint, style: text.bodySmall),
              const SizedBox(height: 12),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: [
                  for (final m in SleepTimerControl.choices)
                    ActionChip(
                      key: ValueKey('sleep-timer-$m'),
                      avatar: const Icon(Icons.bedtime_outlined, size: 18),
                      label: Text(l.sleepTimerMinutes(m)),
                      onPressed: () => Navigator.pop(context, m),
                    ),
                ],
              ),
              const SizedBox(height: 20),
              TextField(
                key: const ValueKey('sleep-timer-custom'),
                controller: _input,
                keyboardType: TextInputType.number,
                textInputAction: TextInputAction.done,
                onChanged: (_) {
                  if (_error != null) setState(() => _error = null);
                },
                onSubmitted: (_) => _startCustom(),
                decoration: InputDecoration(
                  labelText: l.sleepTimerCustom,
                  suffixText: l.sleepTimerUnitMinutes,
                  errorText: _error,
                  border: const OutlineInputBorder(),
                ),
              ),
              const SizedBox(height: 12),
              FilledButton(
                key: const ValueKey('sleep-timer-custom-start'),
                onPressed: _startCustom,
                child: Text(l.sleepTimerCustomStart),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

/// The sleep timer wired to the player of the app (see [PlayerScope]).
class PlayerSleepTimer extends StatelessWidget {
  const PlayerSleepTimer({super.key});

  @override
  Widget build(BuildContext context) {
    final p = PlayerScope.of(context);
    return SleepTimerControl(
      endsAt: p.sleepEndsAt,
      onStart: p.startSleepTimer,
      onCancel: p.cancelSleepTimer,
    );
  }
}
