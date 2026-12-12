# -------------------------------------------------------- Identity Platform
# Sign-in (#69): anonymous guests always; Google and Apple providers
# are created only when their OAuth client credentials are supplied
# (var.google_sign_in / var.apple_sign_in). Until then the resources
# are absent, guest play is unaffected, and provider buttons stay
# hidden until the app build enables them. Client secrets arrive
# through the operator apply path (sensitive variables fed from
# GitHub environment secrets), never Git; once supplied they also
# live in Terraform state — state access is secret access.
#
# Authorized domains gate web sign-in redirects: the Firebase
# defaults stay (the auth handler lives on firebaseapp.com) and each
# environment adds its play host. Declaring the list explicitly also
# stops the API defaults from drifting unnoticed.

locals {
  identity_authorized_domains = distinct(concat(
    [
      "${var.project_id}.firebaseapp.com",
      "${var.project_id}.web.app",
    ],
    var.identity_authorized_domains,
  ))
}

resource "google_identity_platform_config" "default" {
  project = var.project_id

  authorized_domains = local.identity_authorized_domains

  sign_in {
    allow_duplicate_emails = false

    anonymous {
      enabled = true
    }

    # Declared explicitly (all disabled) because the API returns these
    # blocks with enabled = false on every read; omitting them leaves
    # a perpetual diff. Email/phone sign-in are not offered (#69 is
    # Google + Apple only).
    email {
      enabled = false
    }

    phone_number {
      enabled = false
    }
  }
}

# Google sign-in. The client is the project's Web OAuth client (the
# one Firebase creates when Google sign-in is enabled, or an operator
# -created client from the consent-screen setup in #69).
resource "google_identity_platform_default_supported_idp_config" "google" {
  count = var.google_sign_in == null ? 0 : 1

  project       = var.project_id
  idp_id        = "google.com"
  enabled       = true
  client_id     = var.google_sign_in.client_id
  client_secret = var.google_sign_in.client_secret

  depends_on = [google_identity_platform_config.default]
}

# Sign in with Apple. client_id is the Services ID; client_secret is
# the ES256 JWT minted from the Sign in with Apple key (team ID, key
# ID, .p8) — it expires after at most six months, so the operator
# re-mints and re-applies before expiry (see #69 checklist).
resource "google_identity_platform_default_supported_idp_config" "apple" {
  count = var.apple_sign_in == null ? 0 : 1

  project       = var.project_id
  idp_id        = "apple.com"
  enabled       = true
  client_id     = var.apple_sign_in.client_id
  client_secret = var.apple_sign_in.client_secret

  depends_on = [google_identity_platform_config.default]
}
