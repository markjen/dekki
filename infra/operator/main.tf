# Operator-only grants. Applied by an authorized operator with a
# user token only — never by CI (see versions.tf and
# infra/README.md). The runtime service account itself is created
# by the app root (infra/modules/app); this root references it by
# email, so it can be applied before or after the app root — IAM
# allows a binding to a not-yet-created member.

provider "google" {
  project = var.project_id

  # Operator applies use user credentials, which have no quota project
  # of their own: without this, Identity Platform calls fail with 403
  # SERVICE_DISABLED ("requires a quota project"). This root makes no
  # Identity Platform calls today, but attributing quota to the
  # managed project keeps operator applies working if it ever does
  # (same note as the staging root's provider block).
  billing_project       = var.project_id
  user_project_override = true
}

# Firestore runtime binding — the one grant the CI apply identity
# can never create. There is no database-level IAM policy (the
# Firestore Admin API does not implement get/setIamPolicy on a
# database — 404/501, verified live Nov 29, 2026), so per-database
# access is a PROJECT-level binding with an IAM condition on the
# database resource name — the narrowest grant the platform offers
# for one database. Moved here from infra/modules/app (#196): the
# apply identity's conditional projectIamAdmin can grant only the
# three write-only telemetry roles, and the member restriction does
# not work (IAM never populates modifiedGrantsByMember, #137), so
# extending its grantable roles with roles/datastore.user would let
# CI grant full Firestore read/write to any member. This binding is
# static (one per environment, for the runtime identity) and is
# applied by the operator only.
resource "google_project_iam_member" "runtime_firestore" {
  project = var.project_id
  role    = "roles/datastore.user"
  member  = "serviceAccount:dekki-runtime-${var.env}@${var.project_id}.iam.gserviceaccount.com"

  condition {
    title       = "dekki-runtime-${var.env} Firestore access"
    description = "Restrict dekki-runtime-${var.env} datastore.user to the ${var.firestore_database} Firestore database."
    expression  = "resource.name == \"projects/${var.project_id}/databases/${var.firestore_database}\""
  }
}

# Production binding (#304): same grant for dekki-runtime-production
# on dekki-prod. A second static resource (not a second apply of
# this root with -var overrides): this root holds one state file,
# so re-applying it with production variables would replace the
# staging binding above instead of adding one. The operator applies
# this root once with the defaults and gets both bindings; the
# production app root creates the runtime identity itself.
resource "google_project_iam_member" "runtime_firestore_production" {
  project = "dekki-prod"
  role    = "roles/datastore.user"
  member  = "serviceAccount:dekki-runtime-production@dekki-prod.iam.gserviceaccount.com"

  condition {
    title       = "dekki-runtime-production Firestore access"
    description = "Restrict dekki-runtime-production datastore.user to the (default) Firestore database."
    expression  = "resource.name == \"projects/dekki-prod/databases/(default)\""
  }
}
