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

variable "google_sign_in" {
  description = "Google sign-in OAuth client for Identity Platform (#69), passed through to the app module. Null (the default) leaves the provider unconfigured. The apply workflow supplies it from the environment secret GOOGLE_SIGN_IN_TFVAR (JSON object), which is what keeps routine deploys from planning the provider for destruction; plan/drift workflows read the same JSON from the repo secret PRODUCTION_GOOGLE_SIGN_IN_TFVAR — set both and keep them in sync on rotation. The secret lands in Terraform state — state access is secret access."
  type = object({
    client_id     = string
    client_secret = string
  })
  default   = null
  sensitive = true
}

variable "apple_sign_in" {
  description = "Sign in with Apple client for Identity Platform (#69), passed through to the app module. Null (the default) leaves the provider unconfigured. Supplied like google_sign_in via environment secret APPLE_SIGN_IN_TFVAR plus repo secret PRODUCTION_APPLE_SIGN_IN_TFVAR (same JSON, kept in sync); client_secret is the ES256 JWT (re-mint within six months). Present in Terraform state once supplied."
  type = object({
    client_id     = string
    client_secret = string
  })
  default   = null
  sensitive = true
}

variable "enable_firebase_apps" {
  description = "Register the Firebase Android/Apple/web apps for sign-in (#69, infra/modules/firebase_apps). Default false: the apply identity needs the dekki_firebase_app_registrar custom role from the bootstrap root first, or the apply 403s. The operator sets the GitHub environment variable ENABLE_FIREBASE_APPS=true (apply workflow) and repo variable PRODUCTION_ENABLE_FIREBASE_APPS=true (plan/drift) only after the operator bootstrap apply lands the grant. Once true it must stay true, or the next apply plans the registrations for destruction (ABANDON policy keeps the apps, but state would drop them)."
  type        = bool
  default     = false
}
