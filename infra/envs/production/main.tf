# Production application root (#304). DNS attaches in a separate dns.tf
# file in this directory (#53); do not add DNS resources here.

provider "google" {
  project = var.project_id
  region  = var.region

  # Operator applies use user credentials, which have no quota project
  # of their own: without this, identitytoolkit calls fail with 403
  # SERVICE_DISABLED ("requires a quota project"). Attributing quota to
  # the managed project fixes it; the apply service account (#93) is
  # unaffected in behavior (its requests are already project-scoped).
  # Copied from the staging root, which hit this on its first apply.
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

  project_id    = var.project_id
  region        = var.region
  env           = var.env
  service_image = var.service_image
  max_instances = var.max_instances

  # The web app's origin (#61): the table service allows exactly one
  # browser origin for CORS, and the production web app served from
  # Firebase Hosting must be it (the service otherwise allows only
  # its built-in default, http://localhost:8081).
  allowed_origin = "https://play.dekki.games"

  # Web sign-in (#69): the play host must be an Identity Platform
  # authorized domain or Google/Apple redirects are refused. The
  # Firebase default domains are added by the module.
  identity_authorized_domains = ["play.dekki.games"]

  # Provider credentials (#69): null until the operator supplies them
  # through the apply workflow's environment secrets; see
  # variables.tf. Wired through so apply-time supply actually works
  # and routine deploys keep the providers instead of destroying
  # them.
  google_sign_in = var.google_sign_in
  apple_sign_in  = var.apple_sign_in

  # Daily Firestore backups kept 35 days in production (#102); the
  # module default (7 days) is the staging retention. PITR (7-day
  # window) is declared in the module for every environment.
  firestore_backup_retention = "3024000s"

  # Provision first, then attach both versions per docs/runbooks/deploy.md.
  # Seeded Dec 5 2026 (operator): version 1 of both invite secrets.
  invite_keys = {
    index_version = 1
    wrap_version  = 1
  }

  # The table service's public URL (#289, #304): the module cannot derive
  # it from the service resource itself (self-referential), and the
  # run.app hash is assigned by Google, not the project number.
  # Verified live 2026-12-06 (module.app.service_uri output; /health 200
  # on the serving revision); stable for this project and service name.
  # Setting this enables timers: the module builds
  # DEKKI_TIMER_CALLBACK_URL from it, and with it unset the service
  # runs with timers disabled (it logs timer_disabled). If the service
  # is ever recreated under a different project, update this from the
  # new module.app.service_uri output and re-apply.
  service_url = "https://dekki-table-service-ciwh7g7n7q-uc.a.run.app"
}

# Firebase app registrations for sign-in (#69): Android/Apple/web
# apps for the prod flavor, gated by
# var.enable_firebase_apps until the bootstrap registrar grant
# lands. Registering enables no provider; see
# infra/modules/firebase_apps/README.md. SHA-1 fingerprints and
# the Apple Team ID are operator-supplied later (module variables).
module "firebase_apps" {
  source = "../../modules/firebase_apps"
  count  = var.enable_firebase_apps ? 1 : 0

  providers = {
    google-beta = google-beta
  }

  project_id           = var.project_id
  display_name         = "Dekki"
  android_package_name = "app.dekki"
  apple_bundle_id      = "app.dekki"
}
