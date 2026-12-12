/// Platform [ProviderCredentialSource]s for Google/Apple sign-in
/// (#69): obtains the provider ID token that
/// [IdentityToolkitAccountAuthClient] exchanges at
/// `accounts:signInWithIdp`.
///
/// - **Google, Android/iOS**: `google_sign_in` native flow
///   (Credential Manager / GoogleSignIn SDK). The Web client ID is
///   the `serverClientId` audience for the ID token; iOS also
///   needs its own OAuth client ID (and the reversed-client-ID URL
///   scheme in Info.plist once the operator supplies it).
/// - **Google, web**: Google Identity Services One Tap via
///   `attemptLightweightAuthentication`, awaiting the
///   authentication event (GIS has no programmatic button flow;
///   dismissal/suppression surfaces as a cancelled event). If One
///   Tap proves too suppressible in practice, the follow-up is the
///   GIS-rendered button in the sign-in sheet.
/// - **Apple, iOS**: native AuthenticationServices sheet via
///   `sign_in_with_apple` (needs the Sign in with Apple capability
///   on the App ID + entitlement; operator step on #69).
/// - **Apple, web**: Apple's web flow with the Services ID and
///   the Identity Platform auth-handler redirect. Android is
///   gated off for now: the plugin's Custom Tab flow needs a
///   callback endpoint that bounces back into the app
///   (`signinwithapple` intent), which the auth handler does not
///   do — remaining work on #69, and until it lands Android must
///   not show an Apple button that dead-ends.
///
/// Every path is gated on operator-supplied configuration
/// ([AppConfig] client IDs). Missing configuration answers
/// [ProviderSignInUnavailable] with a clear message; cancellation
/// answers [ProviderSignInCancelled]; other failures answer
/// [ProviderSignInFailed]. None of them touch the guest session —
/// that is the auth client's invariant, and it holds because this
/// source only ever returns a credential or throws. Tokens are
/// never logged.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:crypto/crypto.dart';
import 'package:flutter/foundation.dart';
import 'package:google_sign_in/google_sign_in.dart';
import 'package:sign_in_with_apple/sign_in_with_apple.dart';

import '../../app_config.dart';
import 'account_auth.dart';
import 'auth_provider_client.dart';

/// Seam for tests: runs the Google platform flow and returns the
/// provider ID token. Throws the same exceptions as
/// [ProviderCredentialSource.credentialFor].
typedef GoogleCredentialFetcher = Future<String> Function();

/// Seam for tests: runs the Apple platform flow with the hashed
/// nonce and returns the Apple identity token.
typedef AppleCredentialFetcher = Future<String> Function(String hashedNonce);

/// [ProviderCredentialSource] backed by the platform provider UIs.
final class PlatformProviderCredentialSource
    implements ProviderCredentialSource {
  PlatformProviderCredentialSource({
    required this.config,
    this._googleFetcher,
    this._appleFetcher,
    bool? isWeb,
    TargetPlatform? platform,
    String Function()? nonceGenerator,
  }) : _isWeb = isWeb ?? kIsWeb,
       _platform = platform ?? defaultTargetPlatform,
       _nonceGenerator = nonceGenerator ?? generateSignInNonce;

  final AppConfig config;
  final GoogleCredentialFetcher? _googleFetcher;
  final AppleCredentialFetcher? _appleFetcher;
  final bool _isWeb;
  final TargetPlatform _platform;
  final String Function() _nonceGenerator;

  /// `GoogleSignIn.initialize` may run only once per process; the
  /// future is cached so repeat attempts reuse it. A failed
  /// initialize is not cached — the next attempt retries.
  Future<void>? _googleInitialized;

  @override
  Future<ProviderCredential> credentialFor(AccountProvider provider) {
    return switch (provider) {
      AccountProvider.google => _googleCredential(),
      AccountProvider.apple => _appleCredential(),
    };
  }

  Future<ProviderCredential> _googleCredential() async {
    // Fail closed at the source too, not just the button: a
    // configured-but-not-enabled build must never run the flow.
    if (!config.googleSignInEnabled) {
      throw const ProviderSignInUnavailable(
        'Google sign-in is not available yet.',
      );
    }
    final webClientId = config.googleWebClientId;
    if (webClientId == null || webClientId.isEmpty) {
      throw const ProviderSignInUnavailable(
        'Google sign-in is not available yet.',
      );
    }
    if (!_isWeb &&
        _platform == TargetPlatform.iOS &&
        (config.googleIosClientId == null ||
            config.googleIosClientId!.isEmpty)) {
      throw const ProviderSignInUnavailable(
        'Google sign-in is not available yet.',
      );
    }
    final fetcher = _googleFetcher ?? () => _fetchGoogleIdToken(webClientId);
    final idToken = await fetcher();
    if (idToken.isEmpty) {
      throw const ProviderSignInFailed(
        'Couldn’t sign in with Google. Please try again.',
      );
    }
    return ProviderCredential(idToken: idToken);
  }

  Future<ProviderCredential> _appleCredential() async {
    if (!config.appleSignInEnabled) {
      throw const ProviderSignInUnavailable(
        'Apple sign-in is not available yet.',
      );
    }
    // Android Apple flow needs a callback bounce endpoint that
    // does not exist yet (#69); never dead-end in a Custom Tab.
    if (!_isWeb && _platform == TargetPlatform.android) {
      throw const ProviderSignInUnavailable(
        'Apple sign-in is not available yet.',
      );
    }
    final servicesId = config.appleServicesId;
    final redirectUri = config.appleRedirectUri;
    if (servicesId == null || servicesId.isEmpty || redirectUri == null) {
      throw const ProviderSignInUnavailable(
        'Apple sign-in is not available yet.',
      );
    }
    // Identity Platform expects the raw nonce; Apple embeds the
    // SHA-256 hash of it in the identity token.
    final rawNonce = _nonceGenerator();
    final hashedNonce = sha256.convert(utf8.encode(rawNonce)).toString();
    final fetcher =
        _appleFetcher ??
        (nonce) => _fetchAppleIdToken(
          servicesId: servicesId,
          redirectUri: redirectUri,
          hashedNonce: nonce,
        );
    final idToken = await fetcher(hashedNonce);
    if (idToken.isEmpty) {
      throw const ProviderSignInFailed(
        'Couldn’t sign in with Apple. Please try again.',
      );
    }
    return ProviderCredential(idToken: idToken, nonce: rawNonce);
  }

  Future<String> _fetchGoogleIdToken(String webClientId) async {
    try {
      await _initializeGoogle(webClientId);
      final signIn = GoogleSignIn.instance;
      if (signIn.supportsAuthenticate()) {
        final account = await signIn.authenticate();
        return account.authentication.idToken ?? '';
      }
      // Web: GIS One Tap. Subscribe before prompting so the result
      // event cannot race past us; dismissal/suppression arrives
      // as a cancelled exception event.
      final eventFuture = signIn.authenticationEvents.firstWhere(
        (event) => event is GoogleSignInAuthenticationEventSignIn,
      );
      // Errors also arrive on authenticationEvents (awaited
      // above); swallow the future's copy so it is never an
      // unhandled async error.
      unawaited(
        (signIn.attemptLightweightAuthentication(reportAllExceptions: true) ??
                Future<void>.value())
            .catchError((Object _) {}),
      );
      final event = await eventFuture.timeout(
        const Duration(minutes: 2),
        onTimeout: () => throw const ProviderSignInFailed(
          'Couldn’t sign in with Google. Please try again.',
        ),
      ) as GoogleSignInAuthenticationEventSignIn;
      return event.user.authentication.idToken ?? '';
    } on GoogleSignInException catch (error) {
      throw _mapGoogleException(error);
    }
  }

  Future<void> _initializeGoogle(String webClientId) {
    final pending = _googleInitialized;
    if (pending != null) return pending;
    final future = GoogleSignIn.instance.initialize(
      // Web GIS takes the Web client as clientId and rejects a
      // serverClientId; native takes the Web client as
      // serverClientId (the ID-token audience Identity Platform
      // validates) plus the iOS client on iOS.
      clientId: _isWeb ? webClientId : config.googleIosClientId,
      serverClientId: _isWeb ? null : webClientId,
    );
    // Cache a future that clears itself on failure, so every
    // concurrent caller observes the same outcome and the next
    // attempt retries initialization.
    late final Future<void> cached;
    cached = future.catchError((Object error) {
      if (identical(_googleInitialized, cached)) {
        _googleInitialized = null;
      }
      throw error;
    });
    _googleInitialized = cached;
    return cached;
  }

  Exception _mapGoogleException(GoogleSignInException error) {
    return switch (error.code) {
      GoogleSignInExceptionCode.canceled => const ProviderSignInCancelled(),
      GoogleSignInExceptionCode.clientConfigurationError ||
      GoogleSignInExceptionCode.providerConfigurationError =>
        const ProviderSignInUnavailable('Google sign-in is not available yet.'),
      _ => const ProviderSignInFailed(
        'Couldn’t sign in with Google. Please try again.',
      ),
    };
  }

  Future<String> _fetchAppleIdToken({
    required String servicesId,
    required Uri redirectUri,
    required String hashedNonce,
  }) async {
    try {
      if (!await SignInWithApple.isAvailable()) {
        throw const ProviderSignInUnavailable(
          'Apple sign-in is not available yet.',
        );
      }
      final credential = await SignInWithApple.getAppleIDCredential(
        scopes: const [
          AppleIDAuthorizationScopes.email,
          AppleIDAuthorizationScopes.fullName,
        ],
        nonce: hashedNonce,
        // Required on web; ignored by the native iOS sheet.
        // (Android is gated off above until the callback bounce
        // endpoint lands, #69.)
        webAuthenticationOptions: WebAuthenticationOptions(
          clientId: servicesId,
          redirectUri: redirectUri,
        ),
      );
      return credential.identityToken ?? '';
    } on SignInWithAppleAuthorizationException catch (error) {
      if (error.code == AuthorizationErrorCode.canceled) {
        throw const ProviderSignInCancelled();
      }
      throw const ProviderSignInFailed(
        'Couldn’t sign in with Apple. Please try again.',
      );
    } on SignInWithAppleNotSupportedException {
      throw const ProviderSignInUnavailable(
        'Apple sign-in is not available yet.',
      );
    } on SignInWithAppleException {
      throw const ProviderSignInFailed(
        'Couldn’t sign in with Apple. Please try again.',
      );
    }
  }
}

/// Cryptographically random nonce for Apple sign-in (the raw value
/// goes to Identity Platform; its SHA-256 hash goes to Apple).
String generateSignInNonce([int length = 32]) {
  const charset =
      '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-._';
  final random = Random.secure();
  return List.generate(
    length,
    (_) => charset[random.nextInt(charset.length)],
  ).join();
}
