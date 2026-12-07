# Alerts (#101): error rate, RPC latency, invite-lockout spikes, and
# uptime-check failures, plus CreateSession errors (#587). Thresholds
# are placeholders tuned from staging traffic (see the variables).
# Alerts have no recipient until `alert_email` is set; the policies
# exist either way so the wiring is reviewed once.
#
# Ordering (#310): each policy references its log-based metric only as
# a filter string, so Terraform sees no dependency on the metric
# resource. Without an explicit edge the policy create can race ahead
# of the metric create and fail with NOT_FOUND — the #53 apply hit
# exactly that for rpc_latency and invite_lockouts (both succeeded on
# the immediate retry). Each policy below therefore depends on its own
# metric. Note the metric still needs a few minutes to become visible
# to Monitoring after creation, so a fresh-environment apply may still
# need one retry of the policy creates; that is a GCP propagation lag,
# not a config error.
#
# Checking live state: list policies with
# `gcloud monitoring policies list --project=<project>` — NOT
# `gcloud monitoring alerts list`, which lists fired alert incidents
# (empty until a threshold ever fires) and will look like the policies
# are missing (#310).

locals {
  notification_channels = var.alert_email == "" ? [] : [
    google_monitoring_notification_channel.email[0].id,
  ]
}

resource "google_monitoring_notification_channel" "email" {
  count        = var.alert_email == "" ? 0 : 1
  project      = var.project_id
  display_name = "Dekki ${var.env} alerts"
  type         = "email"
  labels = {
    email_address = var.alert_email
  }
}

resource "google_monitoring_alert_policy" "rpc_errors" {
  project      = var.project_id
  display_name = "Dekki ${var.env}: RPC errors above ${var.rpc_error_threshold} in 5m"
  combiner     = "OR"

  depends_on = [google_logging_metric.rpc_errors]

  documentation {
    content   = "RPC error count from the structured rpc log lines. Check Cloud Run logs for jsonPayload.event=\"rpc\" with code != ok, then the service error breakdown in docs/architecture.md."
    mime_type = "text/markdown"
  }

  conditions {
    display_name = "RPC errors in 5m"
    condition_threshold {
      filter          = "metric.type=\"logging.googleapis.com/user/dekki_rpc_errors\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
      duration        = "300s"
      comparison      = "COMPARISON_GT"
      threshold_value = var.rpc_error_threshold
      aggregations {
        alignment_period     = "300s"
        per_series_aligner   = "ALIGN_SUM"
        cross_series_reducer = "REDUCE_SUM"
      }
    }
  }

  notification_channels = local.notification_channels
}

resource "google_monitoring_alert_policy" "create_session_errors" {
  project      = var.project_id
  display_name = "Dekki ${var.env}: CreateSession errors above ${var.create_session_error_threshold} in 5m"
  combiner     = "OR"

  depends_on = [google_logging_metric.create_session_errors]

  documentation {
    content   = "CreateSession errors from the structured rpc log lines, excluding invalid_argument (name validation and malformed requests). A firing policy means a user could not create a table for a service-side reason: check Cloud Run logs for jsonPayload.event=\"rpc\" with method=\"CreateSession\" and code != ok, then the service error breakdown in docs/architecture.md. Failures that never reach the service (token fetch, network) leave no server log — those surface only through the client's crash report (#587). No notification channel exists until alert_email is set (#537)."
    mime_type = "text/markdown"
  }

  conditions {
    display_name = "CreateSession errors in 5m"
    condition_threshold {
      filter          = "metric.type=\"logging.googleapis.com/user/dekki_create_session_errors\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
      duration        = "300s"
      comparison      = "COMPARISON_GT"
      threshold_value = var.create_session_error_threshold
      aggregations {
        alignment_period     = "300s"
        per_series_aligner   = "ALIGN_SUM"
        cross_series_reducer = "REDUCE_SUM"
      }
    }
  }

  notification_channels = local.notification_channels
}

resource "google_monitoring_alert_policy" "rpc_latency" {
  project      = var.project_id
  display_name = "Dekki ${var.env}: RPC p95 latency above ${var.rpc_latency_p95_ms}ms"
  combiner     = "OR"

  depends_on = [google_logging_metric.rpc_latency]

  documentation {
    content   = "RPC p95 latency from the structured rpc log lines. Compare with the Cloud Run request-latency panel on the operations dashboard; a service-side p95 far above the Cloud Run p95 points at Firestore commit latency (see docs/architecture.md cost metrics)."
    mime_type = "text/markdown"
  }

  conditions {
    display_name = "RPC p95 latency"
    condition_threshold {
      filter          = "metric.type=\"logging.googleapis.com/user/dekki_rpc_latency_ms\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
      duration        = "600s"
      comparison      = "COMPARISON_GT"
      threshold_value = var.rpc_latency_p95_ms
      aggregations {
        alignment_period     = "600s"
        per_series_aligner   = "ALIGN_PERCENTILE_95"
        cross_series_reducer = "REDUCE_SUM"
      }
    }
  }

  notification_channels = local.notification_channels
}

resource "google_monitoring_alert_policy" "invite_lockouts" {
  project      = var.project_id
  display_name = "Dekki ${var.env}: invite lockouts above ${var.invite_lockout_threshold} in 10m"
  combiner     = "OR"

  depends_on = [google_logging_metric.invite_lockouts]

  documentation {
    content   = "An invite-lockout spike can indicate repeated attempts against join codes. In the affected environment, filter Cloud Logging for `jsonPayload.event=\"invite_lockout\"` and compare the code and IP scopes and hashed buckets."
    mime_type = "text/markdown"
  }

  conditions {
    display_name = "Invite lockouts in 10m"
    condition_threshold {
      filter          = "metric.type=\"logging.googleapis.com/user/dekki_invite_lockouts\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
      duration        = "600s"
      comparison      = "COMPARISON_GT"
      threshold_value = var.invite_lockout_threshold
      aggregations {
        alignment_period     = "600s"
        per_series_aligner   = "ALIGN_SUM"
        cross_series_reducer = "REDUCE_SUM"
      }
    }
  }

  notification_channels = local.notification_channels
}

resource "google_monitoring_alert_policy" "uptime" {
  count        = var.enable_uptime_checks ? 1 : 0
  project      = var.project_id
  display_name = "Dekki ${var.env}: a public host is down"
  combiner     = "OR"

  documentation {
    content   = "An uptime check failed for play., api. or the info site. Check the uptime-check panel and the Cloud Run service before touching DNS (#53)."
    mime_type = "text/markdown"
  }

  conditions {
    display_name = "Uptime check failed"
    condition_threshold {
      filter          = "metric.type=\"monitoring.googleapis.com/uptime_check/check_passed\" resource.type=\"uptime_url\""
      duration        = "300s"
      comparison      = "COMPARISON_LT"
      threshold_value = 1
      aggregations {
        alignment_period   = "300s"
        per_series_aligner = "ALIGN_MEAN"
      }
    }
  }

  notification_channels = local.notification_channels
}
