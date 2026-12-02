# Web-hosting module (`infra/modules/web`)

Firebase Hosting for the Dekki web app, plus the Cloud Run custom
domain for the table service's API — one instantiation per
environment. See `infra/README.md` (Web hosting, #61) for the apply
record and the remaining manual steps.

## What each instantiation gets

| Resource | Purpose |
| --- | --- |
| `google_firebase_hosting_site` | Firebase Hosting site for the `play.` host. Staging uses the project's existing default site (`dekki-staging`); see the import step below. |
| `google_firebase_hosting_custom_domain` | `play.<subdomain>.dekki.games` on that site. Managed TLS is automatic (Let's Encrypt; the zone's CAA already allows it). |
| `google_cloud_run_domain_mapping` | `api.<subdomain>.dekki.games` → the table service. Google-managed certificate is automatic (`pki.goog` is in the zone's CAA). |
| `google_dns_record_set` (A + AAAA) | `play.` → Firebase Hosting's anycast addresses (variables `firebase_hosting_ipv4_addresses` / `firebase_hosting_ipv6_addresses`, documented defaults). |
| `google_dns_record_set` (CNAME) | `api.` → `ghs.googlehosted.com.` (Cloud Run domain-mapping convention). |

Provider note: the Firebase Hosting resources exist only in the
`hashicorp/google-beta` provider in 8.x — the GA `google` provider
has no `firebase_hosting_*` resources (verified against the 8.12.0
schemas). The DNS record sets and the Cloud Run domain mapping stay
on the GA provider; each environment root configures a `google-beta`
provider block with the same project/quota settings as its `google`
block.

## Instantiations

| Instantiation | Hosts | Root | Status |
| --- | --- | --- | --- |
| Staging | `play.staging.dekki.games`, `api.staging.dekki.games` | `infra/envs/staging/web.tf` | Code in this PR, gated off by default (`var.enable_web = false`); flip it once the site import and the domain verification below are done, then apply through the reviewed apply path. |
| Production | `play.dekki.games`, `api.dekki.games` | `infra/envs/production/web.tf` | Gated off by default (`var.enable_web = false`, #320): the production root applies with web hosting disabled. Do not flip `enable_web` to true until #53's apex zone + registrar delegation are live and dekki-prod is a Firebase project (release issue). |
| Sandbox | — | — | With the sandbox env root, when it exists. |

The apex info site (#62) gets its own named Firebase site, not a
second instantiation of this module — coordinate with #62's
`site*.tf` so the two do not collide.

## First-apply steps (staging)

1. **Import the existing default site.** The staging project is
   already a Firebase project and its default site `dekki-staging`
   already exists, so the site resource must be imported, not
   created:
   ```sh
   terraform -chdir=infra/envs/staging import 'module.web[0].google_firebase_hosting_site.site' 'projects/dekki-staging/sites/dekki-staging'
   ```
   If the import is skipped, the first apply fails trying to create
   a site that already exists. The import needs the module
   instantiated, so flip `var.enable_web` to `true` in the same
   follow-up that does the import — do not flip it before the
   import and verification are ready, or the automatic staging
   apply fails (see `infra/envs/staging/web.tf`).
2. **Verify the base domain for the project.** Cloud Run domain
   mappings require ownership of the base domain (`dekki.games`) to
   be verified for the project the first time it is used (Search
   Console verification, once per project — unless the domain was
   purchased from Google). The `api.` mapping create fails until
   that verification is in place.
3. **Confirm the Firebase DNS values.** The `play.` A/AAAA records
   use Firebase Hosting's documented anycast addresses
   (`199.36.158.100`, `2620:0:890::100`). After the first apply,
   read the module output `custom_domain_required_dns_updates` and the
   Firebase console's verification response: if Firebase shows
   different addresses or an additional record (e.g. an ownership
   TXT), update the variables / add the record and re-apply. Do not
   hand-create DNS records — everything is Terraform-managed.
4. **Wait for the certificates.** Firebase provisions the
   `play.` managed certificate once the A records resolve (usually
   within a few hours, up to 24); the Cloud Run managed certificate
   for `api.` takes a similar time after the CNAME propagates.
   Verify with `curl -sI https://play.staging.dekki.games/` and a
   CORS preflight from that origin to
   `https://api.staging.dekki.games` (see `infra/README.md`).

## What this module deliberately does not do

- **No CI deploy.** `firebase.json` at the repo root is the deploy
  config, but the workflow that builds the Flutter web app and runs
  `firebase deploy --only hosting` (`.github/workflows/web-deploy.yml`)
  is blocked on the deploy-identity decision (#61 scope comment) —
  it is not in this PR. Note `firebase.json` pins
  `"site": "dekki-staging"`: the production deploy needs its own
  target (`firebase use` / `--site dekki-prod`) once the prod site
  exists — do not deploy the staging config at the prod site.
- **No app-link association files.** `assetlinks.json` /
  `apple-app-site-association` are blocked on a pinned staging
  signing key and the Apple Team ID respectively — no placeholder
  values are invented. `firebase.json` already carries the
  `Content-Type: application/json` header rules for them, so they
  are served correctly once the files land.
- **No native app-link wiring.** Android `autoVerify` intent-filter,
  iOS associated-domains entitlement and the Dart initial-link handler
  are a mobile follow-up, not this module.
- **No production apply.** See the instantiations table above.
