# Inputs for the sandbox environment root (#106). The project,
# environment and domain are pinned by validation, not just
# defaulted: this root is publicly reachable and holds no
# production data by construction, and a stray -var must not be
# able to point it at dekki-prod or dekki-staging, or at a domain
# whose delegation and CORS origin this root does not describe.
# Recreating the sandbox under a new project or domain means
# editing these validations in a reviewed PR.

variable "project_id" {
  description = "GCP project ID for the sandbox. Pinned to dekki-sandbox (bootstrap, #39) so this root can never apply into staging or production."
  type        = string
  default     = "dekki-sandbox"

  validation {
    condition     = var.project_id == "dekki-sandbox"
    error_message = "project_id is pinned to dekki-sandbox: the sandbox root must never apply into another environment's project."
  }
}

variable "region" {
  description = "Region for regional resources."
  type        = string
  default     = "us-central1"
}

variable "env" {
  description = "Environment name. Pinned to sandbox: resource names and labels derive from it."
  type        = string
  default     = "sandbox"

  validation {
    condition     = var.env == "sandbox"
    error_message = "env is pinned to sandbox in this root."
  }
}

variable "domain" {
  description = "Apex domain this environment's DNS zone belongs to (no trailing dot). Pinned to dekki.games: the planned sandbox. delegation from the apex zone (a pending operator step, not yet in the production root), the api.sandbox host and the hardcoded CORS origin in main.tf all name this domain, so a stray -var must not silently diverge from them."
  type        = string
  default     = "dekki.games"

  validation {
    condition     = var.domain == "dekki.games"
    error_message = "domain is pinned to dekki.games in the sandbox root: the planned apex delegation, api.sandbox host and CORS origin are defined for that domain."
  }
}

variable "service_image" {
  description = "Container image for the Cloud Run table service. The apply workflow requires the exact digest to deploy; the hello placeholder is only the pre-first-deploy default."
  type        = string
  default     = "us-docker.pkg.dev/cloudrun/container/hello:latest"
}

variable "max_instances" {
  description = "Maximum Cloud Run instances (cost cap). Deliberately tight for a public sandbox: the validation ceiling keeps a stray -var from turning the sandbox into an uncapped public endpoint. Raise the ceiling only in a reviewed PR with a cost note."
  type        = number
  default     = 2

  validation {
    condition     = var.max_instances >= 1 && var.max_instances <= 3 && var.max_instances == floor(var.max_instances)
    error_message = "max_instances must be a whole number between 1 and 3 in the sandbox root (tight public cost cap, #106)."
  }
}
