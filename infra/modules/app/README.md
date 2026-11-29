# Application module (`infra/modules/app`)

One instantiation per environment. Creates the cloud slice in
`docs/architecture.md`: Artifact Registry, the Cloud Run table service
with its own identity, the regional Firestore database with indexes
and receipt TTL, KMS keys, the restricted audit bucket, Secret Manager
containers, Identity Platform, and the Cloud Tasks timer queue.

## Resources and who may use them

| Resource | Identity that may use it |
| --- | --- |
| Cloud Run `dekki-table-service` | Publicly invocable (`allUsers` `run.invoker`); authentication is at the application layer via Identity Platform tokens. |
| Runtime identity `dekki-runtime-<env>` | The service itself. Holds `datastore.user` on the Firestore database, `signerVerifier` on the invite-HMAC key, `cryptoKeyEncrypterDecrypter` on the two envelope keys, `objectCreator` on the audit bucket, `secretAccessor` per secret, `cloudtasks.enqueuer` on the timer queue, and the three write-only telemetry roles (`logWriter`, `metricWriter`, `cloudtrace.agent`) project-wide. |
| Firestore `(default)` | Only the runtime identity (see the IAM note below). |
| KMS key ring `dekki-<env>` | Only the runtime identity, per key as above. |
| Audit bucket `dekki-audit-<env>` | Runtime identity writes only; reads are via the project Owner for a controlled audit. No dedicated reader role yet (#97/#101). |
| Timer queue `dekki-timers-<env>` | Runtime identity enqueues; the invoker identity and HTTP target are #94. |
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

## Firestore database IAM — provider gap

The google provider (8.12.0) has no
`google_firestore_database_iam_*` resource. The `datastore.user`
grant to the runtime identity is therefore applied by
`scripts/set-firestore-db-iam.sh` (invoked by a `terraform_data`
provisioner) through the Firestore Admin API, under the apply
identity's `roles/datastore.owner`
(`datastore.databases.setIamPolicy`). A project-level
`google_project_iam_member` cannot do it: the apply identity's
conditional `projectIamAdmin` only allows the three telemetry roles.
The script is idempotent and re-runs only when its inputs change.
Replace it with the native resource if the provider adds one. It needs
`gcloud` on PATH for the access token unless
`GOOGLE_OAUTH_ACCESS_TOKEN` is set — the #93 apply workflow must
install it (setup-gcloud).

Verify live with:

```sh
gcloud firestore databases get-iam-policy --database='(default)' --project=dekki-staging
```

## Secrets

`var.secrets` (default empty) creates Secret Manager containers and
grants the runtime identity `secretAccessor` on each. Values are
never in Terraform: deliver them out of band (`gcloud secrets
versions add`) after apply. No secret values exist yet.

## What this module deliberately does not do

- **No service env vars yet.** The service is a stub that reads no
  config; the service PR adds them when it reads config.
- **No DNS.** DNS attaches per environment in `infra/envs/<env>/dns.tf`
  (#53), not in this module.
- **No timer target.** The Cloud Tasks queue is created targetless;
  #94 wires the HTTP target and the `dekki-invoker-<env>` identity.
- **No audit reader role, no retention policy.** Erasure behavior is
  set by the data policy (#44) before beta.
