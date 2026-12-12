import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'api/identity_auth.dart';
import 'app/router.dart';
import 'app_config.dart';
import 'core/core.dart';
import 'features/account/account_auth.dart';
import 'features/account/auth_provider_client.dart';
import 'features/account/delete_account.dart';
import 'features/account/delete_guest_data.dart';
import 'features/account/guest_sign_in_entry.dart';
import 'features/account/post_hand_prompt_scope.dart';
import 'features/account/post_hand_sign_in_banner.dart';
import 'features/account/provider_credential_source.dart';
import 'features/account/sign_in_sheet.dart';
import 'features/history/history_source.dart';
import 'features/home/home_shell.dart';
import 'features/home/recent_tables.dart';
import 'features/join/invite_resolution.dart';
import 'features/join/table_service_invite_services.dart';
import 'features/local/nearby_route.dart';
import 'features/settings/settings.dart';
import 'features/table/live_table.dart';

/// Builds the home shell, rebuilding it whenever [accountController]
/// notifies so the guest sign-in entries track sign-in/sign-out (#88).
///
/// The controller arrives asynchronously, once the stored session is
/// restored, so it starts null in staging and prod. This wrapper
/// keeps a single widget type for the whole life of the app —
/// [Listenable.merge] over zero or one listenable — because switching
/// widget types when the controller arrives would dispose the shell's
/// state: the selected tab would reset to Home and the recent tables
/// would load a second time.
Widget accountAwareHome({
  required Listenable? accountController,
  required WidgetBuilder builder,
}) {
  return ListenableBuilder(
    listenable: Listenable.merge([?accountController]),
    builder: (context, _) => builder(context),
  );
}

/// Root widget for the Dekki Flutter client.
///
/// Uses the Material 3 design system (#51) and exposes the component gallery
/// route in the `dev` flavor only.
class DekkiApp extends StatefulWidget {
  const DekkiApp({
    required this.config,
    this.initialThemeMode = DekkiThemeMode.auto,
    super.key,
  });

  final AppConfig config;
  final DekkiThemeMode initialThemeMode;

  @override
  State<DekkiApp> createState() => _DekkiAppState();
}

class _DekkiAppState extends State<DekkiApp> {
  late DekkiThemeMode _themeMode;
  HoldToPeek _holdToPeek = HoldToPeek.nearby;
  late final SettingsController _settingsController;

  /// Table shown on Home's Table tab; set by Create, Join (including
  /// a `/j/<code>` deep link) and Recent rows, cleared on
  /// Leave/Archive (#541).
  LiveTableHandle? _activeTable;

  /// Create → Nearby and offline Resume (#111, #576), built once per
  /// app run: they share the embedded host runner, which must start
  /// at most once.
  final _nearby = nearbyFlows();

  /// The shared Identity Platform credential (#69): guest sign-in and
  /// Google/Apple upgrade adopt into the same store, so the table
  /// session survives sign-in. Null in dev (fake services).
  IdentityPlatformAuth? _guestAuth;

  /// Accounts controller for the sign-in sheet / Settings row (#88,
  /// #69). Built once the stored session metadata is restored.
  AccountController? _accountController;

  /// Settings account deletion for the signed-in player (#97), built
  /// with [_accountController]: it retains the deletion request ID
  /// across retries for the life of the app, so a retry re-drives the
  /// same request instead of starting a second one.
  AccountDeletionCoordinator? _deletionCoordinator;

  @override
  void initState() {
    super.initState();
    _themeMode = widget.initialThemeMode;
    // Persisted appearance overrides the initial mode once loaded; until
    // then the initial mode applies. The controller keeps the initial
    // preferences when nothing was persisted (or the load fails), so
    // tests and fresh installs are unaffected.
    _settingsController = SettingsController(
      SharedPreferencesSettingsStore(),
      initialPreferences: SettingsPreferences(
        appearance: widget.initialThemeMode,
      ),
    );
    _settingsController.addListener(_onSettingsChanged);
    _settingsController.load();
    if (widget.config.flavor != AppFlavor.dev) {
      final guestAuth = IdentityPlatformAuth(
        apiKey: widget.config.identityApiKey,
      );
      _guestAuth = guestAuth;
      final authClient = IdentityToolkitAccountAuthClient(
        apiKey: widget.config.identityApiKey,
        guestAuth: guestAuth,
        // Platform credential sources (#69): Google (native/GIS)
        // and Apple (native/web). Each answers unavailable until
        // its operator configuration lands, so guest play is
        // unaffected while providers are unconfigured.
        credentialSource: PlatformProviderCredentialSource(
          config: widget.config,
        ),
        requestUri: widget.config.joinLinkBase,
      );
      authClient.restore().catchError((Object _) {}).then((_) {
        if (!mounted) return;
        setState(() {
          final controller = AccountController(
            authClient: authClient,
            linkClient: ConnectAccountLinkClient(
              baseUrl: widget.config.apiBaseUrl,
              bearerToken: () => guestAuth.token(refresh: false),
            ),
          );
          _accountController = controller;
          _deletionCoordinator = AccountDeletionCoordinator(
            baseUrl: widget.config.apiBaseUrl,
            bearerToken: () => guestAuth.token(refresh: false),
            // A completed deletion has already deleted the Identity
            // Platform user server-side; sign out locally so the dead
            // credential and signed-in metadata are dropped (#97).
            onComplete: controller.signOut,
          );
        });
      });
    }
  }

  @override
  void dispose() {
    _settingsController.removeListener(_onSettingsChanged);
    _settingsController.dispose();
    super.dispose();
  }

  void _onSettingsChanged() {
    final preferences = _settingsController.preferences;
    if (preferences.appearance != _themeMode ||
        preferences.holdToPeek != _holdToPeek) {
      setState(() {
        _themeMode = preferences.appearance;
        _holdToPeek = preferences.holdToPeek;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final isDev = widget.config.flavor == AppFlavor.dev;
    // The dev flavor uses the fake invite services; staging and prod
    // use the real table-service client (#73).
    final inviteServices = isDev
        ? const FakeInviteServices()
        : TableServiceInviteServices(
            apiBaseUrl: widget.config.apiBaseUrl,
            tokens: _guestAuth!,
          );
    // Create/Join land in the live lobby (#541): the dev fake table
    // in dev, the table-service syncs in staging/prod.
    final liveTableBuilder = inviteServices is TableServiceInviteServices
        ? inviteServices.liveTable
        : fakeLiveTable;
    void onTableOpened(LiveTableHandle table) {
      if (mounted) setState(() => _activeTable = table);
    }

    void onTableClosed() {
      if (mounted) setState(() => _activeTable = null);
    }

    // Sign-in providers offered in this build (#69, #88): only when
    // enabled *and* configured — never a button that leads to a
    // broken sign-in. Shared by Settings and the Home/History guest
    // entry points so every entry gates identically.
    final providers = <AccountProvider>[
      if (widget.config.googleSignInAvailable) AccountProvider.google,
      // Android Apple sign-in is gated off until the callback
      // bounce endpoint lands (#69).
      if (widget.config.appleSignInAvailable &&
          (kIsWeb || defaultTargetPlatform != TargetPlatform.android))
        AccountProvider.apple,
    ];

    // Opens the sign-in sheet over the current screen; completion
    // or cancellation returns to that same screen/tab (#88). With
    // no provider configured the entry point explains that plainly
    // instead of opening a sheet with no way forward.
    void openSignIn(BuildContext context, SignInEntryPoint entryPoint) {
      final accountController = _accountController;
      if (accountController == null || providers.isEmpty) {
        Navigator.of(context).push<void>(
          MaterialPageRoute(
            builder: (context) => Scaffold(
              appBar: AppBar(title: const Text('Account')),
              body: const Center(child: Text('Sign-in is not available yet.')),
            ),
          ),
        );
        return;
      }
      showSignInFlow(
        context,
        controller: accountController,
        entryPoint: entryPoint,
        providers: providers,
      );
    }

    // Guest sign-in is offered only while the player is a guest
    // and a provider can actually complete sign-in (#88). Home,
    // History, and the post-hand prompt all gate on this, so no
    // entry point offers a sign-in that cannot complete.
    bool guestSignInOffered() {
      final accountController = _accountController;
      return accountController != null &&
          accountController.session.isGuest &&
          providers.isNotEmpty;
    }

    // Home/History guest entry points (#88). The shell is rebuilt
    // on account changes below, so the entries disappear after
    // sign-in and return on sign-out.
    WidgetBuilder? signInEntry(SignInEntryPoint entryPoint, Key key) {
      if (!guestSignInOffered()) return null;
      return (context) => GuestSignInEntry(
        key: key,
        onSignIn: () => openSignIn(context, entryPoint),
      );
    }

    // Post-hand prompt for the table surface (#88), published
    // through PostHandSignInScope above the navigator below so
    // every table route sees it. Tapping Sign in opens the sheet
    // over the current table; cancelling returns to that table.
    PostHandPromptBuilder? postHandPromptBuilder() {
      if (!guestSignInOffered()) return null;
      return (context, onDismiss) => PostHandSignInPrompt(
        key: const ValueKey('post-hand-sign-in-prompt'),
        onSignIn: () => openSignIn(context, SignInEntryPoint.postHandPrompt),
        onDismiss: onDismiss,
      );
    }

    return MaterialApp(
      title: widget.config.appName,
      theme: DekkiTheme.light(),
      darkTheme: DekkiTheme.dark(),
      themeMode: _themeMode.toFlutterThemeMode(),
      // Above the navigator, so every route (an open table included)
      // follows the saved hold-to-peek choice (#775) and sees the
      // post-hand sign-in prompt offer (#88). The prompt scope
      // rebuilds on account changes — sign-in withdraws the offer
      // from an open table — without rebuilding the navigator
      // subtree, which passes through as the builder's child.
      builder: (context, child) => HoldToPeekScope(
        holdToPeek: _holdToPeek,
        child: ListenableBuilder(
          listenable: Listenable.merge([?_accountController]),
          builder: (context, child) => PostHandSignInScope(
            promptBuilder: postHandPromptBuilder(),
            child: child!,
          ),
          child: child,
        ),
      ),
      routes: <String, WidgetBuilder>{
        if (isDev)
          ComponentGalleryPage.routeName: (context) => ComponentGalleryPage(
            initialThemeMode: _themeMode,
            onThemeModeChanged: (mode) => setState(() => _themeMode = mode),
          ),
      },
      onGenerateRoute: (settings) => buildInviteRoute(
        settings,
        inviteResolver: inviteServices,
        tableJoiner: inviteServices,
        liveTableBuilder: liveTableBuilder,
        onTableOpened: onTableOpened,
        onTableClosed: onTableClosed,
      ),
      // Rebuild the shell on account changes so the Home/History
      // guest sign-in entries (#88) track sign-in/sign-out; the
      // shell's own state (selected tab, loaded tables) is kept.
      home: accountAwareHome(
        accountController: _accountController,
        builder: (context) => _homeShell(
          inviteServices: inviteServices,
          liveTableBuilder: liveTableBuilder,
          onTableOpened: onTableOpened,
          onTableClosed: onTableClosed,
          openSignIn: openSignIn,
          signInEntry: signInEntry,
        ),
      ),
    );
  }

  Widget _homeShell({
    required InviteServices inviteServices,
    required LiveTableBuilder liveTableBuilder,
    required void Function(LiveTableHandle) onTableOpened,
    required VoidCallback onTableClosed,
    required void Function(BuildContext, SignInEntryPoint) openSignIn,
    required WidgetBuilder? Function(SignInEntryPoint, Key) signInEntry,
  }) {
    return HomeShell(
      appName: widget.config.appName,
      linkBase: widget.config.joinLinkBase,
      // Recent tables (#541): fake data in dev, live
      // ListMySessions (#257) in staging/prod.
      recentTablesSource: inviteServices is TableServiceInviteServices
          ? inviteServices
          : FakeRecentTablesSource(),
      // History reads (#99): fake data in dev, live in
      // staging/prod.
      historySource: inviteServices is TableServiceInviteServices
          ? inviteServices
          : FakeHistorySource(),
      liveTableBuilder: liveTableBuilder,
      activeTable: _activeTable,
      onActiveTableChanged: (table) {
        if (mounted) setState(() => _activeTable = table);
      },
      inviteResolver: inviteServices,
      tableCreator: inviteServices,
      tableJoiner: inviteServices,
      // Join nearby (#111): Android and iOS only.
      nearbyJoinBuilder: nearbyJoinBuilder(),
      // Create → Nearby (#111): Android and iOS only.
      nearbyCreate: _nearby?.create,
      // Offline Resume (#576): tables on this device when the
      // cloud list is unavailable; Android and iOS only.
      localTables: _nearby?.resume,
      homeSignInEntry: signInEntry(
        SignInEntryPoint.home,
        const ValueKey('home-sign-in-entry'),
      ),
      historySignInEntry: signInEntry(
        SignInEntryPoint.history,
        const ValueKey('history-sign-in-entry'),
      ),
      settingsBuilder: (context) {
        final accountController = _accountController;
        // The Settings route is pushed over Home, so rebuilding
        // this app state does not rebuild the open page: listen to
        // the account controller so sign-in/sign-out update the
        // account row in place.
        Widget settingsPage() => SettingsPage(
          controller: _settingsController,
          config: widget.config,
          // Signed-in players delete their account (#97); guests
          // clear the guest data on this device. Each row shows only
          // for the session it applies to.
          onDeleteAccount:
              accountController != null &&
                  accountController.isSignedIn &&
                  _deletionCoordinator != null
              ? () async {
                  await _deletionCoordinator!.requestDeletion();
                }
              : null,
          onClearGuestData:
              accountController != null && accountController.isSignedIn
              ? null
              : () => GuestDataStore().clear(),
          accountStatus:
              accountController?.session.statusLabel ?? 'Guest on this phone',
          onSignOut: accountController != null && accountController.isSignedIn
              ? accountController.signOut
              : null,
          // Sign-in (#69, #88): the sheet returns to Settings
          // when done or cancelled; unconfigured builds explain
          // that plainly (see openSignIn).
          onAccountTap: () => openSignIn(context, SignInEntryPoint.settings),
        );
        final controller = accountController;
        return controller == null
            ? settingsPage()
            : ListenableBuilder(
                listenable: controller,
                builder: (context, _) => settingsPage(),
              );
      },
    );
  }
}
