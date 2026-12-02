# Production environment root: the apex zone (dekki.games) + the
# staging. delegation live here, plus the app module instantiation
# (#304). State lives in the shared bucket under prefix
# envs/production. Applied by an authorized operator until the apply
# workflow (#93) exists; the apply identity
# (dekki-apply-production) holds roles/dns.admin on dekki-prod
# (bootstrap), so no operator-only grant is needed for this root —
# except the Firestore runtime binding, which lives in the operator
# root (#196, #304).

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
    # Firebase Hosting resources only (see infra/modules/web/versions.tf).
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 8.0"
    }
  }

  backend "gcs" {
    bucket = "dekki-tfstate"
    prefix = "envs/production"
  }
}
