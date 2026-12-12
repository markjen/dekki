# Firebase app registrations (#69). See versions.tf for why these
# exist and what they do not enable. Deletion policy is ABANDON:
# unregistering an app is a console operation with sign-in
# consequences, never a side effect of a Terraform destroy.

resource "google_firebase_android_app" "default" {
  provider = google-beta

  project         = var.project_id
  display_name    = var.display_name
  package_name    = var.android_package_name
  sha1_hashes     = var.android_sha1_hashes
  deletion_policy = "ABANDON"
}

resource "google_firebase_apple_app" "default" {
  provider = google-beta

  project         = var.project_id
  display_name    = var.display_name
  bundle_id       = var.apple_bundle_id
  team_id         = var.apple_team_id
  deletion_policy = "ABANDON"
}

resource "google_firebase_web_app" "default" {
  provider = google-beta

  project         = var.project_id
  display_name    = var.display_name
  deletion_policy = "ABANDON"
}
