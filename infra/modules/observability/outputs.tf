output "dashboard_id" {
  description = "Operations dashboard ID."
  value       = google_monitoring_dashboard.dekki.id
}

output "alert_policies" {
  description = "Alert policy IDs by purpose."
  value = {
    rpc_errors     = google_monitoring_alert_policy.rpc_errors.id
    rpc_latency    = google_monitoring_alert_policy.rpc_latency.id
    invite_lockout = google_monitoring_alert_policy.invite_lockouts.id
    uptime         = var.enable_uptime_checks ? google_monitoring_alert_policy.uptime[0].id : null
  }
}

output "log_based_metrics" {
  description = "Log-based metric names."
  value = {
    rpc_total              = google_logging_metric.rpc_total.name
    rpc_errors             = google_logging_metric.rpc_errors.name
    rpc_latency_ms         = google_logging_metric.rpc_latency.name
    poll_latency_ms        = google_logging_metric.poll_latency.name
    create_session_errors  = google_logging_metric.create_session_errors.name
    hands_started          = google_logging_metric.hands_started.name
    invite_lockouts        = google_logging_metric.invite_lockouts.name
    commit_latency_ms      = google_logging_metric.commit_latency.name
    table_liveness_idle    = google_logging_metric.table_liveness_idle.name
    table_liveness_playing = google_logging_metric.table_liveness_playing.name
  }
}

output "uptime_checks" {
  description = "Uptime check IDs by host (empty when disabled)."
  value = {
    play = var.enable_uptime_checks ? google_monitoring_uptime_check_config.play[0].uptime_check_id : null
    api  = var.enable_uptime_checks ? google_monitoring_uptime_check_config.api[0].uptime_check_id : null
    info = var.enable_uptime_checks ? google_monitoring_uptime_check_config.info[0].uptime_check_id : null
  }
}
