# Dekki Flutter app

Cross-platform Flutter client targeting Web, Android, and iOS.

## Pinned SDK

The Flutter SDK version is pinned in [`.fvmrc`](.fvmrc) (`3.50.0`). Both local FVM setups and [`.github/workflows/flutter.yml`](../.github/workflows/flutter.yml) read `.fvmrc`.

## Flavors and reserved identifiers

Bundle IDs, application IDs, and staging/prod API origins are placeholders until domain registration (#53) and store listing (#117) confirm final values.

| Flavor | App name | Placeholder bundle / app ID | Default API base URL | Entrypoint |
| --- | --- | --- | --- | --- |
| `dev` | Dekki Dev | `app.dekki.dev` | `http://localhost:8080` | `lib/main_dev.dart` |
| `staging` | Dekki Staging | `app.dekki.staging` | `https://api.staging.dekki.example` | `lib/main_staging.dart` |
| `prod` | Dekki | `app.dekki` | `https://api.dekki.example` | `lib/main_prod.dart` |

You can also run `lib/main.dart` with `--dart-define=DEKKI_FLAVOR=<dev|staging|prod>` and an optional `--dart-define=DEKKI_API_BASE_URL=<url>`. Anonymous sign-in for the table-service client (#73) needs the flavor's Identity Platform web API key as `--dart-define=DEKKI_IDENTITY_API_KEY=<key>` — the public client key for the Firebase project, supplied in CI from `DEKKI_STAGING_IDENTITY_API_KEY` / `DEKKI_PROD_IDENTITY_API_KEY`. Without it, Create/Join answer unavailable.

## Folder ownership

See [`docs/roadmap.md`](../docs/roadmap.md#repository-layout-and-ownership) for issue-level write ownership across `lib/core/`, `lib/api/`, `lib/features/*`, `lib/games/*`, and `packages/`.

## Table reads

Use one `TableReadSync` per table. Read the latest value through `current` and subscribe to `updates` for subsequent immutable snapshots and accepted event batches. The view calls `show` with its polling mode, `hide` when the table leaves the foreground, and `dispose` when the stream is no longer needed. The client uses Dart streams and timers without a state-management package. The transport and token provider are injected so the table can use the same read state for cloud and local hosts.

Pair the read stream with one `TableCommandSync` for writes. Submit the command intent and any expected turn token. The client assigns the request ID and stamps the current version and authority epoch. A retryable result leaves one unresolved command, and `retryPending` resends its original bytes. A conflict refreshes the snapshot and returns the draft with “The table changed.” Revalidate the returned draft against the fresh view before submitting it with a new request ID.

## Common commands

Run from `app/`:

```sh
flutter pub get
dart format --output=none --set-exit-if-changed lib test
flutter analyze --fatal-infos
flutter test
flutter build web --dart-define=DEKKI_FLAVOR=dev -t lib/main_dev.dart
flutter build apk --debug --flavor dev -t lib/main_dev.dart
flutter build ios --no-codesign --flavor dev -t lib/main_dev.dart
```
