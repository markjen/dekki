# Application module (`infra/modules/app`)

One instantiation per environment. Creates the cloud slice in
`docs/architecture.md`: Artifact Registry, the Cloud Run table service
with its own identity, the regional Firestore database with indexes,
receipt TTL, point-in-time recovery and a daily backup schedule
(#102; retention via `firestore_backup_retention`, restore procedure
in `docs/runbooks/dr.md`), KMS keys, the restricted audit bucket,
Secret Manager containers, Identity Platform, and the Cloud Tasks
timer queue.

## Resources and who may use them

| Resource | Identity that may use it |
| --- | --- |
| Cloud Run `dekki-table-service` | Publicly invocable (`allUsers` `run.invoker`) — correct for a public API: authentication happens in the app, where the #173 token verifiers check Identity Platform tokens on every request, so the public grant does not bypass auth. |
| Runtime identity `dekki-runtime-<env>` | The service itself. Holds `signerVerifier` on the invite-HMAC key, `cryptoKeyEncrypterDecrypter` on the two envelope keys, `objectCreator` on the audit bucket, `secretAccessor` per secret, `cloudtasks.enqueuer` on the timer queue, and the three write-only telemetry roles (`logWriter`, `metricWriter`, `cloudtrace.agent`) project-wide. Its `datastore.user` on the Firestore database is granted by the operator-only root (`infra/operator/`), not by this module — see the IAM note below. |
| Firestore `(default)` | Only the runtime identity (see the IAM note below). |
| KMS key ring `dekki-<env>` | Only the runtime identity, per key as above. Every key declares a 30-day `destroy_scheduled_duration` (`kms_destroy_scheduled_duration`, #102) — the window to cancel a scheduled key-version destruction; Cloud KMS fixes it at creation, so a longer window needs new keys. |
| Audit bucket `dekki-audit-<env>` | Runtime identity writes only; reads are via the project Owner for a controlled audit. No dedicated reader role yet (#97/#101). |
| Timer queue `dekki-timers-<env>` | Runtime identity enqueues; `dekki-invoker-<env>` invokes the callback (`POST /internal/timers/deliver`) with an OIDC token. The service verifies the token (RS256, audience the callback URL, `email` the invoker) in `crates/service/src/timer_gcp.rs` and runs the timeout through the command processor, so late/duplicate deliveries are no-ops. Timer config reaches the service as `DEKKI_TIMER_*` env vars on the Cloud Run container; the OIDC signing keys come from `DEKKI_TASK_JWKS_JSON`, refreshed by the deploy pipeline (#93) — without them the binary does not serve the callback. The callback URL is built from `var.service_url` (#289): the module cannot derive it from the service's own URI (Terraform rejects self-referential blocks at plan time), and the `run.app` hash is assigned by Google, not the project number — set it once per environment from the deployed service's URI. |
| Artifact Registry `dekki` | Deploy pipeline (#93) pushes; the apply identity already holds `artifactregistry.admin`. |

## Firestore query contract

The indexes are the query contract the store implementation must use
(or update in the same PR as any query change):

- `events` collection group, `(tableId ASC, cursor ASC)` — per-table
  ordered event reads. Events carry their `tableId` denormalized.
- `memberships` collection group, `(userId ASC, lastActivityAt DESC)`
  — recent resumable tables for a user.
- `hands` collection group, `(tableId ASC, settledAt DESC)` — per-table
  hand history.
- `ledger` collection group, `(tableId ASC, memberId ASC,
  createdAt ASC)` — chip ledger entries keyed by table and member.
- TTL (`expiresAt`, ACTIVE) on the `receipts` collection group only —
  transient receipts and equivalent ephemeral data. Nothing else
  expires.
- The `events.payload` field is exempt from indexing (large payloads
  are never queried).

## Firestore database IAM — no database-level policy

The google provider (8.12.0) has no
`google_firestore_database_iam_*` resource, and there is no
database-level IAM policy to call: the Firestore Admin API does not
implement `getIamPolicy` / `setIamPolicy` / `testIamPermissions` on a
database (verified live Nov 29, 2026: `GET ...:getIamPolicy` returns
404, `POST ...:testIamPermissions` returns 501 UNIMPLEMENTED). The
Firebase docs ("Manage databases", "Configure per-database access
permissions") confirm the mechanism: per-database access is a
PROJECT-level IAM binding with an IAM Condition on the database
resource name.

So `google_project_iam_member.runtime_firestore` in the
operator-only root (`infra/operator/`) grants
`roles/datastore.user` to the runtime identity at project level,
conditioned on `resource.name ==
"projects/<project>/databases/(default)"`. That is the narrowest
grant the platform offers for one database.

The binding lives in the operator root, not this module (#196,
owner decision Nov 29, 2026): the apply identity's conditional
`projectIamAdmin` only allows the three telemetry roles, so the #93
apply workflow (WIF apply identity) cannot create it — and
extending bootstrap's grantable roles with `roles/datastore.user`
was rejected, because the member clause of the condition does not
work (#137: IAM never populates `modifiedGrantsByMember`), so the
apply identity could then grant `datastore.user` to any member.
The operator root is applied by an authorized operator with a user
token only, never by CI.

Verify live with:

```sh
gcloud projects get-iam-policy dekki-staging
```

and look for the `roles/datastore.user` binding with the
`resource.name == "projects/dekki-staging/databases/(default)"`
condition on the runtime service account.

## Secrets

`var.secrets` (default empty) creates Secret Manager containers and
grants the runtime identity `secretAccessor` on each. Values are
never in Terraform: deliver them out of band (`gcloud secrets
versions add`) after apply. No secret values exist yet.

`var.invite_keys` (default `null`, which omits the invite secrets)
also creates Secret Manager containers — `dekki-invite-index-keys`
and `dekki-invite-wrap-key` — and grants the runtime identity
`secretAccessor` on each. An empty object provisions the containers;
set `index_version` and `wrap_version` only after the operator has
seeded both values, following the provisioning flow in
`docs/runbooks/deploy.md` ("Invite keys before deploying live
invites"). Both invite containers are included in the module's
`secrets` output.

## What this module deliberately does not do

- **No timer OIDC key refresh.** The callback verifies delivery tokens
  against Google's OIDC certs, loaded from `DEKKI_TASK_JWKS_JSON`.
  Terraform does not set that variable: the certs are public and
  rotate, so the deploy pipeline (#93) fetches and refreshes them.
  Until it does, the binary logs a warning and does not serve the
  callback — deliveries 404 rather than being accepted unverified.
- **No DNS.** DNS attaches per environment in `infra/envs/<env>/dns.tf`
  (#53), not in this module.
- **No audit reader role, no retention policy.** Erasure behavior is
  set by the data policy (#44) before beta.
