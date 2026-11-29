# Dekki bootstrap root: GCP projects, APIs, Terraform state, Workload
# Identity Federation and per-environment deploy identities.
#
# First apply is by an authorized operator against local state (see
# ../README.md), then the state is migrated to the GCS backend declared
# here. Never commit terraform.tfstate or .terraform/ — see the apply
# record in ../README.md.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
  }

  # Added after the first operator apply; the state was then migrated with
  # `terraform init -migrate-state`. The bucket is created by this root
  # (google_storage_bucket.tfstate) and already existed when this block
  # was activated.
  backend "gcs" {
    bucket = "dekki-tfstate"
    prefix = "bootstrap"
  }
}
