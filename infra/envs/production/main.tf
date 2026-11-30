# Production environment root (DNS only for now, #53). The app
# module instantiation comes with the production app root.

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
