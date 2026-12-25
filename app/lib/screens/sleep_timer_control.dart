// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../format.dart';
import '../l10n/app_localizations.dart';
import '../player_controller.dart';

/// The sleep timer of the player (`docs/spec-sleep-and-alarm.md`): a button that offers 15, 30, 45 and 60 minutes. While the timer runs
/// it shows the time left and a Cancel button. The widget only shows and reports; the engine is reached through [onStart] and [onCancel].
class SleepTimerControl extends StatefulWidget {
  const SleepTimerControl({super.key, required this.endsAt, required this.onStart, required this.onCancel});

  /// The choices in minutes, as offered in the sheet.
  static const choices = [15, 30, 45, 60];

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
    final l = AppLocalizations.of(context);
    final minutes = await showModalBottomSheet<int>(
      context: context,
      builder: (sheet) => SafeArea(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 16, 20, 4),
              child: Text(l.sleepTimerButton, style: Theme.of(sheet).textTheme.titleMedium),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 8),
              child: Text(l.sleepTimerHint, style: Theme.of(sheet).textTheme.bodySmall),
            ),
            for (final m in SleepTimerControl.choices)
              ListTile(
                key: ValueKey('sleep-timer-$m'),
                leading: const Icon(Icons.bedtime_outlined),
                title: Text(l.sleepTimerMinutes(m)),
                onTap: () => Navigator.pop(sheet, m),
              ),
          ],
        ),
      ),
    );
    if (minutes != null) widget.onStart(Duration(minutes: minutes));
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
