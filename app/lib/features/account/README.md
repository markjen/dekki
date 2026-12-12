Sign-in, guest upgrade, account linking, and deletion UI (owned by #69, #88).

- `account_auth.dart` — contracts (`AccountAuthClient`, `AccountController`) and the #66 `AccountLinkService` Connect client.
- `auth_provider_client.dart` — the real `AccountAuthClient` (#69): Identity Toolkit `accounts:signInWithIdp` over the same credential store as guest sign-in, linking the provider credential to the guest in place, routing existing-account collisions to the #66 flow, and failing clearly (guest intact) until a provider is configured. Platform credential sources plug into `ProviderCredentialSource`.
- `sign_in_sheet.dart` — provider sheet; cancellation returns to the current screen. Wired from Settings in `app.dart`; provider buttons appear only when the build's `DEKKI_GOOGLE_SIGN_IN` / `DEKKI_APPLE_SIGN_IN` defines are `true`.
