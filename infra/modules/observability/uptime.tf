# Uptime checks (#101): play., api. and the info site. Gated on
# `enable_uptime_checks` — leave it false until those hosts answer
# (#53 DNS, #61 web hosting): a check on a host that does not exist
# yet fails every run and pages on every run.

resource "google_monitoring_uptime_check_config" "play" {
  count        = var.enable_uptime_checks ? 1 : 0
  project      = var.project_id
  display_name = "Dekki ${var.env} play site"
  timeout      = "10s"
  period       = "300s"

  http_check {
    path         = "/"
    port         = 443
    use_ssl      = true
    validate_ssl = true
  }

  monitored_resource {
    type = "uptime_url"
    labels = {
      host = var.play_host
    }
  }
}

resource "google_monitoring_uptime_check_config" "api" {
  count        = var.enable_uptime_checks ? 1 : 0
  project      = var.project_id
  display_name = "Dekki ${var.env} API"
  timeout      = "10s"
  period       = "300s"

  http_check {
    # /health, not /healthz: Cloud Run's frontend reserves /healthz and
    # answers its own 404 before the request reaches the container
    # (#809; tests/e2e/src/run.ts records the Dec 5 2026 staging check).
    path         = "/health"
    port         = 443
    use_ssl      = true
    validate_ssl = true
  }

  monitored_resource {
    type = "uptime_url"
    labels = {
      host = var.api_host
    }
  }
}

resource "google_monitoring_uptime_check_config" "info" {
  count        = var.enable_uptime_checks ? 1 : 0
  project      = var.project_id
  display_name = "Dekki ${var.env} info site"
  timeout      = "10s"
  period       = "300s"

  http_check {
    path         = "/"
    port         = 443
    use_ssl      = true
    validate_ssl = true
  }

  monitored_resource {
    type = "uptime_url"
    labels = {
      host = var.info_host
    }
  }
}
