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

variable "service_image" {
  description = "Container image for the Cloud Run table service. Defaults to the Cloud Run hello image until the deploy pipeline (#93) supplies the built service image as this variable; never deploy imperatively with gcloud run deploy, or Terraform will report image drift."
  type        = string
  default     = "us-docker.pkg.dev/cloudrun/container/hello:latest"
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
