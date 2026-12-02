# Mobile releases

## Android internal testing

Configure an app in Play Console with package ID `app.dekki`, enable Play App
Signing, and register its upload certificate. The workflow signs the bundle
with the upload key. Google Play uses its app signing key for the APKs that
testers install.

Create the GitHub environment `android-internal` and restrict deployments to
`android/v*` tags. Configure these environment secrets.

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
workflow builds the production flavor with version name `0.2.3` and version code
`2003`. The code is `major × 1,000,000 + minor × 1,000 + patch`. Each component
uses decimal digits without leading zeros, minor and patch are below 1,000, and
the code must be in the range 1 through 2,100,000,000. Choose a tag whose code
is higher than every code previously uploaded for this package.

The workflow verifies the bundle's upload certificate and commits an edit
on the internal track. The track update replaces the internal track rather
than appending to it: it deactivates any prior internal release, so only
the new version code stays active. Confirm the version appears there and
install it as an internal tester. If Play Console requires an initial manual bundle upload,
use the registered upload key and choose a lower version code than the next
tag. After a failed workflow, check the internal track before retrying so a
successfully committed release is not submitted again.

For Android App Links, copy the SHA-256 fingerprint of the **app signing
certificate** from Play Console into the deployed `assetlinks.json` under
[#61](https://github.com/markjen/dekki/issues/61). Verify the link on the
Play-installed app. The workflow's upload certificate is used only for
validating bundle submission.
