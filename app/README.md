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

You can also run `lib/main.dart` with `--dart-define=DEKKI_FLAVOR=<dev|staging|prod>` and an optional `--dart-define=DEKKI_API_BASE_URL=<url>`.

## Folder ownership

See [`docs/roadmap.md`](../docs/roadmap.md#repository-layout-and-ownership) for issue-level write ownership across `lib/core/`, `lib/api/`, `lib/features/*`, `lib/games/*`, and `packages/`.

## Common commands

Run from `app/`:

```sh
flutter pub get
dart format --output=none --set-exit-if-changed lib test
flutter analyze --fatal-infos
flutter test
flutter build web --dart-define=DEKKI_FLAVOR=dev -t lib/main_dev.dart
flutter build apk --debug --flavor dev -t lib/main_dev.dart
flutter build ios --no-codesign --dart-define=DEKKI_FLAVOR=dev -t lib/main_dev.dart
```
