/// Join a nearby table: find the host by its local code, confirm the
/// pairing code on both screens, pair, then join with the table's
/// invite code (#111).
///
/// The steps follow `docs/user-flows.md` (Nearby sharing): the player
/// types the local code shown on the host, the page browses the LAN
/// and lists every host advertising that code, and tapping one shows
/// the host name and the six-digit pairing code. The player types the
/// code the host screen shows; a match pairs, a mismatch stops pairing
/// with that host. Discovery is never trusted on its own, so the
/// pairing check is required for every discovered host.
///
/// Once paired, [onPaired] receives the host's join client. By default
/// the page replaces itself with the join screen backed by the paired
/// host ([LocalInviteServices]), so preview, display name and retries
/// behave as they do online, and a successful join lands in the lobby
/// over the local host (#575) when [NearbyJoinPage.liveTableBuilderFor]
/// is wired.
///
/// The QR path ([NearbyQrPath]) skips discovery and the pairing-code
/// check: the QR carries the host address, its fingerprint and the
/// local code, and the pinned fingerprint is what authenticates the
/// host. The scan button shows on the first step and on the fallback
/// screens.
///
/// When the device cannot browse the LAN (no permission, or no
/// platform browser), the page explains it and points to the QR path.
/// When browsing finds no host advertising the typed code within
/// [NearbyJoinPage.searchTimeout] — client isolation on the access
/// point, a different network, or a wrong code — the page says so and
/// offers the QR path and a retry instead of spinning forever;
/// browsing continues, so a host that appears late still lists.
library;

import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../join/invite_code.dart';
import '../join/join_page.dart';
import '../table/live_table.dart' show LiveTableBuilder;
import 'local_invite_services.dart';
import 'pairing/discovery.dart';
import 'pairing/local_join.dart';
import 'pairing/local_pairing_service.dart';
import 'pairing/qr_payload.dart';

/// Thrown into a [LocalHostBrowser] stream when the platform refused
/// local network access.
final class LocalDiscoveryDenied implements Exception {
  /// Creates the error.
  const LocalDiscoveryDenied();
}

/// A [LocalHostBrowser] for devices with no platform browser: it
/// reports discovery as unavailable.
final class UnavailableLocalHostBrowser implements LocalHostBrowser {
  /// Creates the browser.
  const UnavailableLocalHostBrowser();

  @override
  Stream<LocalServiceRecord> browse() =>
      Stream.error(UnsupportedError('local discovery is not available'));
}

/// Builds the pairing attempt for a discovered host.
typedef LocalPairingFactory = LocalPairingService Function(
  DiscoveredLocalHost host,
);

/// Builds the join client for a host once it is paired.
typedef LocalJoinFactory = LocalJoinService Function(DiscoveredLocalHost host);

/// Thrown by a [LocalQrScan] when the platform refused camera access.
final class LocalQrCameraDenied implements Exception {
  /// Creates the error.
  const LocalQrCameraDenied();
}

/// Opens the camera and returns the first QR string it reads, or null
/// when the player closes the scanner.
///
/// Throws [LocalQrCameraDenied] when camera access is refused, and any
/// other error when the device has no usable scanner.
typedef LocalQrScan = Future<String?> Function(BuildContext context);

/// The QR trust path: scan, pair with the pinned fingerprint, join.
final class NearbyQrPath {
  /// Creates the path.
  const NearbyQrPath({
    required this.scan,
    required this.pairingFor,
    required this.joinFor,
  });

  /// Reads a QR string from the camera.
  final LocalQrScan scan;

  /// Starts a pairing attempt with the scanned host (see
  /// [pairingFromQr]).
  final LocalPairingService Function(LocalPairQrPayload payload) pairingFor;

  /// The join client for the scanned host once it is paired.
  final LocalJoinService Function(LocalPairQrPayload payload) joinFor;
}

/// Finds, verifies and pairs with a nearby host.
class NearbyJoinPage extends StatefulWidget {
  const NearbyJoinPage({
    required this.browser,
    required this.pairingFor,
    required this.joinFor,
    this.onPaired,
    this.qr,
    this.liveTableBuilderFor,
    this.searchTimeout = const Duration(seconds: 15),
    super.key,
  });

  /// The platform LAN browser.
  final LocalHostBrowser browser;

  /// Starts a pairing attempt with a host.
  final LocalPairingFactory pairingFor;

  /// The join client for a paired host.
  final LocalJoinFactory joinFor;

  /// Called once pairing succeeds. Defaults to replacing this page
  /// with the join screen for the paired host.
  final ValueChanged<LocalJoinService>? onPaired;

  /// The QR path, or null when the device has no scanner.
  final NearbyQrPath? qr;

  /// Builds the lobby page over the paired host once the join
  /// succeeds (#575). Null keeps the join confirmation landing
  /// (unit tests).
  final LiveTableBuilder Function(LocalJoinService join)? liveTableBuilderFor;

  /// How long to look for a host advertising the typed code before
  /// showing the no-host fallback (client isolation, another network,
  /// or a wrong code). Browsing continues past it.
  final Duration searchTimeout;

  @override
  State<NearbyJoinPage> createState() => _NearbyJoinPageState();
}

enum _Step { code, searching, confirm, unavailable, denied }

class _NearbyJoinPageState extends State<NearbyJoinPage> {
  final _codeController = TextEditingController();
  final _sasController = TextEditingController();
  final _records = <LocalServiceRecord>[];
  StreamSubscription<LocalServiceRecord>? _subscription;
  Timer? _searchTimer;
  bool _searchTimedOut = false;

  _Step _step = _Step.code;
  String? _code;
  bool _formatError = false;
  String? _message;
  bool _busy = false;

  DiscoveredLocalHost? _host;
  LocalPairingService? _pairing;
  String? _sas;

  List<DiscoveredLocalHost> get _matches {
    final code = _code;
    return code == null ? const [] : hostsForCode(_records, code);
  }

  @override
  void dispose() {
    _searchTimer?.cancel();
    unawaited(_subscription?.cancel());
    _pairing?.close();
    _codeController.dispose();
    _sasController.dispose();
    super.dispose();
  }

  void _search() {
    final code = normalizeInviteCode(_codeController.text);
    if (code == null) {
      setState(() => _formatError = true);
      return;
    }
    unawaited(_subscription?.cancel());
    _searchTimer?.cancel();
    _records.clear();
    setState(() {
      _code = code;
      _formatError = false;
      _message = null;
      _searchTimedOut = false;
      _step = _Step.searching;
    });
    _searchTimer = Timer(widget.searchTimeout, () {
      if (!mounted || _step != _Step.searching || _matches.isNotEmpty) {
        return;
      }
      setState(() => _searchTimedOut = true);
    });
    _subscription = widget.browser.browse().listen(
      (record) => setState(() {
        _records.add(record);
        if (_matches.isNotEmpty) {
          _searchTimer?.cancel();
          _searchTimedOut = false;
        }
      }),
      onError: (Object error) {
        // Only the searching step falls back: a late discovery error
        // must not yank the player off the code step they returned
        // to, or off a pairing confirmation for a host already
        // found.
        if (!mounted || _step != _Step.searching) return;
        _searchTimer?.cancel();
        setState(() {
          _step = error is LocalDiscoveryDenied
              ? _Step.denied
              : _Step.unavailable;
        });
      },
    );
  }

  /// Actually stops browsing: leaving the subscription live keeps
  /// the platform discovery running and lets a late error or record
  /// from the abandoned search reach the next step. Every exit from
  /// the search — Back, Change code, a QR outcome, pairing — goes
  /// through here; closing the scanner is not an exit, so browsing
  /// continues behind the fallback and a late host still lists.
  void _cancelBrowse() {
    _searchTimer?.cancel();
    unawaited(_subscription?.cancel());
    _subscription = null;
  }

  void _stopSearching(_Step step) {
    _cancelBrowse();
    setState(() {
      _message = null;
      _searchTimedOut = false;
      _step = step;
    });
  }

  Future<void> _choose(DiscoveredLocalHost host) async {
    _searchTimer?.cancel();
    _pairing?.close();
    final pairing = widget.pairingFor(host);
    setState(() {
      _host = host;
      _pairing = pairing;
      _sas = null;
      _message = null;
      _busy = true;
      _sasController.clear();
      _step = _Step.confirm;
    });
    try {
      final sas = await pairing.fetchSas();
      // A cancelled attempt (or one replaced by choosing another
      // host) must not resurrect its SAS or yank the player off
      // the list when it finally answers or fails.
      if (!mounted || _pairing != pairing) return;
      setState(() {
        _sas = sas;
        _busy = false;
      });
    } on LocalPairingException catch (error) {
      if (!mounted || _pairing != pairing) return;
      _backToList(_pairingMessage(error.failure));
    } catch (_) {
      // fetchSas() can also throw FormatException when the host serves
      // malformed JSON or non-UTF-8 in /local/v1/info; that is an
      // unhandled async error here unless caught, so fall back the same
      // way as an unexpected pairing failure.
      if (!mounted || _pairing != pairing) return;
      _backToList(_pairingMessage(LocalPairingFailure.unexpected));
    }
  }

  Future<void> _confirm() async {
    final pairing = _pairing;
    final host = _host;
    final code = _code;
    if (pairing == null || host == null || code == null) return;
    if (!pairing.confirmSas(_sasController.text)) {
      _backToList(
        'The pairing codes do not match. Pairing with this host stopped.',
      );
      return;
    }
    setState(() => _busy = true);
    try {
      await pairing.pair(code: code);
    } on LocalPairingException catch (error) {
      if (!mounted) return;
      _backToList(_pairingMessage(error.failure));
      return;
    } catch (_) {
      // pair() can also throw FormatException when the host serves
      // malformed JSON or non-UTF-8 in /local/v1/pair; fall back the
      // same way as an unexpected pairing failure.
      if (!mounted) return;
      _backToList(_pairingMessage(LocalPairingFailure.unexpected));
      return;
    }
    if (!mounted) return;
    await _joinWith(widget.joinFor(host));
  }

  Future<void> _scan() async {
    final qr = widget.qr;
    if (qr == null || _busy) return;
    final String? raw;
    try {
      raw = await qr.scan(context);
    } on LocalQrCameraDenied {
      if (!mounted) return;
      _showQrMessage(
        'Dekki needs camera access to scan the code. Allow it in Settings, '
        'or type the host code instead.',
      );
      return;
    } catch (_) {
      if (!mounted) return;
      _showQrMessage(
        'This device cannot scan codes. Type the host code instead.',
      );
      return;
    }
    if (!mounted || raw == null) return;
    final LocalPairQrPayload payload;
    try {
      payload = LocalPairQrPayload.decode(raw);
    } on FormatException {
      _showQrMessage(
        'That QR code is not a Dekki table code. Scan the code on the host.',
      );
      return;
    }
    _pairing?.close();
    final pairing = qr.pairingFor(payload);
    setState(() {
      _pairing = pairing;
      _busy = true;
      _message = null;
    });
    try {
      await pairing.pair(code: payload.code);
    } on LocalPairingException catch (error) {
      if (!mounted) return;
      _showQrMessage(_pairingMessage(error.failure));
      return;
    } catch (_) {
      if (!mounted) return;
      _showQrMessage(_pairingMessage(LocalPairingFailure.unexpected));
      return;
    }
    if (!mounted) return;
    setState(() => _busy = false);
    await _joinWith(qr.joinFor(payload));
  }

  void _showQrMessage(String message) {
    // A QR failure returns to the code step, leaving any search
    // behind: stop browsing, as Back and Change code do, instead
    // of leaving platform discovery running unseen.
    _cancelBrowse();
    _pairing?.close();
    setState(() {
      _pairing = null;
      _busy = false;
      _message = message;
      _step = _Step.code;
    });
  }

  Future<void> _joinWith(LocalJoinService join) async {
    // Paired: discovery has done its job and must not keep running
    // behind the join screen.
    _cancelBrowse();
    final onPaired = widget.onPaired;
    if (onPaired != null) {
      onPaired(join);
      return;
    }
    await Navigator.of(context).pushReplacement(
      MaterialPageRoute<void>(
        builder: (_) => JoinPage(
          inviteResolver: LocalInviteServices(join),
          tableJoiner: LocalInviteServices(join),
          liveTableBuilder: widget.liveTableBuilderFor?.call(join),
          isNearby: true,
        ),
      ),
    );
  }

  void _backToList(String message) {
    _pairing?.close();
    setState(() {
      _pairing = null;
      _host = null;
      _sas = null;
      _busy = false;
      _message = message;
      _step = _Step.searching;
    });
  }

  static String _pairingMessage(LocalPairingFailure failure) =>
      switch (failure) {
        LocalPairingFailure.wrongFingerprint =>
          'This host could not prove who it is. Pairing stopped.',
        LocalPairingFailure.sasMismatch || LocalPairingFailure.aborted =>
          'The pairing codes do not match. Pairing with this host stopped.',
        LocalPairingFailure.wrongCode =>
          'The host did not accept that code. Check the code on the host.',
        LocalPairingFailure.locked =>
          'Too many tries. Wait a while, then try again.',
        LocalPairingFailure.network =>
          'Could not reach the host. Check that you are on the same network.',
        LocalPairingFailure.unexpected => 'Pairing failed. Try again.',
      };

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Join a nearby table')),
    body: SafeArea(
      child: ListView(
        // A new step (or the no-host fallback, or a late host) starts
        // at the top instead of keeping the previous step's scroll.
        key: ValueKey((_step, _searchTimedOut, _matches.isNotEmpty)),
        padding: const EdgeInsets.all(16),
        children: switch (_step) {
          _Step.code => _codeStep(),
          _Step.searching => _searchingStep(context),
          _Step.confirm => _confirmStep(context),
          _Step.unavailable => _fallbackStep(
            'This device cannot look for nearby tables.',
          ),
          _Step.denied => _fallbackStep(
            'Dekki needs permission to find devices on your local network. '
            'Allow it in Settings, then try again.',
          ),
        },
      ),
    ),
  );

  List<Widget> _codeStep() => [
    if (_message case final message?) ...[
      // A live region, not plain text: a QR or pairing failure
      // lands here without moving focus, so a screen reader
      // otherwise never hears it (#115).
      Semantics(
        container: true,
        liveRegion: true,
        child: Text(
          message,
          key: const ValueKey('nearby-message'),
          style: TextStyle(color: Theme.of(context).colorScheme.error),
        ),
      ),
      const SizedBox(height: 12),
    ],
    // A heading, so screen-reader heading navigation can reach
    // the step (#115), as on the Join form.
    Semantics(
      container: true,
      header: true,
      child: const Text('Enter the code shown on the host device.'),
    ),
    const SizedBox(height: 16),
    // Live region only while the field carries an error: the
    // rejection appears without focus moving off the button, so
    // it must announce (#115); editing clears the error, so
    // typing is never announced.
    Semantics(
      container: true,
      liveRegion: _formatError,
      child: TextField(
        key: const ValueKey('nearby-code'),
        controller: _codeController,
        decoration: InputDecoration(
          labelText: 'Host code',
          errorText: _formatError ? 'Enter the 8-character code' : null,
        ),
        textCapitalization: TextCapitalization.characters,
        onChanged: (_) {
          if (_formatError) setState(() => _formatError = false);
        },
        onSubmitted: (_) => _search(),
      ),
    ),
    const SizedBox(height: 16),
    // Busy status live region, as on the Join form (#115): QR
    // pairing disables both buttons with no other sign, so the
    // status node exists only while busy and announces
    // "Pairing…". It is not a second button stop: the disabled
    // button inside stays the only button node.
    Semantics(
      container: _busy,
      liveRegion: _busy,
      label: _busy ? 'Pairing…' : null,
      child: FilledButton(
        onPressed: _busy ? null : _search,
        child: const Text('Find table'),
      ),
    ),
    ..._scanButton(),
  ];

  List<Widget> _scanButton() => [
    if (widget.qr != null) ...[
      const SizedBox(height: 8),
      OutlinedButton.icon(
        key: const ValueKey('nearby-scan'),
        onPressed: _busy ? null : () => unawaited(_scan()),
        icon: const Icon(Icons.qr_code_scanner),
        label: const Text('Scan QR code'),
      ),
    ],
  ];

  List<Widget> _searchingStep(BuildContext context) {
    final matches = _matches;
    return [
      // A live region, not plain text: this step replaces the code
      // entry without moving focus, so a screen reader otherwise
      // never hears that the search started (#115). The spinner
      // below carries no semantics of its own. The announcement
      // spells the code group by group — the bare token is read
      // as a word, so a listener cannot check it against the
      // host screen (#115), as on the Nearby share page. The
      // visible line keeps the bare code.
      Semantics(
        container: true,
        liveRegion: true,
        label:
            'Looking for ${spelledInviteCode(_code ?? '')} '
            'on this network…',
        excludeSemantics: true,
        child: Text('Looking for $_code on this network…'),
      ),
      if (_message case final message?) ...[
        const SizedBox(height: 12),
        // A live region, as on the code step: pairing failures
        // return here without moving focus (#115).
        Semantics(
          container: true,
          liveRegion: true,
          child: Text(
            message,
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        ),
      ],
      const SizedBox(height: 16),
      if (matches.isEmpty && _searchTimedOut) ...[
        // A live region: the fallback replaces the spinner after
        // the timeout without moving focus, so it must announce
        // itself (#115).
        Semantics(
          container: true,
          liveRegion: true,
          child: const Text(
            'No nearby table is showing this code. Check the code on '
            'the host, and that both devices are on the same Wi-Fi — '
            'some networks keep devices apart (client isolation), so '
            'nearby tables cannot see each other.',
            key: ValueKey('nearby-no-host'),
          ),
        ),
        ..._scanButton(),
        const SizedBox(height: 8),
        FilledButton(
          key: const ValueKey('nearby-retry'),
          onPressed: _search,
          child: const Text('Try again'),
        ),
      ] else if (matches.isEmpty)
        const Center(child: CircularProgressIndicator())
      else ...[
        if (matches.length > 1)
          const Padding(
            padding: EdgeInsets.only(bottom: 8),
            child: Text(
              'More than one device shows this code. '
              'Check the pairing code to find the right one.',
            ),
          ),
        for (final host in matches)
          ListTile(
            key: ValueKey('nearby-host-${host.fingerprint}'),
            title: Text(host.name),
            subtitle: Text(host.endpoint.authority),
            trailing: const Icon(Icons.chevron_right),
            onTap: () => unawaited(_choose(host)),
          ),
      ],
      const SizedBox(height: 16),
      TextButton(
        onPressed: () => _stopSearching(_Step.code),
        child: const Text('Change code'),
      ),
    ];
  }

  List<Widget> _confirmStep(BuildContext context) {
    final sas = _sas;
    return [
      // A heading, so heading navigation reaches the host being
      // confirmed (#115), as on the code step.
      Semantics(
        container: true,
        header: true,
        child: Text(
          _host?.name ?? '',
          style: Theme.of(context).textTheme.titleLarge,
        ),
      ),
      const SizedBox(height: 16),
      if (sas == null) ...[
        // Named live region, not a bare spinner: there is no visible
        // text while the host answers, so a screen reader otherwise
        // hears only the host name above (#115).
        Center(
          child: Semantics(
            container: true,
            liveRegion: true,
            label:
                'Waiting for the pairing code from '
                '${_host?.name ?? 'the host'}',
            excludeSemantics: true,
            child: const CircularProgressIndicator(),
          ),
        ),
        const SizedBox(height: 16),
        // A way back while the host answers: nothing bounds the
        // wait, so a host that hangs must not trap the player on
        // the spinner. Cancelling closes the attempt and returns
        // to the list; browsing continues behind it, and the
        // abandoned attempt's late answer is ignored.
        TextButton(
          onPressed: () => _backToList('Pairing cancelled.'),
          child: const Text('Cancel'),
        ),
      ] else ...[
        const Text('This device shows the pairing code'),
        const SizedBox(height: 8),
        Text(
          sas,
          key: const ValueKey('nearby-sas'),
          style: Theme.of(context).textTheme.headlineMedium,
          // Spelled digit by digit, group by group: the bare
          // `NNN-NNN` is read as numbers, so a listener cannot
          // compare it against the host screen group by group
          // (#115), as with the invite codes. The visible code
          // is unchanged.
          semanticsLabel: spelledInviteCode(sas),
        ),
        const SizedBox(height: 16),
        const Text(
          'Type the pairing code the host shows. If it is different, '
          'do not continue.',
        ),
        const SizedBox(height: 8),
        TextField(
          key: const ValueKey('nearby-sas-input'),
          controller: _sasController,
          keyboardType: TextInputType.number,
          decoration: const InputDecoration(labelText: 'Code on the host'),
          onSubmitted: (_) => unawaited(_confirm()),
        ),
        const SizedBox(height: 16),
        // Busy status live region, as on the code step (#115):
        // pairing disables both buttons with no other sign.
        Semantics(
          container: _busy,
          liveRegion: _busy,
          label: _busy ? 'Pairing…' : null,
          child: FilledButton(
            onPressed: _busy ? null : () => unawaited(_confirm()),
            child: const Text('Pair'),
          ),
        ),
        TextButton(
          onPressed: _busy ? null : () => _backToList('Pairing cancelled.'),
          child: const Text('Cancel'),
        ),
      ],
    ];
  }

  List<Widget> _fallbackStep(String message) => [
    // A live heading: this step replaces the searching step
    // without moving focus, so it must announce itself, and
    // heading navigation must be able to return to it (#115).
    Semantics(
      container: true,
      header: true,
      liveRegion: true,
      child: Text(message),
    ),
    if (widget.qr != null) ...[
      const SizedBox(height: 16),
      const Text(
        'You can still join by scanning the QR code on the host device.',
      ),
      ..._scanButton(),
    ],
    const SizedBox(height: 16),
    TextButton(
      onPressed: () => _stopSearching(_Step.code),
      child: const Text('Back'),
    ),
  ];
}
