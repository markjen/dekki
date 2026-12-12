# Firestore disaster recovery

Use this runbook for a Firestore restore drill or a data-loss incident.
The app module declares a regional Native-mode database named
`(default)` in each environment, with point-in-time recovery (PITR)
enabled and a daily backup schedule (`infra/modules/app/main.tf`).
Backups are kept 7 days in staging and 35 days in production
(`firestore_backup_retention`). The default region is `us-central1`
for `dekki-staging` and `dekki-prod`. Read the actual database location
and recovery settings before choosing a recovery point: declared in
Terraform is not the same as applied, so confirm PITR and the schedule
are live in the environment before relying on them. The protected
apply and the staging restore drill are tracked in
[#102](https://github.com/markjen/dekki/issues/102).

A database recovery restores the Firestore collections in that copy.
That includes table sessions: the service keeps them in the environment's
`(default)` database (`DEKKI_STORE=firestore:<project>`, #290). It also
covers the name-report queue when the service stores reports in Firestore.
Check the running revision's `DEKKI_STORE` before promising table recovery. [Report storage](reports.md#where-reports-live) ·
[Cloud table storage work](https://github.com/markjen/dekki/issues/290)

## Staging restore drill

Use an operator identity with Firestore backup read and restore permissions
on staging. Select a ready backup of the staging `(default)` database
that contains a known synthetic record. Record its expected value and the
backup timestamp. The daily backup schedule is declared in Terraform
(`infra/modules/app/main.tf`), so if there is no such backup, first
check whether the schedule has been applied to staging and has had a
day to produce one; record the blocker on #102 either way.

```bash
project=dekki-staging
gcloud firestore databases describe --project="$project" --database='(default)' \
  --format='yaml(name,locationId,pointInTimeRecoveryEnablement,earliestVersionTime)'
location=$(gcloud firestore databases describe --project="$project" \
  --database='(default)' --format='value(locationId)')
gcloud firestore backups list --project="$project" --location="$location" \
  --format='table(name,database,state,snapshotTime,expireTime)'
```

Set `backup` to the full resource name from the selected row. Restore
to a fresh database ID. The restore creates a separate database in the
backup's location and leaves the staging service on its current database.
[Firestore backup restore](https://docs.cloud.google.com/firestore/native/docs/backups)

```bash
restore_id="dr-drill-$(date -u +%Y%m%d-%H%M%S)"
[[ "$backup" == "projects/dekki-staging/locations/$location/backups/"* ]] &&
  gcloud firestore databases restore --project=dekki-staging \
    --source-backup="$backup" --destination-database="$restore_id"
```

After the restore succeeds, inspect that database and verify the synthetic
record and any indexes the verification query needs. Keep the restored
database out of serving configuration. Record the backup timestamp, UTC
restore request and completion times, elapsed time, operation ID, test
result and cleanup status on #102. Record only metadata and pass/fail.
Arrange cleanup of the temporary database with the operator after the
evidence has been recorded. A completed restore operation measures the
database restore time. Service recovery also includes verification and
cutover time.

## Recover to a point in time

Identify the first bad write or the last known good timestamp. Choose an
earlier whole UTC minute within the retention window shown by the source
database's `earliestVersionTime`. PITR is declared enabled in
Terraform for every environment and must be live for a clone time
older than one hour (standard PITR covers up to 7 days). If the chosen
time is unavailable, check for a ready backup from before the incident
and record the expected data loss window. [Firestore PITR](https://docs.cloud.google.com/firestore/native/docs/use-pitr)

For an approved recovery, use explicit values for `project`, `snapshot_time`
and an unused `restore_id` in that project. Keep the current database intact.

```bash
gcloud firestore databases clone --project="${project:?}" \
  --source-database="projects/$project/databases/(default)" \
  --snapshot-time="${snapshot_time:?}" --destination-database="${restore_id:?}"
```

Compare the restored copy with the known good state before reconciling
any writes. If the incident affects the serving database, coordinate
traffic and writes with the operator before proposing a cutover. Verify
the runtime identity's database binding, necessary indexes, and
recoverability of encrypted data on the destination before accepting
traffic. Use the reviewed deployment path and retain the source for
reconciliation and rollback. [Deploy runbook](deploy.md)

## Keys and regional outages

- Keep historical key versions available for retained encrypted data.
  Rotation creates a new version for new use. Resolve which versions
  protect retained data before retiring any version. If a required
  version is scheduled for destruction, have the key owner restore
  it to the disabled state before the deadline, then re-enable it
  after approval and verify access through the normal identity.
  Data encrypted with a destroyed Dekki-managed key version cannot
  be decrypted. Destruction protection: every app-module key
  declares a 30-day `destroy_scheduled_duration`
  (`kms_destroy_scheduled_duration` in `infra/modules/app/`), so a
  version scheduled for destruction stays restorable for 30 days —
  that is the deadline above. Cloud KMS fixes the duration at key
  creation and it cannot be lengthened afterwards; a longer window
  means new keys plus a re-encryption migration, decided on
  [#102](https://github.com/markjen/dekki/issues/102), not a
  variable change. [Cloud KMS key version states](https://docs.cloud.google.com/kms/docs/key-states)
- The current database is regional. Restores from scheduled backups and
  PITR clones stay in the source location, so they provide data
  recovery within that location. During a regional outage, track
  provider recovery and keep traffic on the last verified serving
  configuration or declare the service unavailable if it cannot
  operate safely. Recovery in a different region needs a separately
  reviewed data-copy and cutover plan. [Restore locations](https://docs.cloud.google.com/firestore/docs/reference/rest/v1/projects.databases/restore)
