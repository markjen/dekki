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

module "app" {
  source = "../../modules/app"

  project_id     = var.project_id
  region         = var.region
  env            = var.env
  service_image  = var.service_image
  max_instances  = var.max_instances
  allowed_origin = "https://play.staging.dekki.games"

  # The table service's public URL (#289): the module cannot derive
  # it from the service resource itself (self-referential), and the
  # run.app hash is assigned by Google, not the project number.
  # Verified live (gcloud run services describe, 2026-12-01); stable
  # for this project and service name. If the service is ever
  # recreated under a different project, update this from the new
  # module.app.service_uri output and re-apply.
  service_url = "https://dekki-table-service-zimr2y22fa-uc.a.run.app"
}
