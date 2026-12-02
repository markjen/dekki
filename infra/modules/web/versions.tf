# Reusable Dekki web-hosting module (#61).
#
# One instantiation per environment (staging, production, sandbox).
# Each creates a Firebase Hosting site for play.<subdomain>.dekki.games,
# a Cloud Run domain mapping for api.<subdomain>.dekki.games pointing
# at the table service, and the DNS record sets for both hostnames in
# the environment's zone (see infra/README.md, Web hosting).
#
# Firebase Hosting DNS: the play. A/AAAA records point at Firebase
# Hosting's documented anycast addresses (defaults below); confirm
# them against the custom-domain verification response at first apply
# and update the variables if Firebase shows different values. The
# custom domain's required_dns_updates output (module output
# custom_domain_required_dns_updates) lists whatever Firebase still
# requires after apply, e.g. an ownership TXT record.
#
# Cloud Run domain mapping: the base domain (dekki.games) must be
# verified for the project before the first mapping can be created
# (Search Console verification, once per project — see the module
# README). The mapping is a preview feature; Google states domain
# mappings are not production-ready, so the production instantiation
# is code-only until the team confirms the mapping approach for prod
# (load balancer is the documented alternative).
#
# Staging uses the project's existing default Firebase Hosting site
# (dekki-staging): import it into state before the first apply, do
# not let Terraform try to create it — see the module README.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
    # Firebase Hosting resources only (see the provider note above).
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 8.0"
    }
  }
}
