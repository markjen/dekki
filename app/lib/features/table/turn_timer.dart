import 'dart:async';

import 'package:material_ui/material_ui.dart';

/// Formats the time left on a turn deadline as a countdown label.
///
/// Rounds up to the next whole second, so a deadline 60 seconds out reads
/// `1:00 left` even a few milliseconds later. A deadline that has passed
/// reads `Time's up`: the timeout delivery may still be in flight, so the
/// caller keeps showing the label rather than clearing the timer.
String formatTurnRemaining(Duration remaining) {
  if (remaining <= Duration.zero) {
    return "Time's up";
  }
  final seconds =
      (remaining.inMicroseconds - 1) ~/ Duration.microsecondsPerSecond + 1;
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  if (minutes < 60) {
    return '$minutes:${rest.toString().padLeft(2, '0')} left';
  }
  final hours = minutes ~/ 60;
  final restMinutes = minutes % 60;
  return '$hours:${restMinutes.toString().padLeft(2, '0')}:${rest.toString().padLeft(2, '0')} left';
}

/// Spells the time left on a turn deadline out for a screen reader
/// (#115): `Time left to act: 1 minute 30 seconds`, with the same
/// round-up as [formatTurnRemaining] so the two never disagree. A
/// deadline that has passed reads `Time's up`, as the visible label
/// does. The visible `1:30 left` carries no context and reads as a
/// bare clock time, so the timer announces this instead.
String describeTurnRemaining(Duration remaining) {
  if (remaining <= Duration.zero) {
    return "Time's up";
  }
  final totalSeconds =
      (remaining.inMicroseconds - 1) ~/ Duration.microsecondsPerSecond + 1;
  final hours = totalSeconds ~/ 3600;
  final minutes = (totalSeconds % 3600) ~/ 60;
  final seconds = totalSeconds % 60;
  String part(int value, String unit) => '$value $unit${value == 1 ? '' : 's'}';
  final parts = [
    if (hours > 0) part(hours, 'hour'),
    if (minutes > 0) part(minutes, 'minute'),
    if (seconds > 0) part(seconds, 'second'),
  ];
  return 'Time left to act: ${parts.join(' ')}';
}

/// A ticking countdown for the acting member's turn deadline (#231).
///
/// The parent renders this only when the hand carries
/// `turn_deadline_unix_ms`; absence means no turn timer is running and
/// nothing renders at all. The label re-reads the clock every second and
/// freezes at `Time's up` once the deadline passes.
///
/// `clock` is the source of the current time and defaults to
/// [DateTime.now]. Tests pass a controllable clock: widget tests advance
/// fake async time for timers but not the wall clock, so the countdown
/// would otherwise never move under test.
class TurnTimer extends StatefulWidget {
  const TurnTimer({required this.deadline, this.clock, super.key});

  /// The turn deadline.
  final DateTime deadline;

  /// Current-time source; defaults to [DateTime.now].
  final DateTime Function()? clock;

  @override
  State<TurnTimer> createState() => _TurnTimerState();
}

class _TurnTimerState extends State<TurnTimer> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _restartTicker();
  }

  @override
  void didUpdateWidget(TurnTimer oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.deadline != oldWidget.deadline ||
        widget.clock != oldWidget.clock) {
      _restartTicker();
    }
  }

  DateTime _now() => widget.clock?.call() ?? DateTime.now();

  void _restartTicker() {
    _timer?.cancel();
    if (!widget.deadline.isAfter(_now())) {
      return;
    }
    _timer = Timer.periodic(const Duration(seconds: 1), (timer) {
      if (!widget.deadline.isAfter(_now())) {
        timer.cancel();
      }
      setState(() {});
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final remaining = widget.deadline.difference(_now());
    // Screen readers get the spelled-out label, not the bare visible
    // countdown (#115). While ticking this is deliberately not a live
    // region — announcing every second would talk over the hand — so
    // the time is there on demand; expiry is the one transition that
    // announces, by becoming a live region as it lands on "Time's up".
    return Semantics(
      container: true,
      liveRegion: remaining <= Duration.zero,
      label: describeTurnRemaining(remaining),
      child: ExcludeSemantics(
        child: Text(
          formatTurnRemaining(remaining),
          style: Theme.of(context).textTheme.bodyMedium,
        ),
      ),
    );
  }
}
