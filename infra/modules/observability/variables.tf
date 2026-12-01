variable "project_id" {
  description = "GCP project ID for this environment."
  type        = string
}

variable "region" {
  description = "Region for regional resources."
  type        = string
}

variable "env" {
  description = "Environment name (staging, production)."
  type        = string
}

variable "service_name" {
  description = "Cloud Run table service name (module.app output; the name the app module will create in production)."
  type        = string
}

variable "firestore_database" {
  description = "Firestore database ID."
  type        = string
  default     = "(default)"
}

variable "billing_account_id" {
  description = "Billing account ID for the billing budget. No default on purpose: the operator supplies it, like the bootstrap root does."
  type        = string
}

variable "alert_email" {
  description = "Email for alert notifications. Empty means no notification channel is created and alerts have no recipient: set it before relying on paging."
  type        = string
  default     = ""
}

variable "monthly_budget_usd" {
  description = "Monthly budget in USD. PLACEHOLDER — replace with a staging-measured figure before treating the budget as a real guardrail (see docs/architecture.md cost metrics)."
  type        = number
  default     = 100
}

variable "enable_uptime_checks" {
  description = "Create uptime checks for play., api. and the info site. Leave false until those hosts answer (#53/#61): a check on a host that does not exist yet pages on every run."
  type        = bool
  default     = false
}

variable "play_host" {
  description = "Host for the play uptime check."
  type        = string
  default     = "play.dekki.games"
}

variable "api_host" {
  description = "Host for the API uptime check."
  type        = string
  default     = "api.dekki.games"
}

variable "info_host" {
  description = "Host for the info-site uptime check."
  type        = string
  default     = "dekki.games"
}

variable "rpc_error_threshold" {
  description = "RPC errors in 5 minutes that fire the error-rate alert. Placeholder: tune from staging traffic."
  type        = number
  default     = 10
}

variable "rpc_latency_p95_ms" {
  description = "RPC p95 latency in milliseconds that fires the latency alert. Placeholder: tune from staging traffic."
  type        = number
  default     = 2000
}

variable "invite_lockout_threshold" {
  description = "Invite lockouts in 10 minutes that fire the lockout-spike alert. Placeholder: tune from staging traffic."
  type        = number
  default     = 5
}
