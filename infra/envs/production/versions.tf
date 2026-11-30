# Production environment root: DNS only for now (#53).
#
# The apex zone (dekki.games) + the staging. delegation live here.
# The app module instantiation comes with the production app root
# (the #52 rollout); until then this root holds only the DNS
# instantiation. State lives in the shared bucket under prefix
# envs/production. Applied by an authorized operator until the apply
# workflow (#93) exists; the apply identity
# (dekki-apply-production) holds roles/dns.admin on dekki-prod
# (bootstrap), so no operator-only grant is needed for this root.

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
    prefix = "envs/production"
  }
}
