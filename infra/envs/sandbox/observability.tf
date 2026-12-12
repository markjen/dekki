# Sandbox observability (#106, #101): dashboards, log-based metrics,
# alerts and uptime checks for dekki-sandbox, from
# infra/modules/observability. Alerts need `alert_email`, and uptime
# checks stay off until the sandbox hosts answer — both are
# variables below, set with -var or a tfvars file (never committed
# with a real value; see infra/README.md). The billing budget is NOT
# here: it lives in the operator-only root (infra/operator/),
# because the CI apply identity holds no billing roles by design —
# a sandbox budget still has to be added there by the operator.

variable "observability_alert_email" {
  description = "Email for sandbox alert notifications. Empty means alerts have no recipient."
  type        = string
  default     = ""
}

variable "observability_enable_uptime_checks" {
  description = "Create uptime checks for the sandbox hosts. Leave false until api.sandbox.dekki.games answers (#106): a check on a host that does not exist yet pages on every run."
  type        = bool
  default     = false
}

module "observability" {
  source = "../../modules/observability"

  project_id         = var.project_id
  region             = var.region
  env                = var.env
  service_name       = module.app.service_name
  firestore_database = module.app.firestore_database

  alert_email          = var.observability_alert_email
  enable_uptime_checks = var.observability_enable_uptime_checks

  # Sandbox hosts, not the module's production defaults: enabling
  # uptime checks here must never probe production.
  play_host = "sandbox.${var.domain}"
  api_host  = "api.sandbox.${var.domain}"
  info_host = "sandbox.${var.domain}"
}
