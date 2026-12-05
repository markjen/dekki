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

# Firebase Hosting resources live in the google-beta provider only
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

  # Provision first, then attach both versions per docs/runbooks/deploy.md.
  # Seeded Dec 5 2026 (operator): version 1 of both invite secrets.
  invite_keys = {
    index_version = 1
    wrap_version  = 1
  }

  # service_url is intentionally unset here (module default ""): no
  # production service exists yet, so its run.app hash is unknown.
  # The first apply runs with timers disabled (the service logs
  # timer_disabled); the operator then sets service_url from the
  # module.app.service_uri output and re-applies, per the module's
  # service_url docs (#289). Do not guess the hash — it is assigned
  # by Google, not the project number.
}
