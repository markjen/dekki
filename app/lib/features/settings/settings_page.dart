import 'package:dekki/app_config.dart';
import 'package:dekki/core/core.dart';
import 'package:material_ui/material_ui.dart';
import 'package:package_info_plus/package_info_plus.dart';
import 'package:url_launcher/url_launcher.dart';

import '../account/delete_account_dialog.dart';
import 'info_site_links.dart';
import 'settings_controller.dart';
import 'settings_preferences.dart';

/// Opens [url] in the external browser.
///
/// Returns normally when the platform accepts the launch; throws a
/// [StateError] when it refuses, so callers can tell the user.
Future<void> openLinkExternally(Uri url) async {
  final launched = await launchUrl(url, mode: LaunchMode.externalApplication);
  if (!launched) throw StateError('Could not open $url');
}

/// Loads the app version shown in Settings, as `version+buildNumber`
/// (for example `1.0.0+1`, from `app/pubspec.yaml`).
Future<String> loadAppVersion() async {
  final info = await PackageInfo.fromPlatform();
  return '${info.version}+${info.buildNumber}';
}

/// Settings screen (#82), reached from the Home ⚙.
///
/// Sections, following `docs/ui-mockups/index.html` (Settings) and the
/// issue: appearance (Light / Auto / Dark), hold to peek (Nearby only /
/// Always / Never), account status with an entry to the accounts flow
/// (#88 owns that flow; this screen only links to it), and About links to
/// the info site (#62) plus the app version.
///
/// Preferences live in [controller] and persist locally. The screen
/// rebuilds when the controller notifies, so the appearance change applies
/// immediately.
class SettingsPage extends StatefulWidget {
  const SettingsPage({
    required this.controller,
    required this.config,
    required this.onAccountTap,
    this.accountStatus = 'Guest on this phone',
    this.onSignOut,
    this.onDeleteAccount,
    this.onClearGuestData,
    this.openLink,
    this.loadAppVersion,
    super.key,
  });

  /// Holds the current preferences; owned by the app, not this page.
  final SettingsController controller;

  /// Flavor configuration: picks the info-site URLs and the dev-only
  /// component-gallery entry.
  final AppConfig config;

  /// Account status line, for example `Guest on this phone` or a signed-in
  /// name and provider (e.g. `Priya · Google`, #88).
  final String accountStatus;

  /// Called when the user taps the account row or the Sign in button.
  final VoidCallback onAccountTap;

  /// Signs out of the signed-in account (#88). When non-null, the account
  /// row shows a Sign out button instead of Sign in.
  final Future<void> Function()? onSignOut;

  /// Deletes the signed-in account (#97). The page asks for explicit
  /// confirmation before calling this. Null until sign-in lands (#69)
  /// supplies the account token; the row is hidden while null.
  final Future<void> Function()? onDeleteAccount;

  /// Clears the guest data stored on this device (#97). The page asks
  /// for explicit confirmation before calling this. The row is hidden
  /// while null; the store clears whatever guest-scoped keys exist
  /// (possibly none).
  final Future<void> Function()? onClearGuestData;

  /// Opens an info-site link. Defaults to [openLinkExternally]; tests
  /// inject a recorder.
  final Future<void> Function(Uri url)? openLink;

  /// Loads the version string. Defaults to [loadAppVersion]; tests inject
  /// a fixed value.
  final Future<String> Function()? loadAppVersion;

  @override
  State<SettingsPage> createState() => _SettingsPageState();
}

class _SettingsPageState extends State<SettingsPage> {
  late final Future<String> _versionFuture;

  @override
  void initState() {
    super.initState();
    _versionFuture = (widget.loadAppVersion ?? loadAppVersion)();
  }

  Future<void> _openLink(Uri url) async {
    try {
      await (widget.openLink ?? openLinkExternally)(url);
    } catch (_) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text("Couldn't open the link.")),
        );
      }
    }
  }

  Future<void> _confirmDeleteAccount() async {
    final confirmed = await showDeleteAccountDialog(context);
    if (!confirmed || !mounted) return;
    try {
      await widget.onDeleteAccount!();
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Account deletion requested.')),
        );
      }
    } catch (_) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Couldn\u2019t delete your account. Try again.'),
          ),
        );
      }
    }
  }

  Future<void> _confirmClearGuestData() async {
    final confirmed = await showClearGuestDataDialog(context);
    if (!confirmed || !mounted) return;
    try {
      await widget.onClearGuestData!();
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(const SnackBar(content: Text('Guest data cleared.')));
      }
    } catch (_) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Couldn\u2019t clear guest data. Try again.'),
          ),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: ListenableBuilder(
        listenable: widget.controller,
        builder: (context, _) {
          final preferences = widget.controller.preferences;
          return Align(
            alignment: Alignment.topCenter,
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 640),
              child: ListView(
                padding: const EdgeInsets.all(16),
                children: [
                  _sectionLabel(context, 'Appearance'),
                  SegmentedButton<DekkiThemeMode>(
                    segments: const [
                      ButtonSegment(
                        value: DekkiThemeMode.light,
                        label: Text('Light'),
                      ),
                      ButtonSegment(
                        value: DekkiThemeMode.auto,
                        label: Text('Auto'),
                      ),
                      ButtonSegment(
                        value: DekkiThemeMode.dark,
                        label: Text('Dark'),
                      ),
                    ],
                    selected: {preferences.appearance},
                    showSelectedIcon: false,
                    onSelectionChanged: (selected) {
                      widget.controller.setAppearance(selected.first);
                    },
                  ),
                  const SizedBox(height: 4),
                  Text(
                    'Auto follows the system theme.',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 24),
                  _sectionLabel(context, 'Hold to peek at my cards'),
                  SegmentedButton<HoldToPeek>(
                    segments: [
                      for (final mode in HoldToPeek.values)
                        ButtonSegment(value: mode, label: Text(mode.label)),
                    ],
                    selected: {preferences.holdToPeek},
                    showSelectedIcon: false,
                    onSelectionChanged: (selected) {
                      widget.controller.setHoldToPeek(selected.first);
                    },
                  ),
                  const SizedBox(height: 4),
                  Text(
                    'Your cards stay face down until you press and hold '
                    'them.',
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                  const SizedBox(height: 24),
                  _sectionLabel(context, 'Account'),
                  ListTile(
                    leading: const Icon(Icons.account_circle_outlined),
                    title: const Text('Account'),
                    subtitle: Text(widget.accountStatus),
                    trailing: widget.onSignOut != null
                        ? OutlinedButton(
                            onPressed: () => widget.onSignOut!(),
                            child: const Text('Sign out'),
                          )
                        : FilledButton.tonal(
                            onPressed: widget.onAccountTap,
                            child: const Text('Sign in'),
                          ),
                    onTap: widget.onSignOut != null
                        ? null
                        : widget.onAccountTap,
                  ),
                  if (widget.onDeleteAccount != null)
                    ListTile(
                      leading: const Icon(Icons.delete_outline),
                      title: const Text('Delete account'),
                      subtitle: const Text(
                        'Retire every membership and delete your sign-in credentials.',
                      ),
                      onTap: _confirmDeleteAccount,
                    ),
                  if (widget.onClearGuestData != null)
                    ListTile(
                      leading: const Icon(Icons.delete_outline),
                      title: const Text('Clear guest data'),
                      subtitle: const Text(
                        'Remove the guest data stored on this phone.',
                      ),
                      onTap: _confirmClearGuestData,
                    ),
                  const SizedBox(height: 24),
                  _sectionLabel(context, 'About'),
                  for (final page in InfoSitePage.values)
                    // The open-in-new icon says visually that the row
                    // leaves the app; give screen readers the same
                    // warning as a link with a hint (#115).
                    Semantics(
                      link: true,
                      hint: 'Opens in browser',
                      child: ListTile(
                        leading: const Icon(Icons.open_in_new),
                        title: Text(page.label),
                        onTap: () => _openLink(
                          InfoSiteLinks.url(widget.config.flavor, page),
                        ),
                      ),
                    ),
                  if (widget.config.flavor == AppFlavor.dev)
                    ListTile(
                      leading: const Icon(Icons.widgets_outlined),
                      title: const Text('Component gallery'),
                      onTap: () {
                        Navigator.of(context)
                            .pushNamed(ComponentGalleryPage.routeName);
                      },
                    ),
                  FutureBuilder<String>(
                    future: _versionFuture,
                    builder: (context, snapshot) => ListTile(
                      leading: const Icon(Icons.info_outlined),
                      title: const Text('Version'),
                      subtitle: Text(snapshot.data ?? '…'),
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

  Widget _sectionLabel(BuildContext context, String label) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      // A heading, not plain text, so screen-reader heading
      // navigation can jump between sections (#115).
      child: Semantics(
        header: true,
        child: Text(label, style: Theme.of(context).textTheme.titleMedium),
      ),
    );
  }
}
