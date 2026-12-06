# Web-hosting module (`infra/modules/web`)

Firebase Hosting for the Dekki web app, plus the Cloud Run custom
domain for the table service's API — one instantiation per
environment. See `infra/README.md` (Web hosting, #61) for the apply
record and the remaining manual steps.

## What each instantiation gets

| Resource | Purpose |
| --- | --- |
| `google_firebase_hosting_site` | Firebase Hosting site for the `play.` host. Staging uses the project's existing default site (`dekki-staging`); production uses its default site (`dekki-prod`); see the import step below. |
| `google_firebase_hosting_custom_domain` | `play.<subdomain>.dekki.games` on that site. Managed TLS is automatic (Let's Encrypt; the zone's CAA already allows it). |
| `google_cloud_run_domain_mapping` | `api.<subdomain>.dekki.games` → the table service. Google-managed certificate is automatic (`pki.goog` is in the zone's CAA). |
| `google_dns_record_set` (CNAME) | `play.` → `<site-id>.web.app` (Firebase verifies subdomain ownership from this CNAME — see below). |
| `google_dns_record_set` (A / AAAA) | Apex `dekki.games` → Firebase Hosting's anycast addresses (`199.36.158.100` / `2620:0:890::100`) — apex instantiation only; a CNAME cannot live at the apex. The A record routes apex traffic to Firebase Hosting; the apex custom domain itself lives on the landing site (`infra/envs/production/landing.tf`, #62). |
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
| Staging | `play.staging.dekki.games`, `api.staging.dekki.games` | `infra/envs/staging/web.tf` | Live: `enable_web` flipped on Dec 4 2026 (#61 hosting driver); the `api.` mapping stays gated off (`enable_api_mapping = false`) until dekki.games is verified for dekki-staging — see below. |
| Production | `play.dekki.games`, `api.dekki.games` | `infra/envs/production/web.tf` | Flipped on Dec 5 2026 (draft PR #507 — apex zone delegated Dec 4, dekki-prod a Firebase project since Dec 5). Apply pending the operator steps below: the site import + first prod apply wait for the prod table service to exist (#304 prod-first-apply driver); the `api.` mapping stays gated off (`enable_api_mapping = false`) until dekki.games is verified for dekki-prod — see below. The apex `dekki.games` no longer lives on this module's site: it moved to the landing site `dekki-landing` on Dec 5 2026 (#62, landing PR) — see `infra/envs/production/landing.tf`. |
| Sandbox | — | — | With the sandbox env root, when it exists. |

The apex info site (#62) has its own named Firebase site
(`dekki-landing`, `infra/envs/production/landing.tf`), not a second
instantiation of this module — the apex custom domain moved off this
module's site onto it on Dec 5 2026. Do not re-add an apex custom
domain here.

## First-apply steps (staging)

To run right after merge (Dec 4 2026; #61 hosting driver — see
`infra/README.md` for the apply record):

1. **Import the existing default site.** The staging project is
   already a Firebase project and its default site `dekki-staging`
   already exists, so the site resource must be imported, not
   created:
   ```sh
   terraform -chdir=infra/envs/staging import 'module.web[0].google_firebase_hosting_site.site' 'projects/dekki-staging/sites/dekki-staging'
   ```
   The import needs the module instantiated, so it runs right
   after the `enable_web` flip lands on main — before any other
   apply (the automatic staging apply on the next server push
   would otherwise fail creating the already-existing site).
2. **Verify the base domain for the project.** Cloud Run domain
   mappings require ownership of the base domain (`dekki.games`) to
   be verified for the project the first time it is used (Search
   Console verification, once per project — unless the domain was
   purchased from Google). The `api.` mapping create fails until
   that verification is in place. Status Dec 4 2026: NOT verified
   for dekki-staging (`gcloud domains list-user-verified` has no
   dekki.games entry; the Search Console and Site Verification
   APIs reject the operator token for insufficient scopes, and
   service-account impersonation is denied) — verification is a
   browser step in Search Console. Until it is done, the staging
   instantiation sets `enable_api_mapping = false` so applies stay
   green; flip it to true in a follow-up once verification is
   done, then re-apply.
3. **Confirm the Firebase DNS values.** The `play.` record is a
   CNAME to `<site-id>.web.app` — Firebase verifies subdomain
   ownership from that CNAME. (The first apply used Firebase
   Hosting's documented anycast A/AAAA addresses instead; the
   verification response showed ownership `OWNERSHIP_MISSING`,
   desired CNAME `ADD` and the AAAA flagged `REMOVE`, and
   `play.staging.dekki.games` answered 404 until the CNAME fix
   landed — Dec 5 2026.) After any apply, read the module output
   `custom_domain_required_dns_updates` and the Firebase console's
   verification response: if Firebase shows an additional record
   (e.g. an ownership TXT), add it and re-apply. Do not
   hand-create DNS records — everything is Terraform-managed.
4. **Wait for the certificates.** Firebase provisions the
   `play.` managed certificate once the CNAME resolves (usually
   within a few hours, up to 24); the Cloud Run managed certificate
   for `api.` takes a similar time after the CNAME propagates.
   Verify with `curl -sI https://play.staging.dekki.games/` and a
   CORS preflight from that origin to
   `https://api.staging.dekki.games` (see `infra/README.md`).

## First-apply steps (production)

To run right after merge (Dec 5 2026; #61 hosting driver — see
`infra/README.md` for the apply record). **Do not run these until
the prod table service exists** (#304 prod-first-apply driver):
the import must land between this PR's merge and the next
production apply, and the service must exist before that apply.

1. **Import the existing default site.** dekki-prod is a Firebase
   project since Dec 5 2026 and its default site `dekki-prod`
   already exists, so the site resource must be imported, not
   created — same as staging:
   ```sh
   terraform -chdir=infra/envs/production import 'module.web[0].google_firebase_hosting_site.site' 'projects/dekki-prod/sites/dekki-prod'
   ```
   The import needs the module instantiated, so it runs right
   after the `enable_web` flip lands on main — before any other
   production apply (the #304 deploy chain's next apply would
   otherwise fail creating the already-existing site).
2. **Verify the base domain for the project.** Same as staging:
   Cloud Run domain mappings require ownership of the base domain
   (`dekki.games`) to be verified for the project the first time
   it is used (Search Console verification, once per project).
   Status Dec 5 2026: NOT verified for dekki-prod (`gcloud
   domains list-user-verified` has no dekki.games entry) —
   verification is a browser step in Search Console. Until it is
   done, the production instantiation sets
   `enable_api_mapping = false` so applies stay green; flip it to
   true in a follow-up once verification is done, then re-apply.
3. **Confirm the Firebase DNS values.** The `play.` record is a
   CNAME to `<site-id>.web.app`; the apex A record is A-only to
   Firebase Hosting's anycast address (`199.36.158.100`) — a CNAME
   cannot live at the apex. The apex custom domain no longer lives
   in this module: it moved to the landing site on Dec 5 2026 (#62,
   `infra/envs/production/landing.tf`), and its verification
   response now lives in the production root's
   `landing_apex_custom_domain_required_dns_updates` output. After
   any apply, read the module output
   `custom_domain_required_dns_updates` (play.): if Firebase shows
   an additional record (e.g. an ownership TXT), add it and
   re-apply. Do not hand-create DNS records — everything is
   Terraform-managed.
4. **Wait for the certificates.** Firebase provisions the
   `play.` managed certificate once the CNAME resolves (usually
   within a few hours, up to 24). (The apex managed certificate
   provisions on the landing site now, not here.) Verify with
   `curl -sI https://play.dekki.games/` (see `infra/README.md`).

## What this module deliberately does not do

- **CI deploy.** `.github/workflows/web-deploy.yml` builds the
  Flutter web app (staging flavor) and runs
  `firebase deploy --only hosting` on push to main touching the
  web app or the hosting config. It authenticates as the existing
  dekki-deploy-staging identity via the github-deploy WIF provider
  (the provider condition accepts both deploy.yml and
  web-deploy.yml workflow_refs; see `infra/bootstrap/main.tf`) —
  no new identity, no long-lived token. The deploy identity holds
  `roles/firebasehosting.admin` for the deploy step (also in
  bootstrap). `firebase.json` pins `"site": "dekki-staging"`: the
  production deploy needs its own target (`firebase use` /
  `--site dekki-prod`) once the prod site exists — do not deploy
  the staging config at the prod site.
- **No app-link association files.** `assetlinks.json` /
  `apple-app-site-association` are blocked on a pinned staging
  signing key and the Apple Team ID respectively — no placeholder
  values are invented. `firebase.json` already carries the
  `Content-Type: application/json` header rules for them, so they
  are served correctly once the files land.
- **No native app-link wiring.** Android `autoVerify` intent-filter,
  iOS associated-domains entitlement and the Dart initial-link handler
  are a mobile follow-up, not this module.
- **No production apply yet.** See the production first-apply
  steps above: the apply waits for the prod table service (#304)
  plus the site import. No prod web-deploy job either — the
  production `firebase deploy --only hosting` job and any CSP
  changes for prod depend on the prod service URL, which is not
  known yet; they are follow-ups, not this PR.
