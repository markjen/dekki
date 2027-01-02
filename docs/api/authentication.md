# Authentication

Every table-service RPC is authenticated first: the service turns the
bearer token into a principal before it runs any RPC, and every rejection
is `UNAUTHENTICATED`. The one exception is `GetRuleCatalog`, which is
unauthenticated — it serves the public rule catalog and needs no token.
Send the token as:

```http
Authorization: Bearer <token>
```

A missing, malformed, expired or wrong-audience token is refused the same
way — the service never distinguishes them on the wire, and errors never
echo the credential, its claims, or key material, so they are safe to log.

## Cloud: Identity Platform

Third-party clients sign users in with Identity Platform (Firebase Auth)
for the target project and send the ID token. The verifier checks RS256
JWTs against Google's rotating JWK set, published at
`https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com`
and cached by its `Cache-Control: max-age` header (refreshed at most once
a minute for an unknown `kid`).

| Claim | Required value |
| --- | --- |
| `iss` | `https://securetoken.google.com/<project>` |
| `aud` | `<project>` |
| `sub` | Non-empty Identity Platform user ID |
| `exp` / `iat` / `auth_time` | Within 60 seconds of clock skew |

Projects: `dekki-prod` (production), `dekki-staging`,
`dekki-sandbox` (planned; see [sandbox](sandbox.md)). The project in
`iss` and `aud` must be the project the service is deployed for — a token
minted for staging does not authenticate against production. The server
takes the project from `DEKKI_IDENTITY_PLATFORM_PROJECT` (set per
environment by Terraform) and refuses to start without it; there is no
default (see #290).

Tokens are verified without I/O by the service: the deployment refreshes
the signing keys and hands them to the verifier. If verification fails
because the key set is stale, the caller refreshes the keys and retries
once.

## Guests

An anonymous Identity Platform sign-in becomes a **guest** principal. A
guest can create, join and play — no account is required to sit at a
table. The guest's memberships are tied to the guest principal, so keep
the same anonymous credential across sessions (the app stores it) or the
tables will not recognise the player.

The app self-heals a stored guest credential that can no longer produce
a token (#1750): a refresh the Secure Token endpoint rejects with a 400
signs up a fresh guest at once, and repeated transient refresh failures
(three in a row in a session) fall back to a fresh anonymous sign-up
instead of answering "unavailable" indefinitely. The stored credential
is only replaced once that sign-up succeeds, so a failed recovery keeps
the old guest. A fresh sign-up is a new principal: the old guest's
tables do not carry over. When token acquisition still fails, the app
surfaces which step failed — `token-refresh`, `anonymous-sign-up`,
`guest-config`, or `api-call` when the table-service call itself
failed — in the create-table error and logs, without logging tokens.

## Google and Apple sign-in

Google (`google.com`) and Apple (`apple.com`) providers are declared
in Terraform (`infra/modules/app/identity.tf`, #69) but created only
when the operator supplies their OAuth client credentials at apply
time (`google_sign_in` / `apple_sign_in` sensitive variables wired
through both environment roots; the apply workflow feeds them from
GitHub environment secrets `GOOGLE_SIGN_IN_TFVAR` /
`APPLE_SIGN_IN_TFVAR` as JSON objects — that apply path is what
keeps routine deploys from planning an enabled provider for
destruction. The plan/drift workflows (which run without a GitHub
environment) read the same JSON from the per-environment repo
secrets `STAGING_GOOGLE_SIGN_IN_TFVAR`,
`STAGING_APPLE_SIGN_IN_TFVAR`, `PRODUCTION_GOOGLE_SIGN_IN_TFVAR`,
and `PRODUCTION_APPLE_SIGN_IN_TFVAR` so they report neither false
drift nor provider destruction. The same JSON must be set in both
places per environment and kept in sync on rotation (including the
Apple secret re-mint), or plans will show false drift and an apply
could re-apply a stale credential — never Git). Once supplied,
the client secret also lives in Terraform state via the IdP config
resource: state access is secret access, and plan artifacts carry
it too. Until then no provider exists, the
app offers guest play only, and nothing about guest sign-in changes.
The Apple client secret is an ES256 JWT minted from the Sign in with
Apple key; it expires within six months and must be re-minted and
re-applied before expiry.

Web sign-in redirects are gated by Identity Platform authorized
domains: the Firebase defaults (`<project>.firebaseapp.com`,
`<project>.web.app`) plus each environment's play host
(`play.staging.dekki.games`, `play.dekki.games`), declared in the
same Terraform file.

The app side is complete but dormant: platform credential sources
(native Google, Google Identity Services One Tap on web, Sign in
with Apple native/web; Android Apple gated off until its callback
bounce endpoint lands) exchange provider ID tokens at
`accounts:signInWithIdp`, linking to the guest in place. A
provider button appears only when the build sets both its enable
define (`DEKKI_GOOGLE_SIGN_IN` / `DEKKI_APPLE_SIGN_IN`, fed by the
web deploy workflows from repo variables) and its public client
ID define (`DEKKI_GOOGLE_WEB_CLIENT_ID`,
`DEKKI_GOOGLE_IOS_CLIENT_ID`, `DEKKI_APPLE_SERVICES_ID`); until
the operator supplies those plus the IdP credentials above,
players see guest play only. Firebase Android/Apple/web app
registrations are Terraform (`infra/modules/firebase_apps`);
enabling a provider is configuration only, no code change.

## Upgrading a guest to an account

A principal is identified by `(iss, sub)` only — the sign-in provider is
not part of the identity (#292). Which upgrade path applies depends on
whether the UID changes:

- **In-place upgrade (same UID).** Linking a new credential to the guest
  with Firebase `linkWithCredential` keeps the Identity Platform UID, so
  the guest and the account are the same principal: the guest's tables,
  seats and chip stacks — and any in-flight request receipts — resolve
  automatically, with no linking flow involved.
- **Existing account (new UID).** Signing in with a credential that
  already belongs to a different account uses a different UID, so it is a
  different principal. The linking flow then requires proving control of
  **both** identities, and transfers the guest's memberships idempotently;
  conflicting membership pairs are held for an explicit resolution, and
  established member and ledger IDs are kept.

The linking RPCs are defined in
[`api/dekki/card/v1/account.proto`](../../api/dekki/card/v1/account.proto)
(`AccountLinkService`: `BeginAccountLink`, `ResolveAccountLinkConflict`,
`GetAccountLinkStatus`) and served by the service (#66). The linking flow's tokens are
never logged or persisted in link records: `BeginAccountLink` takes a
short-lived identity-provider token proving control of the target
credential, and the normal bearer token must independently authenticate
the guest.

## Local play: host-issued credentials

A device-hosted table has one authoritative host. The host issues
P-256-signed (ES256) reconnect credentials to its members:

| Claim | Required value |
| --- | --- |
| `iss` | `dekki-host:<sha256 of the host public key>` |
| `aud` | `dekki-local` |

Pairing uses the authenticated fingerprint from a QR code or a verified
short authentication string from the key exchange — the local code by
itself does not authenticate the host. Keep the local principal and
reconnect credential in secure device storage.

## Local development: test tokens

For local development only, `dekki-server` accepts test tokens when built
with the `test-principal` cargo feature and run with
`DEKKI_AUTH_MODE=test`:

- `test:<subject>` — a signed-in test principal.
- `test-guest:<subject>` — a guest test principal.

Start the server in one terminal:

```sh
cargo build --locked -p dekki-service --features test-principal
DEKKI_AUTH_MODE=test DEKKI_INTEROP_ADDR=127.0.0.1:8080 target/debug/dekki-server
```

In a second terminal, list the signed-in test principal's tables:

```sh
curl --silent --show-error --include -X POST http://127.0.0.1:8080/dekki.card.v1.CardTableService/ListMySessions \
  -H 'Content-Type: application/json' \
  -H 'Connect-Protocol-Version: 1' \
  -H 'Authorization: Bearer test:alice' \
  --data '{}'
```

Expect HTTP 200 with an empty JSON object on a fresh local server. An
absent or invalid token returns HTTP 401.

Test tokens must never be enabled in a production build: they accept any
well-formed token, and the server prints a warning when it starts in this
mode.

## Onboarding path for third-party apps

1. Create (or choose) an Identity Platform project for your app's users,
   or use the Dekki project's Identity Platform tenant for the
   environment you target (`dekki-prod`, `dekki-staging`, or
   `dekki-sandbox` once it exists).
2. Sign users in with the Identity Platform / Firebase Auth SDK for that
   project — anonymous sign-in for guests, or any provider for accounts.
3. Send the resulting ID token as `Authorization: Bearer <token>` on
   every RPC. Refresh it before it expires; the service allows 60 seconds
   of clock skew, no more.
4. Start with `GetRuleCatalog` (no membership required), then
   `CreateSession` to open a table as its owner. See the
   [quick start](README.md#quick-start).
5. Keep each mutation's request ID (see
   [idempotency and retries](idempotency-and-retries.md)) and poll
   `ReadEvents` by cursor (see
   [cursors and snapshots](cursors-and-snapshots.md)) — do not poll
   `GetSession` in a loop.

Do not put tokens, join codes or invite URLs in logs or analytics. The
server's own access logs hash table IDs and never log tokens, codes or
cards.
