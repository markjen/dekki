# Inputs for the production environment root. Defaults are the
# production environment (project created by hand, 2026-11-28);
# override with -var or a tfvars file only if the environment is
# ever recreated.

variable "project_id" {
  description = "GCP project ID for production."
  type        = string
  default     = "dekki-prod"
}

variable "region" {
  description = "Region for regional resources."
  type        = string
  default     = "us-central1"
}

variable "env" {
  description = "Environment name."
  type        = string
  default     = "production"
}

variable "domain" {
  description = "Apex domain this environment's DNS zone belongs to (no trailing dot)."
  type        = string
  default     = "dekki.games"
}
