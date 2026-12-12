# Mobile releases

## iOS TestFlight

Register the app in App Store Connect with bundle ID `app.dekki`
(`app/ios/Flutter/Flavor-prod.xcconfig` — the ID is a placeholder
until [#117](https://github.com/markjen/dekki/issues/117) confirms the
final store ID). Enable the capabilities the bundle ID needs: Associated
Domains for universal links (applinks for `dekki.games`, [#61](https://github.com/markjen/dekki/issues/61)),
Sign in with Apple ([#69](https://github.com/markjen/dekki/issues/69)).
Local network usage is already declared in `app/ios/Runner/Info.plist`
(`NSLocalNetworkUsageDescription`, `NSBonjourServices`). The app
currently declares no entitlements, so a plain App Store distribution
provisioning profile works; if entitlements are added later, regenerate
the profile so it carries them.

Create an App Store Connect API key with the App Manager role (or Admin)
and an App Store distribution certificate with its private key. The
GitHub environment `ios-testflight` already exists and is restricted to
`ios/v*` tags. Configure these environment secrets.

- `IOS_DISTRIBUTION_CERT_P12_BASE64` contains the base64-encoded
  distribution certificate `.p12` (certificate + private key).
- `IOS_DISTRIBUTION_CERT_PASSWORD` unlocks the `.p12`.
- `IOS_DISTRIBUTION_PROFILE_BASE64` contains the base64-encoded App
  Store distribution provisioning profile (`.mobileprovision`) for
  `app.dekki`. The workflow reads the team ID, profile name and UUID,
  and bundle ID from the profile and the project, and refuses to sign
  when the profile's app ID does not match the bundle ID — regenerate
  the profile if the bundle ID changes. It also refuses an expired
  profile or one that is not App Store distribution (development,
  ad-hoc, and enterprise profiles cannot upload to TestFlight), naming
  the profile so the secret can be replaced before archiving starts. It
  also refuses to sign when no Apple Distribution identity in the
  certificate secret matches a certificate in the profile — the two
  secrets are not a pair (wrong team, or a renewed certificate whose
  profile was not regenerated) and must be replaced together.
- `IOS_ASC_API_KEY_ID` is the API key ID.
- `IOS_ASC_API_KEY_ISSUER_ID` is the issuer ID.
- `IOS_ASC_API_KEY_P8_BASE64` contains the base64-encoded API key
  `.p8` file. Before building anything, the workflow validates the
  shapes of the three API key secrets — a 10-character key ID, a UUID
  issuer ID, and a `.p8` that decodes to an EC P-256 private key — so a
  truncated paste, the wrong file, or swapped key/issuer IDs fail in
  seconds naming the secret, instead of at export after archiving. That
  check cannot prove the key belongs to the right team or is unrevoked;
  only the upload can.

Create a tag such as `ios/v0.2.3` on the reviewed release commit. The
workflow builds the embedded-host xcframework, builds the production
flavor with version name `0.2.3` and build number `2003`, archives it
with manual signing, and exports it with `destination: upload`, which
uploads the build to TestFlight with the App Store Connect API key. The
build number is `major × 1,000,000 + minor × 1,000 + patch`, the same
formula as Android. Each component uses decimal digits without leading
zeros, minor and patch are below 1,000, and the number must be in the
range 1 through 2,100,000,000. Choose a tag whose number is higher
than every build number previously uploaded for this bundle ID and
version. The workflow passes the tag's version name and build number
to the archive step explicitly (not only via the generated Flutter
config, which can fall back to the pubspec version) and verifies the
archive's `CFBundleShortVersionString` and `CFBundleVersion` match the
tag, that it is signed by an Apple Distribution identity, and that it
contains the embedded host library before exporting and uploading it;
the temporary signing keychain stays alive through export (which
re-signs with the distribution profile) and is deleted by an
always-run cleanup step. Confirm the build appears in App Store
Connect → TestFlight and install it from TestFlight. The pipeline uses plain
`xcodebuild` plus the App Store Connect API key — no fastlane (the "or
equivalent" in [#107](https://github.com/markjen/dekki/issues/107)).

If the upload fails, check that the app record exists in App Store
Connect, the API key has not expired or been revoked, and the build
number is higher than the last upload. If the profile check fails,
the profile does not match the bundle ID — regenerate it in the Apple
Developer portal. After a failed workflow, check TestFlight before
retrying so a successfully uploaded build is not submitted again.

## Android internal testing

Configure an app in Play Console with package ID `app.dekki`, enable Play App
Signing, and register its upload certificate. The workflow signs the bundle
with the upload key. Google Play uses its app signing key for the APKs that
testers install.

The GitHub environment `android-internal` already exists and is restricted
to `android/v*` tags. Configure these environment secrets.

- `ANDROID_UPLOAD_KEYSTORE_BASE64` contains the base64-encoded upload keystore.
- `ANDROID_UPLOAD_KEY_ALIAS` identifies the registered upload key.
- `ANDROID_UPLOAD_STORE_PASSWORD` and `ANDROID_UPLOAD_KEY_PASSWORD` unlock the
  keystore and key.

Enable the Google Play Developer API for the release identity's Google Cloud
project. Give a dedicated service account permission to release to testing
tracks for this Play Console app. Configure GitHub OIDC federation so the
service account can only be impersonated by this repository's Android release
workflow in the `android-internal` environment. Set the environment variables
`ANDROID_PLAY_WORKLOAD_IDENTITY_PROVIDER` (the full workload identity provider
resource name) and `ANDROID_PLAY_SERVICE_ACCOUNT` (the account email).

Create a tag such as `android/v0.2.3` on the reviewed release commit. The
workflow builds the embedded-host native libraries, then builds the production
flavor with version name `0.2.3` and version code `2003`. The code is
`major × 1,000,000 + minor × 1,000 + patch`. Each component uses decimal
digits without leading zeros, minor and patch are below 1,000, and the code
must be in the range 1 through 2,100,000,000. Choose a tag whose code is
higher than every code previously uploaded for this package. Before
uploading, the workflow checks the tag's code against the highest code
already on a Play track and fails, naming that code, when the tag is not
higher — so a repeated or lower tag does not burn its version code on an
upload Play would reject. The workflow verifies the bundle's upload
certificate and that the bundle contains the embedded-host libraries,
then commits an edit on the internal track. The
track update replaces the internal track rather than appending to it: it
deactivates any prior internal release, so only the new version code stays
active. Confirm the version appears there and install it as an internal
tester. If Play Console requires an initial manual bundle upload, use the
registered upload key and choose a lower version code than the next tag.
After a failed workflow, check the internal track before retrying so a
successfully committed release is not submitted again. When publishing
fails before the edit commits, the workflow deletes the Play edit on a
best-effort basis so the uploaded version code is not held by a
dangling edit when the same tag is retried.

For Android App Links, copy the SHA-256 fingerprint of the **app signing
certificate** from Play Console into the deployed `assetlinks.json` under
[#61](https://github.com/markjen/dekki/issues/61). Verify the link on the
Play-installed app. The workflow's upload certificate is used only for
validating bundle submission.
