import 'package:dekki/app_config.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('AppFlavor.parse', () {
    test('parses valid flavor names case-insensitively', () {
      expect(AppFlavor.parse('dev'), AppFlavor.dev);
      expect(AppFlavor.parse('STAGING'), AppFlavor.staging);
      expect(AppFlavor.parse(' Prod '), AppFlavor.prod);
    });

    test('throws ArgumentError on unknown flavor', () {
      expect(() => AppFlavor.parse('qa'), throwsArgumentError);
      expect(() => AppFlavor.parse(''), throwsArgumentError);
    });
  });

  group('AppConfig.forFlavor', () {
    test('returns dev defaults', () {
      final config = AppConfig.forFlavor(AppFlavor.dev);
      expect(config.flavor, AppFlavor.dev);
      expect(config.appName, 'Dekki Dev');
      expect(config.apiBaseUrl, Uri.parse('http://localhost:8080'));
      expect(config.joinLinkBase, Uri.parse('http://localhost:8080'));
      expect(config.bundleId, 'app.dekki.dev');
    });

    test('returns staging defaults', () {
      final config = AppConfig.forFlavor(AppFlavor.staging);
      expect(config.flavor, AppFlavor.staging);
      expect(config.appName, 'Dekki Staging');
      expect(config.apiBaseUrl, Uri.parse('https://api.staging.dekki.games'));
      expect(
        config.joinLinkBase,
        Uri.parse('https://play.staging.dekki.games'),
      );
      expect(config.bundleId, 'app.dekki.staging');
    });

    test('returns prod defaults', () {
      final config = AppConfig.forFlavor(AppFlavor.prod);
      expect(config.flavor, AppFlavor.prod);
      expect(config.appName, 'Dekki');
      expect(config.apiBaseUrl, Uri.parse('https://api.dekki.games'));
      expect(config.joinLinkBase, Uri.parse('https://play.dekki.games'));
      expect(config.bundleId, 'app.dekki');
    });

    test('applies explicit API base URL override', () {
      final override = Uri.parse('http://192.168.1.42:8080');
      final config = AppConfig.forFlavor(
        AppFlavor.dev,
        apiBaseUrlOverride: override,
      );
      expect(config.apiBaseUrl, override);
    });

    test('rejects invalid API base URL override', () {
      expect(
        () => AppConfig.forFlavor(
          AppFlavor.dev,
          apiBaseUrlOverride: Uri.parse('api/path'),
        ),
        throwsArgumentError,
      );
      expect(
        () => AppConfig.forFlavor(
          AppFlavor.dev,
          apiBaseUrlOverride: Uri.parse('ftp://example.com'),
        ),
        throwsArgumentError,
      );
      expect(
        () => AppConfig.forFlavor(
          AppFlavor.dev,
          apiBaseUrlOverride: Uri.parse('https:///no-host'),
        ),
        throwsArgumentError,
      );
    });
  });

  group('AppConfig.parseApiBaseUrl', () {
    test('accepts valid absolute http and https URIs', () {
      expect(
        AppConfig.parseApiBaseUrl('http://localhost:8080'),
        Uri.parse('http://localhost:8080'),
      );
      expect(
        AppConfig.parseApiBaseUrl('  https://api.dekki.example/v1  '),
        Uri.parse('https://api.dekki.example/v1'),
      );
      expect(
        AppConfig.parseApiBaseUrl('HTTPS://192.168.1.42:8443'),
        Uri.parse('HTTPS://192.168.1.42:8443'),
      );
    });

    test('rejects relative URIs, non-HTTP(S) schemes, missing host, and syntax errors', () {
      for (final invalid in [
        '',
        '   ',
        'api/path',
        '/api/v1',
        'localhost:8080',
        'http://',
        'https:///path',
        'ftp://api.dekki.example',
        'ws://api.dekki.example',
        'javascript:alert(1)',
        'http://[::1',
      ]) {
        expect(
          () => AppConfig.parseApiBaseUrl(invalid),
          throwsArgumentError,
          reason: 'Expected ArgumentError for "$invalid"',
        );
      }
    });
  });
}
