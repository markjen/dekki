# Inputs for the Firebase app registrations (#69). The
# per-environment root supplies the flavor's package/bundle IDs,
# matching app/lib/app_config.dart (app.dekki prod,
# app.dekki.staging staging).

variable "project_id" {
  description = "Firebase/GCP project ID for this environment (dekki-staging or dekki-prod). The project already exists (bootstrap root) and is already a Firebase project (Hosting, #61)."
  type        = string
}

variable "display_name" {
  description = "Player-facing app name shown in the Firebase console and OAuth consent surfaces: Dekki (production) or Dekki Staging."
  type        = string

  validation {
    condition     = length(trimspace(var.display_name)) > 0
    error_message = "display_name must be non-empty."
  }
}

variable "android_package_name" {
  description = "Android application ID for this flavor (app.dekki prod, app.dekki.staging staging). Immutable once registered; changing it registers a different app."
  type        = string

  validation {
    condition     = can(regex("^[a-z][a-z0-9_]*(\\.[a-z][a-z0-9_]*)+$", var.android_package_name))
    error_message = "android_package_name must be a dotted lowercase package name."
  }
}

variable "apple_bundle_id" {
  description = "iOS bundle ID for this flavor (app.dekki prod, app.dekki.staging staging). Immutable once registered."
  type        = string

  validation {
    condition     = can(regex("^[A-Za-z][A-Za-z0-9-]*(\\.[A-Za-z][A-Za-z0-9-]*)+$", var.apple_bundle_id))
    error_message = "apple_bundle_id must be a dotted bundle identifier."
  }
}

variable "android_sha1_hashes" {
  description = "SHA-1 signing-certificate fingerprints for the Android app. Google mints the Android OAuth client (required for native Google sign-in) only for registered package + SHA-1 pairs. Empty until the operator supplies the upload/debug fingerprints; adding them later is an in-place update. Fingerprints are public identifiers, not secrets."
  type        = list(string)
  default     = []

  validation {
    condition = alltrue([
      for hash in var.android_sha1_hashes :
      can(regex("^([0-9A-Fa-f]{2}:){19}[0-9A-Fa-f]{2}$", hash))
    ])
    error_message = "android_sha1_hashes entries must be colon-separated SHA-1 fingerprints (20 hex bytes)."
  }
}

variable "apple_team_id" {
  description = "Apple Developer Team ID for the Apple app registration. Null until the operator supplies it (gated on the Apple Account unlock, #69 checklist); the registration works without it, Sign in with Apple capability setup does not."
  type        = string
  default     = null

  validation {
    condition     = var.apple_team_id == null ? true : can(regex("^[A-Z0-9]{10}$", var.apple_team_id))
    error_message = "apple_team_id must be the 10-character Apple Developer Team ID, or null."
  }
}
