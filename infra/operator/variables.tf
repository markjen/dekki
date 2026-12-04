# Inputs for the operator root. Defaults are the staging
# environment; override with -var or a tfvars file when applying
# for another environment. The staging binding follows these
# variables; the production binding (#304) is a second static
# resource in main.tf with production values pinned, because this
# root holds one state file — re-applying it with production
# variables would replace the staging binding instead of adding one.

variable "project_id" {
  description = "GCP project ID for the environment."
  type        = string
  default     = "dekki-staging"
}

variable "env" {
  description = "Environment name."
  type        = string
  default     = "staging"
}

variable "firestore_database" {
  description = "Firestore database ID the runtime binding is conditioned on."
  type        = string
  default     = "(default)"
}

variable "billing_account_id" {
  description = "Billing account ID for the billing budgets. No default on purpose: the operator supplies it, like the bootstrap root does."
  type        = string
}

variable "monthly_budget_usd" {
  description = "Monthly budget in USD, same amount for staging and production. PLACEHOLDER — replace with staging-measured figures before treating the budgets as real guardrails (see docs/architecture.md cost metrics)."
  type        = number
  default     = 100
}
