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
      expect(config.bundleId, 'app.dekki.dev');
    });

    test('returns staging defaults', () {
      final config = AppConfig.forFlavor(AppFlavor.staging);
      expect(config.flavor, AppFlavor.staging);
      expect(config.appName, 'Dekki Staging');
      expect(config.apiBaseUrl, Uri.parse('https://api.staging.dekki.example'));
      expect(config.bundleId, 'app.dekki.staging');
    });

    test('returns prod defaults', () {
      final config = AppConfig.forFlavor(AppFlavor.prod);
      expect(config.flavor, AppFlavor.prod);
      expect(config.appName, 'Dekki');
      expect(config.apiBaseUrl, Uri.parse('https://api.dekki.example'));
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
  });
}
