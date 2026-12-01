# Production observability (#101): dashboards, log-based metrics,
# alerts, billing budget and uptime checks for dekki-prod, from
# infra/modules/observability. The dashboard and alerts land with this
# root; the budget needs `billing_account_id`, alerts need
# `alert_email`, and uptime checks stay off until the public hosts
# answer (#53/#61) — all three are variables below, set with -var or a
# tfvars file (never committed with a real value; see infra/README.md).
#
# The production app root does not exist yet, so `service_name` is the
# name the app module will create (`infra/modules/app/main.tf`). Once
# the production app root lands, wire it to `module.app.service_name`
# like the staging root does.

variable "observability_billing_account_id" {
  description = "Billing account ID for the production billing budget. Required: no default, like the bootstrap root."
  type        = string
}

variable "observability_alert_email" {
  description = "Email for production alert notifications. Empty means alerts have no recipient."
  type        = string
  default     = ""
}

variable "observability_monthly_budget_usd" {
  description = "Monthly production budget in USD. PLACEHOLDER — replace with a staging-measured figure (see docs/architecture.md cost metrics)."
  type        = number
  default     = 100
}

variable "observability_enable_uptime_checks" {
  description = "Create uptime checks for play., api. and the info site. Leave false until those hosts answer (#53/#61)."
  type        = bool
  default     = false
}

module "observability" {
  source = "../../modules/observability"

  project_id   = var.project_id
  region       = var.region
  env          = var.env
  service_name = "dekki-table-service"

  billing_account_id   = var.observability_billing_account_id
  alert_email          = var.observability_alert_email
  monthly_budget_usd   = var.observability_monthly_budget_usd
  enable_uptime_checks = var.observability_enable_uptime_checks
}
