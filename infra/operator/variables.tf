# Inputs for the operator root. Defaults are the staging
# environment; override with -var or a tfvars file when applying
# for another environment. The staging binding follows these
# variables; the production binding (#304) is a second static
# resource in main.tf with production values pinned, because this
# root holds one state file — re-applying it with production
# variables would replace the staging binding instead of adding one.
# The sandbox binding (#106) is pinned the same way and gated by
# enable_sandbox_firestore_binding until the sandbox runtime
# service account exists.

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

variable "sandbox_monthly_budget_usd" {
  description = "Monthly budget in USD for the sandbox project (#106), deliberately tighter than staging/production: the sandbox is a public endpoint that scales to zero under a 2-instance cap. PLACEHOLDER like monthly_budget_usd — replace with measured figures once the sandbox is live. The validation ceiling keeps a stray -var from making the public sandbox's alert threshold looser than the other environments'; raise it only in a reviewed PR with a cost note."
  type        = number
  default     = 25

  validation {
    condition     = var.sandbox_monthly_budget_usd >= 1 && var.sandbox_monthly_budget_usd <= 100 && var.sandbox_monthly_budget_usd == floor(var.sandbox_monthly_budget_usd)
    error_message = "sandbox_monthly_budget_usd must be a whole number between 1 and 100 (tight public-sandbox alert threshold, #106)."
  }
}

variable "enable_sandbox_firestore_binding" {
  description = "Create the dekki-runtime-sandbox Firestore binding (#106). Keep false until the first sandbox apply creates the dekki-runtime-sandbox service account: GCP rejects an IAM binding for a service account that does not exist yet (400), so enabling it earlier fails the operator apply. Flip it in the operator tfvars and re-apply this root after that first sandbox apply."
  type        = bool
  default     = false
}
