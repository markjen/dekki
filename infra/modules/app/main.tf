# Dekki application module.
#
# Creates one environment's cloud slice (see infra/README.md and
# docs/architecture.md). The runtime identity is dekki-runtime-<env>;
# every grant to it is at RESOURCE level, using the admin roles the
# apply identity already holds — except the three write-only telemetry
# roles, which are project-level (the apply identity's conditional
# projectIamAdmin allows exactly those). The Firestore database grant
# is NOT in this module: there is no database-level IAM policy (the
# Firestore Admin API does not implement get/setIamPolicy on a
# database — it returns 404/501), so per-database access is a
# PROJECT-level binding with an IAM condition on the database
# resource name, and the apply identity's conditional projectIamAdmin
# cannot grant it. It lives in the operator-only root
# (infra/operator/) instead — see README.md (#196).

locals {
  common_labels = {
    app        = "dekki"
    env        = var.env
    managed_by = "terraform"
  }

  invite_secrets = var.invite_keys == null ? {} : {
    DEKKI_INVITE_INDEX_KEYS = {
      name    = "dekki-invite-index-keys"
      version = var.invite_keys.index_version
    }
    DEKKI_INVITE_WRAP_KEY = {
      name    = "dekki-invite-wrap-key"
      version = var.invite_keys.wrap_version
    }
  }
  managed_secrets = setunion(var.secrets, toset([for secret in local.invite_secrets : secret.name]))

  # KMS rotation: 90 days. Architecture requires rotation at least
  # annually; the service resolves invite lookups against both the
  # current and previous HMAC key versions until reindexed.
  key_rotation_period = "7776000s"

  # Project-level telemetry for the runtime identity. These three
  # roles are exactly local.grantable_roles in the bootstrap root, so
  # the apply identity's conditional projectIamAdmin can grant them.
  telemetry_roles = [
    "roles/logging.logWriter",
    "roles/monitoring.metricWriter",
    "roles/cloudtrace.agent",
  ]

  # Timer callback URL (#94, #289): the service's own URL plus
  # /internal/timers/deliver, also the OIDC audience for delivery
  # tokens. Built from var.service_url, NOT from
  # google_cloud_run_v2_service.table.uri — the service resource may
  # not reference its own attributes (Terraform rejects
  # self-referential blocks at plan time, while validate passes).
  # Empty when var.service_url is unset: the env var is then omitted
  # and the service runs with timers disabled.
  timer_callback_url = var.service_url == "" ? "" : "${var.service_url}/internal/timers/deliver"
}

# ------------------------------------------------------- runtime identity
# dekki-runtime-<env> is the Cloud Run table service's identity
# (naming convention from #137). All Firestore/KMS/secret/bucket
# access goes through it; nothing else holds these grants.

resource "google_service_account" "runtime" {
  project      = var.project_id
  account_id   = "dekki-runtime-${var.env}"
  display_name = "dekki ${var.env} table service"
  description  = "Identity of the Cloud Run table service for dekki ${var.env}. Route all Firestore operations through it."
}

resource "google_project_iam_member" "runtime_telemetry" {
  for_each = toset(local.telemetry_roles)

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.runtime.email}"
}

# ------------------------------------------------------- Artifact Registry
# The deploy pipeline (#93) pushes the service image here. The apply
# identity already holds artifactregistry.admin project-wide, so no
# repository-level grant is needed; the runtime identity never pulls
# images (Cloud Run uses the service agent for that).

resource "google_artifact_registry_repository" "dekki" {
  project       = var.project_id
  location      = var.region
  repository_id = "dekki"
  description   = "Container images for the Dekki table service (${var.env})."
  format        = "DOCKER"
  labels        = local.common_labels
}

# ------------------------------------------------------------- Cloud Run
# Skeleton service until #93 deploys the real image: the hello image
# proves the wiring (identity, ingress, scaling) and gives the deploy
# pipeline a target to replace via var.service_image. Request-based
# billing (cpu_idle) with zero minimum instances and a capped maximum.
# The timer env vars below are the service's Cloud Tasks config (#94);
# the OIDC signing keys arrive as secret env vars (var.idp_jwks_secret
# / var.task_jwks_secret): the deploy pipeline (#93) fetches Google's
# certs into Secret Manager on every deploy (a new version only
# when the keys changed, #1748); the runtime identity reads `latest`
# at instance start. Authentication is at the
# application layer (Identity Platform tokens), so the service is
# publicly invocable; the runtime identity, not the caller, holds all
# data access.

resource "google_cloud_run_v2_service" "table" {
  project             = var.project_id
  name                = "dekki-table-service"
  location            = var.region
  description         = "Dekki table service (${var.env})."
  deletion_protection = true
  ingress             = "INGRESS_TRAFFIC_ALL"
  labels              = local.common_labels

  template {
    service_account = google_service_account.runtime.email

    containers {
      image = var.service_image

      ports {
        container_port = 8080
        name           = "http1"
      }

      # Cloud config (#290): the binary binds 0.0.0.0:${PORT:-8080} on
      # its own (Cloud Run injects PORT), so no DEKKI_INTEROP_ADDR is
      # set here. The Identity Platform project and the one allowed
      # browser origin are set explicitly: without them the binary
      # refuses to start in identity-platform mode instead of
      # verifying tokens against the wrong project or serving CORS
      # for a default origin.
      env {
        name  = "DEKKI_IDENTITY_PLATFORM_PROJECT"
        value = var.project_id
      }

      env {
        name  = "DEKKI_INTEROP_ORIGIN"
        value = var.allowed_origin
      }

      # Table state lives in this environment's (default) Firestore
      # database (#290). The binary refuses to start in
      # identity-platform mode without a durable store, so a revision
      # can never silently fall back to per-instance memory. Reading
      # the project from the database resource makes the revision wait
      # for the database on first apply. The runtime identity's
      # datastore.user grant is operator-held (infra/operator).
      env {
        name  = "DEKKI_STORE"
        value = "firestore:${google_firestore_database.default.project}"
      }

      # JWKS secrets (#93): the deploy workflow fetches Google's certs
      # into these Secret Manager secrets on every deploy, writing a
      # new version only when the keys changed (#1748); the service
      # reads `latest` at instance start.
      # The containers are owned by the deploy workflow, not by this
      # module — Cloud Run refuses to deploy a revision referencing a
      # secret with no versions, so Terraform-owned containers would
      # deadlock the first apply (containers created, service update
      # fails for lack of versions, versions writable only after the
      # containers exist). This module only wires the references and
      # grants the runtime identity secretAccessor on them.
      env {
        name = "DEKKI_IDP_JWKS_JSON"
        value_source {
          secret_key_ref {
            secret  = var.idp_jwks_secret
            version = "latest"
          }
        }
      }

      env {
        name = "DEKKI_TASK_JWKS_JSON"
        value_source {
          secret_key_ref {
            secret  = var.task_jwks_secret
            version = "latest"
          }
        }
      }

      # Attach invite keys only after the operator has seeded versions.
      # Refer to the IAM grant so Cloud Run waits for runtime access.
      dynamic "env" {
        for_each = { for name, secret in local.invite_secrets : name => secret if secret.version != null }
        content {
          name = env.key
          value_source {
            secret_key_ref {
              secret  = google_secret_manager_secret_iam_member.secrets_accessor[env.value.name].secret_id
              version = tostring(env.value.version)
            }
          }
        }
      }

      # Cloud Tasks timer config (#94). The callback URL is also the
      # OIDC audience for delivery tokens; the invoker email is the
      # identity the tokens are minted as (see tasks.tf). The callback
      # URL comes from var.service_url (local.timer_callback_url),
      # never from this resource's own uri (#289: self-referential).
      # The block is omitted while var.service_url is unset, and the
      # service then runs with timers disabled.
      env {
        name  = "DEKKI_TIMER_PROJECT_ID"
        value = var.project_id
      }

      env {
        name  = "DEKKI_TIMER_LOCATION"
        value = var.region
      }

      env {
        name  = "DEKKI_TIMER_QUEUE"
        value = google_cloud_tasks_queue.timers.name
      }

      dynamic "env" {
        for_each = local.timer_callback_url != "" ? [local.timer_callback_url] : []
        content {
          name  = "DEKKI_TIMER_CALLBACK_URL"
          value = env.value
        }
      }

      env {
        name  = "DEKKI_TIMER_INVOKER_EMAIL"
        value = google_service_account.timer_invoker.email
      }

      resources {
        limits = {
          cpu    = var.service_cpu
          memory = var.service_memory
        }
        # CPU only allocated during request processing: request-based
        # billing, no idle cost at zero minimum instances.
        cpu_idle = true
      }
    }

    scaling {
      min_instance_count = var.min_instances
      max_instance_count = var.max_instances
    }
  }
}

resource "google_cloud_run_v2_service_iam_member" "table_public_invoker" {
  project  = var.project_id
  location = google_cloud_run_v2_service.table.location
  name     = google_cloud_run_v2_service.table.name
  role     = "roles/run.invoker"
  member   = "allUsers"
}

# -------------------------------------------------------------- Firestore
# Single regional Standard database, Native mode. Delete protection is
# on: tearing the environment down requires disabling it first.
# Point-in-time recovery is on (#102): reads and clones can target any
# whole minute within the past 7 days (the standard PITR window; the
# provider exposes version_retention_period as computed-only, so a
# longer window is not declarable here). The daily backup schedule
# below covers recovery points older than that. Restore procedure:
# docs/runbooks/dr.md.
# Indexes and TTL below are the query contract in docs/architecture.md:
# per-table event reads by cursor, per-user membership by recency,
# per-table hand history, per-member ledger entries, and TTL only on
# transient receipts (expiresAt).

resource "google_firestore_database" "default" {
  project                           = var.project_id
  name                              = "(default)"
  location_id                       = var.region
  type                              = "FIRESTORE_NATIVE"
  concurrency_mode                  = "OPTIMISTIC"
  app_engine_integration_mode       = "DISABLED"
  delete_protection_state           = "DELETE_PROTECTION_ENABLED"
  deletion_policy                   = "ABANDON"
  point_in_time_recovery_enablement = "POINT_IN_TIME_RECOVERY_ENABLED"
}

# Daily scheduled backups of the (default) database (#102). Retention
# is per environment (var.firestore_backup_retention): 7 days by
# default for staging, longer in production. Deleting the schedule
# stops future backups; backups already taken expire on their own
# retention clock.
resource "google_firestore_backup_schedule" "daily" {
  project   = var.project_id
  database  = google_firestore_database.default.name
  retention = var.firestore_backup_retention

  daily_recurrence {}
}

# Per-table event reads: collection-group query on events, scoped by
# tableId, ordered by cursor. Events carry their tableId denormalized
# so the ordered query stays within one table.
resource "google_firestore_index" "events_by_cursor" {
  project     = var.project_id
  database    = google_firestore_database.default.name
  collection  = "events"
  query_scope = "COLLECTION_GROUP"
  api_scope   = "ANY_API"

  fields {
    field_path = "tableId"
    order      = "ASCENDING"
  }
  fields {
    field_path = "cursor"
    order      = "ASCENDING"
  }
}

# Account table index: recent resumable tables for a user.
resource "google_firestore_index" "memberships_by_recency" {
  project     = var.project_id
  database    = google_firestore_database.default.name
  collection  = "memberships"
  query_scope = "COLLECTION_GROUP"
  api_scope   = "ANY_API"

  fields {
    field_path = "userId"
    order      = "ASCENDING"
  }
  fields {
    field_path = "lastActivityAt"
    order      = "DESCENDING"
  }
}

# Per-table hand history, newest first.
resource "google_firestore_index" "hands_by_table" {
  project     = var.project_id
  database    = google_firestore_database.default.name
  collection  = "hands"
  query_scope = "COLLECTION_GROUP"
  api_scope   = "ANY_API"

  fields {
    field_path = "tableId"
    order      = "ASCENDING"
  }
  fields {
    field_path = "settledAt"
    order      = "DESCENDING"
  }
}

# Chip ledger entries keyed by table and member, in order.
resource "google_firestore_index" "ledger_by_member" {
  project     = var.project_id
  database    = google_firestore_database.default.name
  collection  = "ledger"
  query_scope = "COLLECTION_GROUP"
  api_scope   = "ANY_API"

  fields {
    field_path = "tableId"
    order      = "ASCENDING"
  }
  fields {
    field_path = "memberId"
    order      = "ASCENDING"
  }
  fields {
    field_path = "createdAt"
    order      = "ASCENDING"
  }
}

# Keyed-index scans: scoped by index, ordered by key. `list_entries`
# filters `index` for equality and ranges and orders on `key`, so the
# composite index scopes the scan to the named index before the page
# limit applies (#356).
resource "google_firestore_index" "keyed_entries_by_index_key" {
  project     = var.project_id
  database    = google_firestore_database.default.name
  collection  = "keyed_entries"
  query_scope = "COLLECTION"
  api_scope   = "ANY_API"

  fields {
    field_path = "index"
    order      = "ASCENDING"
  }
  fields {
    field_path = "key"
    order      = "ASCENDING"
  }
}

# TTL only on transient receipts: a receipt document expires at its
# expiresAt timestamp. No other collection gets TTL (hands, events and
# ledger entries are retained per the history policy).
resource "google_firestore_field" "receipts_ttl" {
  project    = var.project_id
  database   = google_firestore_database.default.name
  collection = "receipts"
  field      = "expiresAt"

  # Presence of the block enables TTL (state is provider-computed);
  # documents expire at the expiresAt timestamp.
  ttl_config {}
}

# Large event payloads are never queried: exempt the payload field
# from indexing (empty index config), per docs/architecture.md. If a
# future query needs it, remove this exemption in the same change.
resource "google_firestore_field" "events_payload_exempt" {
  project    = var.project_id
  database   = google_firestore_database.default.name
  collection = "events"
  field      = "payload"

  index_config {}
}

# Firestore data access for the runtime identity is NOT granted
# here: there is no database-level IAM policy (the Firestore Admin
# API does not implement get/setIamPolicy on a database), so
# per-database access is a PROJECT-level binding with an IAM
# condition on the database resource name, and the apply identity's
# conditional projectIamAdmin cannot grant it. The binding lives in
# the operator-only root (infra/operator/) — see README.md (#196).

# --------------------------------------------------------------------- KMS
# Three keys, usable only by the table-service identity: the invite
# HMAC key (MAC purpose — HMAC-SHA256 over the normalized code), the
# invite-code envelope key, and the audit envelope key (deck order and
# salt). The two envelope keys rotate every 90 days; the HMAC key
# cannot auto-rotate (Cloud KMS forbids rotation schedules on MAC
# keys), so it has no rotation_period — rotate it by creating a new
# key version when the invite HMAC key is rotated (#60).
#
# Destruction protection (#102): every key declares
# destroy_scheduled_duration, the window a version spends in
# DESTROY_SCHEDULED before destruction — the time to notice and
# cancel a scheduled destruction (docs/runbooks/dr.md). Cloud KMS
# fixes it at key creation; the declared 30-day default is the value
# the existing keys already have, so this changes nothing live and
# only pins the floor for future keys (see variables.tf).

resource "google_kms_key_ring" "app" {
  project  = var.project_id
  name     = "dekki-${var.env}"
  location = var.region
}

resource "google_kms_crypto_key" "invite_hmac" {
  name                       = "invite-hmac"
  key_ring                   = google_kms_key_ring.app.id
  purpose                    = "MAC"
  destroy_scheduled_duration = var.kms_destroy_scheduled_duration
  # No rotation_period: Cloud KMS rejects rotation schedules on MAC
  # keys (400). Rotate by creating a new key version instead.
  labels = local.common_labels

  version_template {
    algorithm        = "HMAC_SHA256"
    protection_level = "SOFTWARE"
  }
}

resource "google_kms_crypto_key" "invite_code_envelope" {
  name                       = "invite-code-envelope"
  key_ring                   = google_kms_key_ring.app.id
  purpose                    = "ENCRYPT_DECRYPT"
  rotation_period            = local.key_rotation_period
  destroy_scheduled_duration = var.kms_destroy_scheduled_duration
  labels                     = local.common_labels

  version_template {
    algorithm        = "GOOGLE_SYMMETRIC_ENCRYPTION"
    protection_level = "SOFTWARE"
  }
}

resource "google_kms_crypto_key" "audit_envelope" {
  name                       = "audit-envelope"
  key_ring                   = google_kms_key_ring.app.id
  purpose                    = "ENCRYPT_DECRYPT"
  rotation_period            = local.key_rotation_period
  destroy_scheduled_duration = var.kms_destroy_scheduled_duration
  labels                     = local.common_labels

  version_template {
    algorithm        = "GOOGLE_SYMMETRIC_ENCRYPTION"
    protection_level = "SOFTWARE"
  }
}

resource "google_kms_crypto_key_iam_member" "invite_hmac_signer" {
  crypto_key_id = google_kms_crypto_key.invite_hmac.id
  role          = "roles/cloudkms.signerVerifier"
  member        = "serviceAccount:${google_service_account.runtime.email}"
}

resource "google_kms_crypto_key_iam_member" "envelope_decrypter" {
  for_each = {
    invite_code = google_kms_crypto_key.invite_code_envelope.id
    audit       = google_kms_crypto_key.audit_envelope.id
  }

  crypto_key_id = each.value
  role          = "roles/cloudkms.cryptoKeyEncrypterDecrypter"
  member        = "serviceAccount:${google_service_account.runtime.email}"
}

# ------------------------------------------------------------ audit bucket
# Restricted audit storage (deck order and salt, replay pages): the
# runtime identity can only write (objectCreator — it cannot read
# audit records back), and the bucket is not listable publicly. Reads
# are via the project Owner for a controlled audit; a dedicated audit
# reader role is a later issue (#97/#101) if operations need one. No
# retention policy: erasure behavior is set by the data policy (#44)
# before beta, and a retention lock would conflict with it.

resource "google_storage_bucket" "audit" {
  project                     = var.project_id
  name                        = "dekki-audit-${var.env}"
  location                    = var.region
  storage_class               = "STANDARD"
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"
  labels                      = local.common_labels

  versioning {
    enabled = true
  }
}

resource "google_storage_bucket_iam_member" "audit_writer" {
  bucket = google_storage_bucket.audit.name
  role   = "roles/storage.objectCreator"
  member = "serviceAccount:${google_service_account.runtime.email}"
}

# ---------------------------------------------------------- Secret Manager
# Containers only — values are delivered out of band, never in Git,
# plan output or Terraform state. See variables.tf.

resource "google_secret_manager_secret" "secrets" {
  for_each = local.managed_secrets

  project   = var.project_id
  secret_id = each.value
  labels    = local.common_labels

  replication {
    auto {}
  }
}

resource "google_secret_manager_secret_iam_member" "secrets_accessor" {
  for_each = local.managed_secrets

  project   = var.project_id
  secret_id = google_secret_manager_secret.secrets[each.value].secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.runtime.email}"
}

# JWKS secrets (#93): the containers are owned by the deploy workflow
# (see the env vars above), so this module grants access only — the
# secret_id is a name, not a managed resource, and no value ever
# passes through Terraform.
resource "google_secret_manager_secret_iam_member" "jwks_accessor" {
  for_each = toset([var.idp_jwks_secret, var.task_jwks_secret])

  project   = var.project_id
  secret_id = each.value
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.runtime.email}"
}

# ------------------------------------------------------------ Cloud Tasks
# Timer queue for turn deadlines and presence (#94 owns the invoker
# identity dekki-invoker-<env> and the HTTP target wiring; this queue
# is created targetless so #94 has a queue to point at). The runtime
# identity enqueues (and the service's transaction rules make late or
# duplicate deliveries safe, so retries are on).

resource "google_cloud_tasks_queue" "timers" {
  project  = var.project_id
  name     = "dekki-timers-${var.env}"
  location = var.region

  rate_limits {
    # max_burst_size is computed by the provider (it defaults from
    # max_dispatches_per_second) and cannot be set.
    max_dispatches_per_second = 10
    max_concurrent_dispatches = 10
  }

  retry_config {
    max_attempts       = 5
    min_backoff        = "10s"
    max_backoff        = "300s"
    max_doublings      = 3
    max_retry_duration = "3600s"
  }
}

# Queue-level IAM for the timer queue (#194): the runtime identity
# may enqueue on dekki-timers-<env> and nowhere else. This replaces
# the project-level conditional binding, which the #93 WIF apply
# identity cannot create (its conditional projectIamAdmin only
# allows the three telemetry roles) and which widened the open owner
# question beyond datastore.user. #178 held the switch back because
# the provider's queue getIamPolicy (an empty-body POST) returns 411
# through the operator VM's egress path; verified from GitHub Actions
# 2026-12-04–06 (#194): apply run 47384509400 (Dec 4, staging)
# created the queue binding, exercising queue setIamPolicy from
# GitHub Actions with no 411, and every apply since refreshes it
# (queue getIamPolicy) with no error — the apply identity holds
# cloudtasks.admin. Staging run 47634917485 and prod run 47635161673
# (Dec 6) show clean no-drift post-apply plans. The drift runs are
# a different story: the Dec 5 drift run (47532651926) errored at
# plan exit 1 (its error text was discarded before #505 landed), and
# the Dec 6 drift run (47663055968) failed refreshing this binding
# as the plan identity, which lacks cloudtasks.queues.getIamPolicy —
# fixed by the dekki_app_iam_reader custom role in bootstrap (#504).
# (An earlier version of this comment claimed the Dec 5 drift run
# was green; that read the workflow job's success conclusion, but
# the drift workflow always exits 0 at the step level — the plan
# exit code is what matters.)
resource "google_cloud_tasks_queue_iam_member" "timers_enqueuer" {
  project  = var.project_id
  location = var.region
  name     = google_cloud_tasks_queue.timers.name
  role     = "roles/cloudtasks.enqueuer"
  member   = "serviceAccount:${google_service_account.runtime.email}"
}
