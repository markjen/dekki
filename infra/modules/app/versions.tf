# Reusable Dekki application module.
#
# One instantiation per environment (staging, production, sandbox).
# The module creates the cloud slice in docs/architecture.md: Artifact
# Registry, the Cloud Run table service with its own identity, the
# regional Firestore database with indexes and receipt TTL, KMS keys,
# the restricted audit bucket, Secret Manager containers, Identity
# Platform, and the Cloud Tasks timer queue — plus the service IAM
# for the runtime identity. The per-environment root (infra/envs/<env>)
# instantiates it; DNS attaches separately (infra/envs/<env>/dns.tf,
# #53) and the deploy pipeline (#93) supplies the built service image.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
  }
}
