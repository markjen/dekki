# Staging application root: instantiates infra/modules/app for
# dekki-staging. State lives in the shared bucket under prefix
# envs/staging (separate from the bootstrap root's prefix). Applied
# by an authorized operator until the apply workflow (#93) exists;
# the apply identity (dekki-apply-staging) can apply this root alone
# (see infra/README.md). DNS attaches in a separate dns.tf file (#53).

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
    prefix = "envs/staging"
  }
}
