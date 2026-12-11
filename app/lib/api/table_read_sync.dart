import 'dart:async';
import 'dart:math';

import 'package:fixnum/fixnum.dart';
import 'package:protobuf/protobuf.dart';

import 'gen/dekki/card/v1/history.pb.dart';
import 'gen/dekki/card/v1/table.pb.dart';

/// The caller's transport distinguishes auth expiry from connection failures.
enum TableReadFailure implements Exception {
  authExpired,
  hostUnavailable,
  unavailable,
}

abstract interface class TableTokenProvider {
  Future<String?> token({required bool refresh});
}

abstract interface class TableReadTransport {
  Future<SessionView> getSession(String sessionId, String? token);

  Future<ReadEventsResponse> readEvents(
    ReadEventsRequest request,
    String? token,
  );

  Future<({Int64 cursor, Int64 version})> readHead(
    String sessionId,
    String? token,
  );
}

enum TablePollMode { lobby, playing, waitingForOpponents }

enum TableConnection { connected, reconnecting, waitingForHost }

final class TablePollIntervals {
  const TablePollIntervals({
    this.lobby = const Duration(seconds: 10),
    this.playing = const Duration(seconds: 2),
    this.waiting = const Duration(seconds: 1),
    this.retry = const Duration(seconds: 2),
    this.retryJitter = const Duration(seconds: 1),
  });

  final Duration lobby;
  final Duration playing;
  final Duration waiting;
  final Duration retry;
  final Duration retryJitter;
}

final class TableReadState {
  const TableReadState._({
    required this.connection,
    required this.cursor,
    this.session,
    this.events = const [],
    this.catchingUp = false,
  });

  final TableConnection connection;
  final Int64 cursor;
  final SessionView? session;

  /// Events accepted on this update, in server order.
  final List<EventView> events;
  final bool catchingUp;

  bool get canAct =>
      session != null && connection == TableConnection.connected && !catchingUp;
}

/// One visibility-aware read stream for an authenticated table.
final class TableReadSync {
  TableReadSync({
    required this.sessionId,
    required this._transport,
    required this._tokens,
    this.intervals = const TablePollIntervals(),
    Random? random,
  }) : _random = random ?? Random();

  final String sessionId;
  final TablePollIntervals intervals;
  final TableReadTransport _transport;
  final TableTokenProvider _tokens;
  final Random _random;
  final _updates = StreamController<TableReadState>.broadcast();
  TableReadState _current = const TableReadState._(
    connection: TableConnection.reconnecting,
    cursor: Int64.ZERO,
  );
  TablePollMode? _mode;
  Timer? _timer;
  ({int generation, Future<void> done})? _inFlight;
  var _generation = 0;
  var _disposed = false;
  var _needsSnapshot = false;

  TableReadState get current => _current;
  Stream<TableReadState> get updates => _updates.stream;

  Future<void> show(TablePollMode mode) {
    if (_disposed) return Future.value();
    if (_mode == null && current.session != null) {
      _publishUnavailable(TableConnection.reconnecting);
    }
    _mode = mode;
    return refresh();
  }

  /// Stops polling and marks the view stale. With [mode], hides only
  /// while that mode is still the active one: when the live page swaps
  /// the lobby and table screens on a phase change, the successor's
  /// [show] runs before the predecessor's dispose, and an unconditional
  /// hide from the predecessor would kill the successor's polling and
  /// leave the swapped-in screen reconnecting with actions paused
  /// (#116).
  void hide([TablePollMode? mode]) {
    if (mode != null && _mode != mode) return;
    _mode = null;
    _generation++;
    _timer?.cancel();
    if (current.connection == TableConnection.connected) {
      _publishUnavailable(TableConnection.reconnecting);
    }
  }

  Future<void> dispose() {
    hide();
    _disposed = true;
    return _updates.close();
  }

  Future<void> refresh() {
    if (_disposed || _mode == null) return Future.value();
    _timer?.cancel();
    final generation = _generation;
    final reading = _inFlight;
    if (reading != null) {
      if (reading.generation == generation) return reading.done;
      return reading.done.then((_) async {
        if (_active(generation)) await refresh();
      });
    }
    final done = _read(generation).whenComplete(() {
      _inFlight = null;
      _schedule();
    });
    _inFlight = (generation: generation, done: done);
    return done;
  }

  /// Mark the current view stale and reload it before continuing event reads.
  Future<void> refetchSnapshot() async {
    if (_disposed) return;
    _generation++;
    _needsSnapshot = true;
    _timer?.cancel();
    _publishUnavailable(TableConnection.reconnecting);
    await refresh();
  }

  bool _active(int generation) => _mode != null && generation == _generation;

  void _schedule() {
    final mode = _mode;
    if (mode == null || _disposed) return;
    final delay = current.connection != TableConnection.connected
        ? intervals.retry +
              Duration(
                milliseconds:
                    (intervals.retryJitter.inMilliseconds *
                            _random.nextDouble())
                        .round(),
              )
        : current.catchingUp
        ? Duration.zero
        : switch (mode) {
            TablePollMode.lobby => intervals.lobby,
            TablePollMode.playing => intervals.playing,
            TablePollMode.waitingForOpponents => intervals.waiting,
          };
    _timer = Timer(delay, () => unawaited(refresh()));
  }

  Future<T?> _authorized<T>(
    int generation,
    Future<T> Function(String?) operation,
  ) async {
    final token = await _tokens.token(refresh: false);
    if (!_active(generation)) return null;
    try {
      return await operation(token);
    } on TableReadFailure catch (failure) {
      if (failure != TableReadFailure.authExpired) rethrow;
      if (!_active(generation)) return null;
      final renewed = await _tokens.token(refresh: true);
      if (!_active(generation)) return null;
      return operation(renewed);
    }
  }

  void _publish(TableReadState next) {
    _current = next;
    _updates.add(next);
  }

  void _publishUnavailable(TableConnection connection) {
    _publish(
      TableReadState._(
        connection: connection,
        session: current.session,
        cursor: current.cursor,
      ),
    );
  }

  SessionView _snapshot(SessionView view) {
    if (view.sessionId != sessionId) {
      throw const FormatException('Snapshot belongs to another session');
    }
    return view.deepCopy()..freeze();
  }

  // Protobuf uint64 values use Int64 storage even above the signed range.
  bool _after(Int64 left, Int64 right) =>
      left.isNegative != right.isNegative ? left.isNegative : left > right;

  Future<void> _read(int generation) async {
    try {
      if (current.session == null || _needsSnapshot) {
        final initial = await _authorized(generation, (token) {
          return _transport.getSession(sessionId, token);
        });
        if (initial == null || !_active(generation)) return;
        final snapshot = _snapshot(initial);
        _needsSnapshot = false;
        _publish(
          TableReadState._(
            connection: TableConnection.reconnecting,
            session: snapshot,
            cursor: initial.eventCursor,
          ),
        );
      }
      var session = current.session!;
      var cursor = current.cursor;
      final requestedCursor = cursor;
      final page = await _authorized(generation, (token) {
        return _transport.readEvents(
          ReadEventsRequest(
            sessionId: sessionId,
            afterCursor: cursor,
            limit: 100,
          ),
          token,
        );
      });
      if (page == null || !_active(generation)) return;

      final events = <EventView>[];
      var catchingUp = page.hasMore;
      if (page.hasResetSnapshot()) {
        session = _snapshot(page.resetSnapshot);
        cursor = session.eventCursor;
      } else {
        for (final event in page.events) {
          if (_after(event.cursor, cursor)) {
            events.add(event.deepCopy()..freeze());
            cursor = event.cursor;
          }
        }
        if (_after(page.nextCursor, cursor)) cursor = page.nextCursor;
        if (page.hasHeadView()) {
          session = _snapshot(page.headView);
          if (_after(session.eventCursor, cursor)) cursor = session.eventCursor;
        } else if (!page.hasMore && events.isEmpty) {
          final head = await _authorized(generation, (token) {
            return _transport.readHead(sessionId, token);
          });
          if (head == null || !_active(generation)) return;
          if (_after(head.cursor, cursor)) {
            catchingUp = true;
          } else if (_after(head.version, session.stateVersion)) {
            final latest = await _authorized(generation, (token) {
              return _transport.getSession(sessionId, token);
            });
            if (latest == null || !_active(generation)) return;
            session = _snapshot(latest);
            if (_after(session.eventCursor, cursor)) {
              cursor = session.eventCursor;
            }
          }
        }
      }

      if (page.hasMore && cursor == requestedCursor) {
        throw const FormatException('Event page did not advance its cursor');
      }
      _publish(
        TableReadState._(
          connection: TableConnection.connected,
          session: session,
          cursor: cursor,
          events: List.unmodifiable(events),
          catchingUp: catchingUp,
        ),
      );
    } on TableReadFailure catch (failure) {
      if (_active(generation)) {
        _publishUnavailable(
          failure == TableReadFailure.hostUnavailable
              ? TableConnection.waitingForHost
              : TableConnection.reconnecting,
        );
      }
    } on FormatException {
      if (_active(generation)) {
        _publishUnavailable(TableConnection.reconnecting);
      }
    }
  }
}
