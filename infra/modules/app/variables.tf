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
  description = "Additional Secret Manager container names to create, with the runtime identity granted secretAccessor on each. Operators deliver values outside Terraform after apply."
  type        = set(string)
  default     = []
}

variable "invite_keys" {
  description = "Invite Secret Manager configuration. Null omits invite secrets. An empty object provisions the containers and grants runtime access. Set both version numbers after the operator has supplied the values."
  type = object({
    index_version = optional(number)
    wrap_version  = optional(number)
  })
  default = null

  validation {
    condition = var.invite_keys == null ? true : (
      (var.invite_keys.index_version == null && var.invite_keys.wrap_version == null) ||
      alltrue([
        for version in [var.invite_keys.index_version, var.invite_keys.wrap_version] :
        version == null ? false : version > 0 && version == floor(version)
      ])
    )
    error_message = "Set both invite key versions to positive integers, or leave both unset while provisioning containers."
  }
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

variable "firestore_backup_retention" {
  description = "How long each daily Firestore backup is kept before deletion (#102), as a duration in seconds. The default keeps 7 days of staging backups — enough for the restore drill in docs/runbooks/dr.md; production passes a longer retention from its root. Firestore caps retention at 14 weeks (8467200s)."
  type        = string
  default     = "604800s"

  validation {
    # try() keeps a malformed value (e.g. "7d") on the friendly
    # error_message path: && does not short-circuit past the erroring
    # tonumber() call.
    condition = (
      can(regex("^[0-9]+s$", var.firestore_backup_retention)) &&
      try(
        tonumber(trimsuffix(var.firestore_backup_retention, "s")) >= 86400 &&
        tonumber(trimsuffix(var.firestore_backup_retention, "s")) <= 8467200 &&
        tonumber(trimsuffix(var.firestore_backup_retention, "s")) % 86400 == 0,
        false
      )
    )
    error_message = "firestore_backup_retention must be a whole number of days in seconds (e.g. \"604800s\" for 7 days), between 1 day and 14 weeks."
  }
}

variable "kms_destroy_scheduled_duration" {
  description = "How long a KMS key version spends in DESTROY_SCHEDULED before it is destroyed (#102), as a duration in seconds. This is the window to notice and cancel a scheduled destruction (docs/runbooks/dr.md). Cloud KMS only accepts it at key creation and it can never be changed afterwards, so the default is the 30-day value the existing staging/production keys were created with — declaring it is a no-op for them and pins the floor for future keys. A longer window for an existing environment means new keys plus a re-encryption migration, not a variable change. Cloud KMS caps the duration at 120 days (10368000s)."
  type        = string
  default     = "2592000s"

  validation {
    # Same try() shape as firestore_backup_retention above. The
    # 30-day floor is deliberate: a shorter window than the keys
    # already have would weaken destruction protection (#102).
    condition = (
      can(regex("^[0-9]+s$", var.kms_destroy_scheduled_duration)) &&
      try(
        tonumber(trimsuffix(var.kms_destroy_scheduled_duration, "s")) >= 2592000 &&
        tonumber(trimsuffix(var.kms_destroy_scheduled_duration, "s")) <= 10368000 &&
        tonumber(trimsuffix(var.kms_destroy_scheduled_duration, "s")) % 86400 == 0,
        false
      )
    )
    error_message = "kms_destroy_scheduled_duration must be a whole number of days in seconds (e.g. \"2592000s\" for 30 days), between 30 and 120 days."
  }
}

variable "identity_authorized_domains" {
  description = "Extra Identity Platform authorized domains for web sign-in (#69), beyond the Firebase defaults (<project>.firebaseapp.com and <project>.web.app, always included). Each environment passes its play host: staging play.staging.dekki.games, production play.dekki.games. Hostnames only, no scheme or path."
  type        = list(string)
  default     = []

  validation {
    condition = alltrue([
      for domain in var.identity_authorized_domains :
      can(regex("^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$", domain))
    ])
    error_message = "identity_authorized_domains entries must be bare hostnames (no scheme, port, or path)."
  }
}

variable "google_sign_in" {
  description = "Google sign-in OAuth client for Identity Platform (#69). Null (the default) leaves the google.com provider unconfigured and guest play unaffected. The operator supplies both values at apply time (GitHub environment secret in the apply workflow); the secret never enters Git, but it does land in Terraform state via the IdP config resource — state access is secret access. client_id is the project's Web OAuth client ID."
  type = object({
    client_id     = string
    client_secret = string
  })
  default   = null
  sensitive = true

  validation {
    condition = var.google_sign_in == null ? true : (
      length(trimspace(var.google_sign_in.client_id)) > 0 &&
      length(trimspace(var.google_sign_in.client_secret)) > 0
    )
    error_message = "google_sign_in client_id and client_secret must both be non-empty when supplied; leave the variable null to keep the provider unconfigured."
  }
}

variable "apple_sign_in" {
  description = "Sign in with Apple client for Identity Platform (#69). Null (the default) leaves the apple.com provider unconfigured. client_id is the Apple Services ID; client_secret is the ES256 JWT minted from the Sign in with Apple key (expires within six months; re-mint and re-apply before expiry). Supplied by the operator at apply time (GitHub environment secret in the apply workflow); never in Git, but present in Terraform state via the IdP config resource — state access is secret access."
  type = object({
    client_id     = string
    client_secret = string
  })
  default   = null
  sensitive = true

  validation {
    condition = var.apple_sign_in == null ? true : (
      length(trimspace(var.apple_sign_in.client_id)) > 0 &&
      length(trimspace(var.apple_sign_in.client_secret)) > 0
    )
    error_message = "apple_sign_in client_id and client_secret must both be non-empty when supplied; leave the variable null to keep the provider unconfigured."
  }
}
