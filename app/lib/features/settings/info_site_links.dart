import 'package:dekki/app_config.dart';

/// Links from Settings to the public info site (#62).
///
/// The apex domain is `dekki.games` with a `staging` subdomain (see
/// `infra/README.md`, #53). The page paths are provisional: #62 has not
/// landed the site yet, so when it does, confirm these paths against the
/// built site and update them here.
enum InfoSitePage {
  howToPlay('/how-to-play', 'How to play'),
  privacy('/privacy', 'Privacy policy'),
  terms('/terms', 'Terms of service'),
  licenses('/licenses', 'Licenses'),
  support('/support', 'Support');

  const InfoSitePage(this.path, this.label);

  /// Path of the page on the info site.
  final String path;

  /// Label shown in the Settings About section.
  final String label;
}

/// Resolves info-site URLs per flavor.
abstract final class InfoSiteLinks {
  /// Base URL of the info site for [flavor].
  ///
  /// There is no dev info site, so dev links to the public site, matching
  /// how the dev flavor otherwise points at shared public resources.
  static Uri baseFor(AppFlavor flavor) => switch (flavor) {
    AppFlavor.prod => Uri.parse('https://dekki.games'),
    AppFlavor.staging => Uri.parse('https://staging.dekki.games'),
    AppFlavor.dev => Uri.parse('https://dekki.games'),
  };

  /// Full URL of [page] on the info site for [flavor].
  static Uri url(AppFlavor flavor, InfoSitePage page) =>
      baseFor(flavor).resolve(page.path);
}
