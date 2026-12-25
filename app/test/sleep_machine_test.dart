// SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
// SPDX-License-Identifier: AGPL-3.0-or-later
import 'package:flutter_test/flutter_test.dart';
import 'package:psalm/audio/audio_backend.dart';
import 'package:psalm/player/state_machine.dart';
import 'package:psalm/player/transport.dart';

// The sleep timer, the sleep phase and the alarm events of the state machine (docs/spec-sleep-and-alarm.md, E1-E3).

const _now = 1000000;
const _dur = 60000;
const _env = Env(hasBackend: true, hasSource: true);
const _open = SleepState(phaseOpen: true);

TrackData _t(int n, {int? part, int len = 60000}) => TrackData(disc: 1, number: n, title: 'T$n', lengthMs: len, partId: part, itemId: '7');

/// A book of the server: three tracks (part ids 11, 12, 13).
final _server = LibraryItemData(id: '7', title: 'Book', kind: 'audiobook', tracks: [_t(1, part: 11), _t(2, part: 12), _t(3, part: 13)]);

/// A second book of the server.
final _other = LibraryItemData(id: '9', title: 'Other', kind: 'audiobook', tracks: [_t(1, part: 21)]);

Core _c(LibraryItemData? b, {int index = 0, int pos = 0, String? loaded, SleepState sleep = const SleepState()}) =>
    Core(book: b, trackIndex: index, positionMs: pos, loadedKey: loaded, env: _env, lastReportMs: _now, lastWrittenMs: _now, sleep: sleep);

Observation _obs(int pos, [BackendState s = BackendState.playing]) => Observation(positionMs: pos, state: s);

SleepState _timer(int endsAt, {bool open = true}) => SleepState(endsAtMs: endsAt, phaseOpen: open);

void main() {
  group('sleep timer start and cancel', () {
    test('the timer opens the phase at the place, and sets the end of the timer', () {
      final r = transition(Playing(_c(_server, pos: 9000, loaded: '7:0')), const SleepTimerStart(_now, _dur));
      expect(r.state, isA<Playing>());
      expect(r.state.core.sleep.endsAtMs, _now + _dur);
      expect(r.state.core.sleep.phaseOpen, isTrue);
      expect(r.effects, contains(const StartSleepPhase('7', 11, 9000, _now)));
    });

    test('a second timer while the phase is open moves the end only; no second phase starts', () {
      final first = transition(Paused(_c(_server, loaded: '7:0')), const SleepTimerStart(_now, _dur));
      final second = transition(first.state, const SleepTimerStart(_now + 1000, _dur));
      expect(second.state.core.sleep.endsAtMs, _now + 1000 + _dur);
      expect(second.effects.whereType<StartSleepPhase>(), isEmpty);
    });

    test('the timer stops the playback of every kind: a radio station and a podcast too', () {
      final radio = LibraryItemData(
        id: 'r1',
        title: 'Station',
        kind: 'radio',
        tracks: [TrackData(disc: 1, number: 1, title: 'Live', lengthMs: 60000, itemId: 'r1', url: 'https://radio.example/stream')],
      );
      final podcast = LibraryItemData(id: 'pod1', title: 'Show', kind: 'podcast', tracks: [_t(1, part: 31)]);
      for (final item in [radio, podcast]) {
        final started = transition(Playing(_c(item, loaded: '${item.id}:0')), const SleepTimerStart(_now, _dur));
        expect(started.state.core.sleep.endsAtMs, _now + _dur, reason: item.kind);
        final r = transition(started.state, Tick(_now + _dur, _obs(20000)));
        expect(r.effects, contains(const PausePlayback()), reason: item.kind);
        expect(r.state, isA<Paused>(), reason: item.kind);
      }
    });

    test('a timer without a book does nothing', () {
      final s = Idle(_c(null));
      final r = transition(s, const SleepTimerStart(_now, _dur));
      expect(r.state, same(s));
      expect(r.effects, isEmpty);
    });

    test('cancel takes the timer off; the phase stays open; the old end passes without a stop', () {
      final s = Playing(_c(_server, loaded: '7:0', sleep: _timer(_now + _dur)));
      final c = transition(s, const SleepTimerCancel(_now + 1000));
      expect(c.state.core.sleep.endsAtMs, isNull);
      expect(c.state.core.sleep.phaseOpen, isTrue);
      expect(c.effects.whereType<EndSleepPhase>(), isEmpty);
      final later = transition(c.state, Tick(_now + _dur + 1, _obs(1000)));
      expect(later.state, isA<Playing>());
    });

    test('cancel without a timer is a no-op', () {
      final s = Playing(_c(_server, loaded: '7:0', sleep: _open));
      final r = transition(s, const SleepTimerCancel(_now));
      expect(r.state, same(s));
      expect(r.effects, isEmpty);
    });
  });

  group('sleep timer runs out', () {
    test('while playing: the playback stops, the place is reported, the phase stays open', () {
      final s = Playing(_c(_server, pos: 20000, loaded: '7:0', sleep: _timer(_now + _dur)));
      expect(transition(s, Tick(_now + _dur - 1, _obs(20000))).state, isA<Playing>(), reason: 'one ms before the end');
      final r = transition(s, Tick(_now + _dur, _obs(20500)));
      expect(r.state, isA<Paused>());
      expect(r.effects, containsAll(<Effect>[const StopTick(), const PausePlayback()]));
      expect(r.effects.whereType<SaveProgress>().single.positionMs, 20000);
      expect(r.effects.whereType<EndSleepPhase>(), isEmpty);
      expect(r.state.core.sleep.phaseOpen, isTrue);
      expect(r.state.core.sleep.endsAtMs, isNull);
    });

    test('while paused: nothing stops it on the clock (no ticks), but the next play is refused at once', () {
      final paused = Paused(_c(_server, pos: 20000, loaded: '7:0', sleep: _timer(_now + _dur)));
      for (final e in <EngineEvent>[const UserToggle(_now + _dur + 5000), const UserPlay(_now + _dur + 5000)]) {
        final r = transition(paused, e);
        expect(r.state, isA<Paused>(), reason: '${e.runtimeType}');
        expect(r.effects.whereType<StartPlayback>(), isEmpty, reason: '${e.runtimeType}');
        expect(r.state.core.sleep.endsAtMs, isNull, reason: '${e.runtimeType}');
        expect(r.state.core.sleep.phaseOpen, isTrue, reason: '${e.runtimeType}');
      }
    });

    test('while paused, a play before the end starts the playback and the timer runs on (E3)', () {
      final paused = Paused(_c(_server, pos: 20000, loaded: '7:0', sleep: _timer(_now + _dur)));
      final r = transition(paused, const UserToggle(_now + 1000));
      expect(r.state, isA<Playing>());
      expect(r.effects, contains(const StartPlayback()));
      expect(r.state.core.sleep.endsAtMs, _now + _dur);
    });

    test('the timer keeps running through a pause (E3): the end is not moved', () {
      final s = Playing(_c(_server, pos: 20000, loaded: '7:0', sleep: _timer(_now + _dur)));
      final paused = transition(s, const UserToggle(_now + 10000));
      expect(paused.state, isA<Paused>());
      expect(paused.state.core.sleep.endsAtMs, _now + _dur);
    });

    test('a file that arrives after the end starts paused', () {
      final loading = Loading(_c(_server, sleep: _timer(_now)), wantPlay: true, reason: LoadReason.open);
      final r = transition(loading, const BackendLoaded(_now + 2000, '7:0'));
      expect(r.state, isA<Paused>());
      expect(r.effects, [const PausePlayback(), const EmitSnapshot()]);
      expect(r.state.core.sleep.endsAtMs, isNull);
      expect(r.state.core.sleep.phaseOpen, isTrue);
    });
  });

  group('snooze and the alarm', () {
    test('a snooze stops the playback and keeps the phase open; the next ring is not computed here', () {
      final s = Playing(_c(_server, pos: 30000, loaded: '7:0', sleep: _open));
      final r = transition(s, const AlarmSnooze(_now, 540));
      expect(r.state, isA<Paused>());
      expect(r.effects, contains(const PausePlayback()));
      expect(r.effects.whereType<EndSleepPhase>(), isEmpty);
      expect(r.state.core.sleep.phaseOpen, isTrue);
    });

    test('a snooze while nothing plays is a no-op', () {
      final s = Paused(_c(_server, loaded: '7:0', sleep: _open));
      final r = transition(s, const AlarmSnooze(_now, 540));
      expect(r.state, same(s));
      expect(r.effects, isEmpty);
    });

    test('a ring plays the open book, takes the timer off and keeps the phase open', () {
      final s = Paused(_c(_server, pos: 4000, loaded: '7:0', sleep: _timer(_now + _dur)));
      final r = transition(s, const AlarmRing(_now, 3));
      expect(r.state, isA<Playing>());
      expect(r.effects, contains(const StartPlayback()));
      expect(r.state.core.sleep.endsAtMs, isNull);
      expect(r.state.core.sleep.phaseOpen, isTrue);
    });

    test('a ring while playing, or without a book, is a no-op', () {
      final playing = Playing(_c(_server, loaded: '7:0'));
      expect(transition(playing, const AlarmRing(_now, 3)).state, same(playing));
      final idle = Idle(_c(null));
      expect(transition(idle, const AlarmRing(_now, 3)).state, same(idle));
    });

    test('switching the alarm off closes the phase with alarm at the place and stops the playback', () {
      final s = Playing(_c(_server, pos: 30000, loaded: '7:0', sleep: _timer(_now + _dur)));
      final r = transition(s, const AlarmOff(_now + 5000));
      expect(r.state, isA<Paused>());
      expect(r.effects, containsAll(<Effect>[const EndSleepPhase(_now + 5000, 11, 30000, SleepEndReason.alarm), const PausePlayback()]));
      expect(r.state.core.sleep.phaseOpen, isFalse);
      expect(r.state.core.sleep.endsAtMs, isNull);
    });

    test('switching the alarm off while paused closes the phase without a playback call', () {
      final s = Paused(_c(_server, pos: 30000, loaded: '7:0', sleep: _open));
      final r = transition(s, const AlarmOff(_now));
      expect(r.effects, [const EndSleepPhase(_now, 11, 30000, SleepEndReason.alarm), const EmitSnapshot()]);
      expect(r.state.core.sleep.phaseOpen, isFalse);
    });

    test('switching the alarm off with no open phase, while paused, is a no-op', () {
      final s = Paused(_c(_server, loaded: '7:0'));
      expect(transition(s, const AlarmOff(_now)).state, same(s));
    });
  });

  group('the counting gate', () {
    test('a heard mark during an open phase is not given on; without the phase it is', () {
      final inPhase = Playing(_c(_server, pos: 58000, loaded: '7:0', sleep: _open));
      final heardInPhase = transition(inPhase, Tick(_now, _obs(58500)));
      expect(heardInPhase.effects.whereType<MarkHeard>(), isEmpty);
      expect(heardInPhase.state.core.heard, isEmpty);

      final plain = Playing(_c(_server, pos: 58000, loaded: '7:0'));
      final heard = transition(plain, Tick(_now, _obs(58500)));
      expect(heard.effects, contains(const MarkHeard('7', 0)));
    });

    test('a track played to its end during an open phase is not a play; the progress still goes', () {
      final inPhase = Playing(_c(_server, loaded: '7:0', sleep: _open));
      final r = transition(inPhase, Tick(_now, _obs(60000, BackendState.ended)));
      expect(r.effects.whereType<TrackEnded>(), isEmpty);
      expect(r.effects.whereType<SaveProgress>().any((p) => p.finished), isTrue);

      final plain = Playing(_c(_server, loaded: '7:0'));
      expect(transition(plain, Tick(_now, _obs(60000, BackendState.ended))).effects, contains(const TrackEnded('7', 0)));
    });

    test('a track that ends in an open phase, with the next one queued, is not counted either', () {
      final inPhase = Playing(_c(_server, pos: 58000, loaded: '7:0', sleep: _open));
      final r = transition(inPhase, Tick(_now, _obs(58500)));
      expect(r.effects.whereType<MarkHeard>(), isEmpty);
    });
  });

  group('the phase ends by the book, the user or the exit', () {
    test('the end of the book closes the phase with end_of_book at the end', () {
      final s = Playing(_c(_server, index: 2, loaded: '7:2', sleep: _open));
      final r = transition(s, Tick(_now, _obs(60000, BackendState.ended)));
      expect(r.state, isA<Ended>());
      expect(r.effects, contains(const EndSleepPhase(_now, 13, 60000, SleepEndReason.endOfBook)));
      expect(r.state.core.sleep.phaseOpen, isFalse);
    });

    test('a book change closes the phase with user, at the place of the old book, and the timer goes', () {
      final s = Playing(_c(_server, pos: 25000, loaded: '7:0', sleep: _timer(_now + _dur)));
      final r = transition(s, UserOpen(_now + 1000, _other));
      expect(r.effects, contains(const EndSleepPhase(_now + 1000, 11, 25000, SleepEndReason.user)));
      expect(r.state.core.sleep.phaseOpen, isFalse);
      expect(r.state.core.sleep.endsAtMs, isNull);
    });

    test('reopening the same book does not end the phase', () {
      final s = Playing(_c(_server, pos: 25000, loaded: '7:0', sleep: _open));
      final r = transition(s, UserOpen(_now + 1000, _server));
      expect(r.effects.whereType<EndSleepPhase>(), isEmpty);
      expect(r.state.core.sleep.phaseOpen, isTrue);
    });

    test('taking the book away (SetPlace clear) closes the phase with user', () {
      final s = Paused(_c(_server, pos: 12000, loaded: '7:0', sleep: _open));
      final r = transition(s, const SetPlace(_now, clearItem: true));
      expect(r.state, isA<Idle>());
      expect(r.effects, contains(const EndSleepPhase(_now, 11, 12000, SleepEndReason.user)));
    });

    test('exit (dispose) closes the phase with exit, and the machine is closed', () {
      final s = Playing(_c(_server, pos: 25000, loaded: '7:0', sleep: _open));
      final r = transition(s, const Dispose(_now + 2000));
      expect(r.state, isA<Closed>());
      expect(r.effects, contains(const EndSleepPhase(_now + 2000, 11, 25000, SleepEndReason.exit)));
    });

    test('the wire names of the end reasons are the ones of the server', () {
      expect({for (final r in SleepEndReason.values) r.name: r.wire}, {
        'user': 'user',
        'endOfBook': 'end_of_book',
        'exit': 'exit',
        'alarm': 'alarm',
      });
    });
  });
}
