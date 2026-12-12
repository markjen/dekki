# Staging application root. DNS attaches in a separate dns.tf file
# in this directory (#53); do not add DNS resources here.

provider "google" {
  project = var.project_id
  region  = var.region

  # Operator applies use user credentials, which have no quota project
  # of their own: without this, identitytoolkit calls fail with 403
  # SERVICE_DISABLED ("requires a quota project"). Attributing quota to
  # the managed project fixes it; the apply service account (#93) is
  # unaffected in behavior (its requests are already project-scoped).
  billing_project       = var.project_id
  user_project_override = true
}

# Firebase Hosting and Firebase app registrations (#69) live
# in the google-beta provider only
# (see infra/modules/web/versions.tf); same project/quota settings
# as the google block above, so user-credential applies work there too.
provider "google-beta" {
  project = var.project_id
  region  = var.region

  billing_project       = var.project_id
  user_project_override = true
}

module "app" {
  source = "../../modules/app"

  project_id     = var.project_id
  region         = var.region
  env            = var.env
  service_image  = var.service_image
  max_instances  = var.max_instances
  allowed_origin = "https://play.staging.dekki.games"

  # Web sign-in (#69): the play host must be an Identity Platform
  # authorized domain or Google/Apple redirects are refused. The
  # Firebase default domains are added by the module.
  identity_authorized_domains = ["play.staging.dekki.games"]

  # Provider credentials (#69): null until the operator supplies them
  # through the apply workflow's environment secrets; see
  # variables.tf. Wired through so apply-time supply actually works
  # and routine deploys keep the providers instead of destroying
  # them.
  google_sign_in = var.google_sign_in
  apple_sign_in  = var.apple_sign_in

  # JWKS secrets (#93): the deploy workflow owns the containers and
  # writes a fresh key version on every deploy; the module wires them
  # as secret env vars and grants the runtime identity access. Names
  # are the module defaults, passed explicitly so the contract is
  # visible at the root. The first deploy after this lands creates
  # them — a standalone plan/apply before that first deploy fails on
  # the missing secrets (see docs/runbooks/deploy.md).
  idp_jwks_secret  = "dekki-idp-jwks"
  task_jwks_secret = "dekki-task-jwks"

  # Provision first, then attach both versions per docs/runbooks/deploy.md.
  # Seeded Dec 4 2026 (operator): version 1 of both invite secrets.
  invite_keys = {
    index_version = 1
    wrap_version  = 1
  }

  # The table service's public URL (#289): the module cannot derive
  # it from the service resource itself (self-referential), and the
  # run.app hash is assigned by Google, not the project number.
  # Verified live (gcloud run services describe, 2026-12-01); stable
  # for this project and service name. If the service is ever
  # recreated under a different project, update this from the new
  # module.app.service_uri output and re-apply.
  service_url = "https://dekki-table-service-zimr2y22fa-uc.a.run.app"
}

# Firebase app registrations for sign-in (#69): Android/Apple/web
# apps for the staging flavor, gated by
# var.enable_firebase_apps until the bootstrap registrar grant
# lands. Registering enables no provider;
# see infra/modules/firebase_apps/README.md. SHA-1 fingerprints and
# the Apple Team ID are operator-supplied later (module variables).
module "firebase_apps" {
  source = "../../modules/firebase_apps"
  count  = var.enable_firebase_apps ? 1 : 0

  providers = {
    google-beta = google-beta
  }

  project_id           = var.project_id
  display_name         = "Dekki Staging"
  android_package_name = "app.dekki.staging"
  apple_bundle_id      = "app.dekki.staging"
}
