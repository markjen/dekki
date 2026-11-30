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

  project_id    = var.project_id
  region        = var.region
  env           = var.env
  service_image = var.service_image
  max_instances = var.max_instances
}
