# Firebase app registrations (#69)

Registers the Android, Apple and web apps with each player-facing
environment's Firebase project (`dekki-staging`, `dekki-prod`) so
platform sign-in can work. Instantiated from
`infra/envs/staging/main.tf` and `infra/envs/production/main.tf`;
the sandbox root deliberately does not instantiate it
(anonymous-only, no first-party app).

Registering an app enables no sign-in provider by itself:

- Google/Apple IdP configs live in `infra/modules/app/identity.tf`
  and stay absent until the operator supplies credentials through
  the apply workflow's environment secrets.
- App provider buttons stay hidden until the deploy build sets
  `DEKKI_GOOGLE_SIGN_IN` / `DEKKI_APPLE_SIGN_IN` plus the client-ID
  defines (see `app/lib/app_config.dart`).
- Guest (anonymous) play is unaffected.

## Operator apply

Agents do not apply. The env roots gate this module behind
`var.enable_firebase_apps` (default false), because the apply
identities cannot create Firebase apps until the bootstrap
root's `dekki_firebase_app_registrar` custom role is granted
(their predefined roles only read clients). Operator sequence:

1. Apply the bootstrap root (operator) — creates the registrar
   role and grants it to `dekki-apply-staging` /
   `dekki-apply-production` (not sandbox).
2. Set GitHub variables: environment variable
   `ENABLE_FIREBASE_APPS=true` on both the staging and
   production environments (apply workflow), plus repo
   variables `STAGING_ENABLE_FIREBASE_APPS=true` and
   `PRODUCTION_ENABLE_FIREBASE_APPS=true` (plan/drift, so they
   do not report false drift). Leave them set permanently —
   unsetting plans the registrations for destruction.
3. The next routine staging/production apply then creates the
   three registrations per environment. Nothing else changes
   in that apply: no provider, no client secret, no app
   behavior.

Verify afterwards with the root output:

```sh
terraform -chdir=infra/envs/staging output firebase_app_ids
terraform -chdir=infra/envs/production output firebase_app_ids
```

## Platform config artifacts

`google-services.json` (Android) and `GoogleService-Info.plist`
(iOS) are generated from the registrations, never committed —
they identify the project/app and the repo keeps generated
per-flavor config out of Git (#69 Writes scope). Generate them
locally after an apply:

```sh
scripts/fetch-firebase-configs.sh staging
scripts/fetch-firebase-configs.sh production
```

The script reads the app IDs from the environment root's
Terraform outputs and downloads the config artifacts through the
Firebase Management API into gitignored per-flavor locations
(`app/android/app/src/<flavor>/google-services.json`,
`app/ios/Runner/Firebase/<flavor>/GoogleService-Info.plist`).
The app does not bundle the Firebase SDK (guest + provider auth
run over Identity Toolkit REST), so builds do not require these
files; they are the operator's record of the registered OAuth
clients and the input for any future Firebase SDK adoption.

## Still operator-supplied

- Android signing SHA-1 fingerprints (`android_sha1_hashes`):
  Google mints the Android OAuth client only for a registered
  package + SHA-1 pair, so native Google sign-in needs the
  upload (and debug, for staging) fingerprints added here.
- Apple Team ID (`apple_team_id`): after the Apple Account
  unlock on the #69 checklist.
