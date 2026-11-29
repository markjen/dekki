# Operator-only root: grants the CI apply identity can never create.
#
# Holds the Firestore runtime binding (roles/datastore.user), a
# project-level conditional binding the apply identity's conditional
# projectIamAdmin cannot grant (only the three write-only telemetry
# roles). Applied by an authorized operator with a user token only —
# never by CI, and never by the terraform-plan.yml workflow. State
# lives in the shared bucket under prefix operator (separate from
# the bootstrap and app roots' prefixes). See infra/README.md
# (Operator root).

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
  }

  backend "gcs" {
    bucket = "dekki-tfstate"
    prefix = "operator"
  }
}
