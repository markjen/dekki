import 'dart:convert';

import 'package:crypto/crypto.dart';
import 'package:dekki/app_config.dart';
import 'package:dekki/features/account/account_auth.dart';
import 'package:dekki/features/account/auth_provider_client.dart';
import 'package:dekki/features/account/provider_credential_source.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_test/flutter_test.dart';

AppConfig config({
  String? googleWebClientId = 'web-client.apps.googleusercontent.com',
  String? googleIosClientId = 'ios-client.apps.googleusercontent.com',
  String? appleServicesId = 'app.dekki.signin',
  bool googleSignInEnabled = true,
  bool appleSignInEnabled = true,
}) => AppConfig.forFlavor(
  AppFlavor.staging,
  googleSignInEnabled: googleSignInEnabled,
  appleSignInEnabled: appleSignInEnabled,
  googleWebClientId: googleWebClientId,
  googleIosClientId: googleIosClientId,
  appleServicesId: appleServicesId,
);

void main() {
  group('PlatformProviderCredentialSource Google', () {
    test('returns the platform ID token', () async {
      final source = PlatformProviderCredentialSource(
        config: config(),
        googleFetcher: () async => 'google-id-token',
      );
      final credential = await source.credentialFor(AccountProvider.google);
      expect(credential.idToken, 'google-id-token');
      expect(credential.nonce, isNull);
    });

    test('unavailable without a Web client ID, fetcher untouched', () async {
      var fetched = false;
      final source = PlatformProviderCredentialSource(
        config: config(googleWebClientId: null),
        googleFetcher: () async {
          fetched = true;
          return 'token';
        },
      );
      await expectLater(
        source.credentialFor(AccountProvider.google),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
      expect(fetched, isFalse);
    });

    test('unavailable on iOS without an iOS client ID', () async {
      final source = PlatformProviderCredentialSource(
        config: config(googleIosClientId: null),
        googleFetcher: () async => 'token',
        isWeb: false,
        platform: TargetPlatform.iOS,
      );
      await expectLater(
        source.credentialFor(AccountProvider.google),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
    });

    test('iOS client ID not required on Android or web', () async {
      for (final (isWeb, platform) in [
        (false, TargetPlatform.android),
        (true, TargetPlatform.android),
      ]) {
        final source = PlatformProviderCredentialSource(
          config: config(googleIosClientId: null),
          googleFetcher: () async => 'token',
          isWeb: isWeb,
          platform: platform,
        );
        final credential = await source.credentialFor(AccountProvider.google);
        expect(credential.idToken, 'token');
      }
    });

    test('disabled but configured: unavailable, fetcher untouched', () async {
      var fetched = false;
      final source = PlatformProviderCredentialSource(
        config: config(googleSignInEnabled: false),
        googleFetcher: () async {
          fetched = true;
          return 'token';
        },
      );
      await expectLater(
        source.credentialFor(AccountProvider.google),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
      expect(fetched, isFalse);
    });

    test('cancellation propagates as cancelled', () async {
      final source = PlatformProviderCredentialSource(
        config: config(),
        googleFetcher: () async => throw const ProviderSignInCancelled(),
      );
      await expectLater(
        source.credentialFor(AccountProvider.google),
        throwsA(isA<ProviderSignInCancelled>()),
      );
    });

    test('empty token is a failure, not a credential', () async {
      final source = PlatformProviderCredentialSource(
        config: config(),
        googleFetcher: () async => '',
      );
      await expectLater(
        source.credentialFor(AccountProvider.google),
        throwsA(isA<ProviderSignInFailed>()),
      );
    });
  });

  group('PlatformProviderCredentialSource Apple', () {
    test('hashes the nonce for Apple, returns the raw nonce', () async {
      String? seenHashedNonce;
      final source = PlatformProviderCredentialSource(
        config: config(),
        // flutter test defaults to Android, where Apple is gated
        // off; pin iOS for the native-sheet path.
        isWeb: false,
        platform: TargetPlatform.iOS,
        appleFetcher: (hashedNonce) async {
          seenHashedNonce = hashedNonce;
          return 'apple-id-token';
        },
        nonceGenerator: () => 'raw-nonce-value',
      );
      final credential = await source.credentialFor(AccountProvider.apple);
      expect(credential.idToken, 'apple-id-token');
      expect(credential.nonce, 'raw-nonce-value');
      expect(
        seenHashedNonce,
        sha256.convert(utf8.encode('raw-nonce-value')).toString(),
      );
    });

    test('unavailable without a Services ID, fetcher untouched', () async {
      var fetched = false;
      final source = PlatformProviderCredentialSource(
        config: config(appleServicesId: null),
        // Pin iOS so this exercises the Services-ID check, not
        // the Android gate.
        isWeb: false,
        platform: TargetPlatform.iOS,
        appleFetcher: (_) async {
          fetched = true;
          return 'token';
        },
      );
      await expectLater(
        source.credentialFor(AccountProvider.apple),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
      expect(fetched, isFalse);
    });

    test('disabled but configured: unavailable, fetcher untouched', () async {
      var fetched = false;
      final source = PlatformProviderCredentialSource(
        config: config(appleSignInEnabled: false),
        appleFetcher: (_) async {
          fetched = true;
          return 'token';
        },
      );
      await expectLater(
        source.credentialFor(AccountProvider.apple),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
      expect(fetched, isFalse);
    });

    test('gated off on Android until callback bounce lands', () async {
      var fetched = false;
      final source = PlatformProviderCredentialSource(
        config: config(),
        appleFetcher: (_) async {
          fetched = true;
          return 'token';
        },
        isWeb: false,
        platform: TargetPlatform.android,
      );
      await expectLater(
        source.credentialFor(AccountProvider.apple),
        throwsA(isA<ProviderSignInUnavailable>()),
      );
      expect(fetched, isFalse);
    });

    test('cancellation propagates as cancelled', () async {
      final source = PlatformProviderCredentialSource(
        config: config(),
        isWeb: false,
        platform: TargetPlatform.iOS,
        appleFetcher: (_) async => throw const ProviderSignInCancelled(),
      );
      await expectLater(
        source.credentialFor(AccountProvider.apple),
        throwsA(isA<ProviderSignInCancelled>()),
      );
    });

    test('failure propagates as failed', () async {
      final source = PlatformProviderCredentialSource(
        config: config(),
        isWeb: false,
        platform: TargetPlatform.iOS,
        appleFetcher: (_) async => throw const ProviderSignInFailed('nope'),
      );
      await expectLater(
        source.credentialFor(AccountProvider.apple),
        throwsA(isA<ProviderSignInFailed>()),
      );
    });
  });

  group('AppConfig provider availability', () {
    test('enabled but unconfigured is not available', () {
      final unconfigured = config(
        googleWebClientId: null,
        appleServicesId: null,
      );
      expect(unconfigured.googleSignInAvailable, isFalse);
      expect(unconfigured.appleSignInAvailable, isFalse);
    });

    test('configured but not enabled is not available', () {
      final disabled = config(
        googleSignInEnabled: false,
        appleSignInEnabled: false,
      );
      expect(disabled.googleSignInAvailable, isFalse);
      expect(disabled.appleSignInAvailable, isFalse);
    });

    test('enabled and configured is available, redirect per flavor', () {
      final staging = config();
      expect(staging.googleSignInAvailable, isTrue);
      expect(staging.appleSignInAvailable, isTrue);
      expect(
        staging.appleRedirectUri.toString(),
        'https://dekki-staging.firebaseapp.com/__/auth/handler',
      );
      final prod = AppConfig.forFlavor(
        AppFlavor.prod,
        appleSignInEnabled: true,
        appleServicesId: 'app.dekki.signin',
      );
      expect(
        prod.appleRedirectUri.toString(),
        'https://dekki-prod.firebaseapp.com/__/auth/handler',
      );
      final dev = AppConfig.forFlavor(AppFlavor.dev);
      expect(dev.appleRedirectUri, isNull);
      expect(dev.googleSignInAvailable, isFalse);
      expect(dev.appleSignInAvailable, isFalse);
    });
  });

  test('generateSignInNonce is long and unique', () {
    final a = generateSignInNonce();
    final b = generateSignInNonce();
    expect(a.length, 32);
    expect(a, isNot(b));
  });
}
