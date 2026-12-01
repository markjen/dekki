# Log-based metrics over the service's structured JSON logs (#101).
#
# The service emits one JSON line per RPC (`event="rpc"`, with
# `method`, `code`, `latency_ms` and a hashed `table`), one per filed
# report (`event="report_filed"`), and one per started hand
# (`event="hand_started"`). These metrics turn those lines into
# countable series for the dashboard and alerts. They cost nothing
# extra: they are evaluated over logs already ingested.
#
# `dekki_invite_lockouts` has no events yet: the filter matches the
# `event="invite_lockout"` line the invite admission slice (#60) will
# emit when a code or IP lockout starts. The metric and its alert are
# declared now so the wiring is reviewed once, not re-invented later.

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
  description = "Dekki invite lockouts started. No events yet: the invite admission slice (#60) emits event=\"invite_lockout\" when a code or IP lockout starts (#101)."
  filter      = "resource.type=\"cloud_run_revision\" AND resource.labels.service_name=\"${var.service_name}\" AND jsonPayload.event=\"invite_lockout\""
  metric_descriptor {
    metric_kind = "DELTA"
    value_type  = "INT64"
    unit        = "1"
  }
}
