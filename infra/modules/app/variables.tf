# Inputs for the Dekki application module. The per-environment root
# supplies these; the defaults here are the staging values so a bare
# instantiation is a staging environment.

variable "project_id" {
  description = "GCP project ID for this environment. The project already exists (bootstrap root)."
  type        = string
}

variable "region" {
  description = "Region for regional resources (Cloud Run, Firestore, KMS, Artifact Registry, queues)."
  type        = string
  default     = "us-central1"
}

variable "env" {
  description = "Environment name (staging, production, sandbox). Used in resource names and labels."
  type        = string

  validation {
    condition     = contains(["staging", "production", "sandbox"], var.env)
    error_message = "env must be one of staging, production, sandbox."
  }
}

variable "service_url" {
  description = "Public HTTPS URL of the Cloud Run table service (its run.app URL), used to build the timer callback URL (DEKKI_TIMER_CALLBACK_URL). It cannot be derived inside the module: the service resource may not reference its own uri (Terraform rejects self-referential blocks at plan time, #289), and the run.app hash is assigned by Google — it is not the project number (verified: staging's is dekki-table-service-zimr2y22fa-uc.a.run.app, not ...-633758633000...). The hash is stable for a given project and service name, so set it once per environment. Empty (the default) omits the callback env var and the service runs with timers disabled (it logs timer_disabled); a new environment applies first with the default, then sets this from the deployed service's URI (module.app.service_uri output) and re-applies."
  type        = string
  default     = ""
}

variable "service_image" {
  description = "Container image for the Cloud Run table service. Defaults to the Cloud Run hello image until the deploy pipeline (#93) supplies the built service image as this variable; never deploy imperatively with gcloud run deploy, or Terraform will report image drift."
  type        = string
  default     = "us-docker.pkg.dev/cloudrun/container/hello:latest"
}

variable "allowed_origin" {
  description = "The one allowed browser origin for CORS (DEKKI_INTEROP_ORIGIN). The web app's origin for this environment: staging https://play.staging.dekki.games, production https://play.dekki.games (see docs/roadmap.md, Domains). The binary refuses to start in identity-platform mode without it, so there is no default."
  type        = string
}

variable "min_instances" {
  description = "Minimum Cloud Run instances. Zero keeps the environment request-billed with no idle cost."
  type        = number
  default     = 0
}

variable "max_instances" {
  description = "Maximum Cloud Run instances (cost cap). Raise per environment only with a cost note."
  type        = number
  default     = 10
}

variable "service_cpu" {
  description = "CPU per Cloud Run instance."
  type        = string
  default     = "1"
}

variable "service_memory" {
  description = "Memory per Cloud Run instance."
  type        = string
  default     = "512Mi"
}

variable "secrets" {
  description = "Secret Manager container names to create, with the runtime identity granted secretAccessor on each. Values are NEVER in Terraform: deliver them out of band (gcloud secrets versions add) after apply. Empty today — no secret values exist yet; the first PR that needs a value adds its name here."
  type        = set(string)
  default     = []
}

variable "idp_jwks_secret" {
  description = "Secret Manager secret holding the Identity Platform JWKS JSON (DEKKI_IDP_JWKS_JSON), fetched from https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com. Owned by the deploy workflow (#93): it creates the container and writes a fresh version on every deploy. This module only wires the Cloud Run secret env var and grants the runtime identity secretAccessor — never the container or the value."
  type        = string
  default     = "dekki-idp-jwks"
}

variable "task_jwks_secret" {
  description = "Secret Manager secret holding Google's OIDC certs for timer deliveries (DEKKI_TASK_JWKS_JSON), fetched from https://www.googleapis.com/oauth2/v3/certs. Owned by the deploy workflow (#93), same shape as idp_jwks_secret."
  type        = string
  default     = "dekki-task-jwks"
}
