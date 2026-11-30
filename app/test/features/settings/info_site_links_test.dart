import 'package:dekki/app_config.dart';
import 'package:dekki/features/settings/info_site_links.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  test('info-site bases follow the flavor DNS layout', () {
    expect(
      InfoSiteLinks.baseFor(AppFlavor.prod),
      Uri.parse('https://dekki.games'),
    );
    expect(
      InfoSiteLinks.baseFor(AppFlavor.staging),
      Uri.parse('https://staging.dekki.games'),
    );
    // No dev info site exists yet (#62); dev links to the public site.
    expect(
      InfoSiteLinks.baseFor(AppFlavor.dev),
      Uri.parse('https://dekki.games'),
    );
  });

  test('every About link resolves under its flavor base', () {
    for (final flavor in AppFlavor.values) {
      for (final page in InfoSitePage.values) {
        final url = InfoSiteLinks.url(flavor, page);
        expect(url.host, InfoSiteLinks.baseFor(flavor).host);
        expect(url.path, page.path);
      }
    }
    expect(
      InfoSiteLinks.url(AppFlavor.prod, InfoSitePage.howToPlay),
      Uri.parse('https://dekki.games/how-to-play'),
    );
    expect(
      InfoSiteLinks.url(AppFlavor.prod, InfoSitePage.privacy),
      Uri.parse('https://dekki.games/privacy'),
    );
    expect(
      InfoSiteLinks.url(AppFlavor.prod, InfoSitePage.terms),
      Uri.parse('https://dekki.games/terms'),
    );
    expect(
      InfoSiteLinks.url(AppFlavor.prod, InfoSitePage.licenses),
      Uri.parse('https://dekki.games/licenses'),
    );
    expect(
      InfoSiteLinks.url(AppFlavor.prod, InfoSitePage.support),
      Uri.parse('https://dekki.games/support'),
    );
    expect(
      InfoSiteLinks.url(AppFlavor.staging, InfoSitePage.support),
      Uri.parse('https://staging.dekki.games/support'),
    );
  });
}
