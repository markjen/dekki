# Log-based metrics over the service's structured JSON logs (#101).
#
# The service emits one JSON line per RPC (`event="rpc"`, with
# `method`, `code`, `latency_ms` and a hashed `table`), one per filed
# report (`event="report_filed"`), and one per started hand
# (`event="hand_started"`). These metrics turn those lines into
# countable series for the dashboard and alerts. They cost nothing
# extra: they are evaluated over logs already ingested.
#
# `dekki_invite_lockouts` counts the `event="invite_lockout"` lines the
# service emits when code or IP lockouts start.
#
# `dekki_commit_latency_ms` is the distribution of `latency_ms` over the
# `event="store_commit"` lines the shared store wrapper emits per commit
# attempt, kept to `outcome="ok"` so the p95 is committed-write latency,
# not conflict retries that wrote nothing.
#
# `dekki_create_session_errors` counts the `event="rpc"` lines for
# `CreateSession` that did not return `ok`, excluding
# `invalid_argument` — name validation and malformed requests are user
# errors, not service failures (#587).

resource "google_logging_metric" "rpc_total" {
  project     = var.project_id
  name        = "dekki_rpc_total"
  description = "Dekki RPCs served, from the structured rpc log lines (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"rpc\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}

resource "google_logging_metric" "rpc_errors" {
  project     = var.project_id
  name        = "dekki_rpc_errors"
  description = "Dekki RPCs that did not return ok, from the structured rpc log lines (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"rpc\" AND jsonPayload.code!=\"ok\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}

resource "google_logging_metric" "create_session_errors" {
  project     = var.project_id
  name        = "dekki_create_session_errors"
  description = "Dekki CreateSession RPCs that did not return ok, excluding invalid_argument (name validation and malformed requests), from the structured rpc log lines (#587). What remains is a user who could not create a table for a service-side reason: unauthenticated, unavailable, internal, and the rest."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"rpc\" AND jsonPayload.method=\"CreateSession\" AND jsonPayload.code!=\"ok\" AND jsonPayload.code!=\"invalid_argument\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}

resource "google_logging_metric" "rpc_latency" {
  project     = var.project_id
  name        = "dekki_rpc_latency_ms"
  description = "Dekki RPC latency distribution in milliseconds, from the structured rpc log lines (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"rpc\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "DISTRIBUTION"
    unit        = "ms"
  }
  value_extractor = "EXTRACT(jsonPayload.latency_ms)"
  bucket_options {
    explicit_buckets {
      bounds = [1, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000]
    }
  }
}

resource "google_logging_metric" "hands_started" {
  project     = var.project_id
  name        = "dekki_hands_started"
  description = "Dekki hands started (committed hand starts only; replays do not count twice). Denominator for dollars per 1,000 hands (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"hand_started\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}

resource "google_logging_metric" "invite_lockouts" {
  project     = var.project_id
  name        = "dekki_invite_lockouts"
  description = "Dekki code and IP invite lockouts started, from structured invite_lockout log lines (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"invite_lockout\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}

resource "google_logging_metric" "commit_latency" {
  project     = var.project_id
  name        = "dekki_commit_latency_ms"
  description = "Dekki store commit latency distribution in milliseconds, successful commits only, from the structured store_commit log lines (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"store_commit\" AND jsonPayload.outcome=\"ok\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "DISTRIBUTION"
    unit        = "ms"
  }
  value_extractor = "EXTRACT(jsonPayload.latency_ms)"
  bucket_options {
    explicit_buckets {
      bounds = [1, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000]
    }
  }
}
