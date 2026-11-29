# Inputs for the staging application root. Defaults are the staging
# environment (project created by hand, 2026-11-28); override with
# -var or a tfvars file only if the environment is ever recreated.

variable "project_id" {
  description = "GCP project ID for staging."
  type        = string
  default     = "dekki-staging"
}

variable "region" {
  description = "Region for regional resources."
  type        = string
  default     = "us-central1"
}

variable "env" {
  description = "Environment name."
  type        = string
  default     = "staging"
}

variable "domain" {
  description = "Apex domain this environment's DNS zone belongs to (no trailing dot)."
  type        = string
  default     = "dekki.games"
}

variable "service_image" {
  description = "Container image for the Cloud Run table service."
  type        = string
  default     = "us-docker.pkg.dev/cloudrun/container/hello:latest"
}

variable "max_instances" {
  description = "Maximum Cloud Run instances (cost cap)."
  type        = number
  default     = 10
}
