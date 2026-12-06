# Firebase Hosting + custom domains for the Dekki web app (#61).
#
# One instantiation per environment: a Firebase Hosting site for
# play.<subdomain>.<domain>, a Cloud Run domain mapping for
# api.<subdomain>.<domain> pointing at the table service, and the DNS
# record sets for both hostnames in the environment's zone. The
# apex instantiation (subdomain == "") additionally puts the apex
# domain itself on the same site, so https://<domain>/ serves the
# same web app as the play. host. The per-environment root
# (infra/envs/<env>/web.tf) instantiates this module; the apex info
# site (#62) gets its own named Firebase site, not a second
# instantiation of this module.

locals {
  # Trailing dot: Cloud DNS wants fully qualified record names.
  play_hostname = var.subdomain == "" ? "play.${var.domain}" : "play.${var.subdomain}.${var.domain}"
  api_hostname  = var.subdomain == "" ? "api.${var.domain}" : "api.${var.subdomain}.${var.domain}"
  play_dns_name = "${local.play_hostname}."
  api_dns_name  = "${local.api_hostname}."
  apex_dns_name = "${var.domain}."
}

# ------------------------------------------------------- Firebase Hosting
# The site itself. Staging: the default site dekki-staging already
# exists (the project is a Firebase project) — import it into state
# before the first apply (see README.md); do not let Terraform try
# to create it. Production: same story — dekki-prod is a Firebase
# project since Dec 5 2026 and its default site dekki-prod already
# exists, so import it before the first apply too.

resource "google_firebase_hosting_site" "site" {
  provider = google-beta

  project = var.project_id
  site_id = var.hosting_site_id
}

# Custom domain for the play. host. Managed TLS is automatic
# (Let's Encrypt; the zone's CAA already allows letsencrypt.org —
# see infra/modules/dns). Firebase verifies ownership from the DNS
# records below; any further records it requires (e.g. an ownership
# TXT) appear in the custom_domain_required_dns_updates output after apply.
resource "google_firebase_hosting_custom_domain" "play" {
  provider = google-beta

  project       = var.project_id
  site_id       = google_firebase_hosting_site.site.site_id
  custom_domain = local.play_hostname
}

# Custom domain for the apex host, on the same site as play. — the
# landing page is https://<domain>/, and #62's full info site is a
# separate future step, so for now the apex serves the same Flutter
# web app as the play. host. Created only for the apex
# instantiation (var.subdomain == ""): a staging instantiation
# must not claim the apex domain. Firebase verifies apex ownership
# from the `hosting-site=<site>` TXT record (see the apex_a
# comment below); anything further it requires appears in this
# resource's required_dns_updates — check the
# apex_custom_domain_required_dns_updates output after apply, since
# the module output only exposes the play. domain's updates.
resource "google_firebase_hosting_custom_domain" "apex" {
  count = var.subdomain == "" ? 1 : 0

  provider = google-beta

  project       = var.project_id
  site_id       = google_firebase_hosting_site.site.site_id
  custom_domain = var.domain
}

# ------------------------------------------------- Cloud Run domain mapping
# api.<subdomain>.<domain> -> the table service. Google-managed
# certificate is automatic (pki.goog is in the zone's CAA). The
# mapping is created only after the CNAME exists: the mapping API
# requires the domain's DNS to point at Google first, and the base
# domain must be verified for the project (Search Console, once per
# project — see README.md). Domain mappings are a preview feature
# and Google states they are not production-ready; the production
# instantiation is code-only until the team confirms the mapping
# approach for prod.

resource "google_cloud_run_domain_mapping" "api" {
  count = var.enable_api_mapping ? 1 : 0

  location = var.region
  name     = local.api_hostname

  metadata {
    namespace = var.project_id
  }

  spec {
    route_name = var.service_name
  }

  depends_on = [google_dns_record_set.api_cname]
}

# ------------------------------------------------------------ DNS records
# play. CNAME to the site's default Hosting URL. Firebase verifies
# ownership of a subdomain from this CNAME — the A/AAAA anycast
# addresses (199.36.158.100 / 2620:0:890::100) did NOT satisfy it:
# after the first apply the custom-domain verification response
# (required_dns_updates, checked Dec 5 2026) showed ownership
# OWNERSHIP_MISSING, desired CNAME play.staging.dekki.games ->
# dekki-staging.web.app (ADD) and the AAAA record flagged REMOVE,
# and play.staging.dekki.games answered 404 until the CNAME lands.
# A CNAME cannot coexist with A/AAAA at the same label, so the
# anycast records are gone entirely — do not re-add them.
resource "google_dns_record_set" "play_cname" {
  project      = var.project_id
  managed_zone = var.zone_name
  name         = local.play_dns_name
  type         = "CNAME"
  ttl          = var.dns_ttl
  rrdatas      = ["${var.hosting_site_id}.web.app."]
}

# Apex A to Firebase Hosting's documented anycast address. A
# CNAME cannot live at the apex, so the anycast record is the
# correct record type here — the staging CNAME lesson applies to
# subdomains only: Firebase verifies a subdomain from its CNAME
# (the anycast records did NOT satisfy it, Dec 5 2026). Apex
# ownership is verified via the `hosting-site=<site>` TXT record,
# kept permanently in the apex zone's TXT record set (see
# infra/envs/production/dns.tf — the dns module's
# extra_apex_txt_records); the A record routes traffic. There is
# deliberately NO AAAA record at the apex: the live verification
# response for the apex custom domain (Dec 5 2026) flags the AAAA
# for REMOVE and its desired state is A-only — do not re-add it.
# If the post-apply verification response (the apex custom
# domain's required_dns_updates, via the Firebase console, or the
# apex_custom_domain_required_dns_updates output) asks for anything
# else, add it and re-apply; do not hand-create DNS records.
resource "google_dns_record_set" "apex_a" {
  count = var.subdomain == "" ? 1 : 0

  project      = var.project_id
  managed_zone = var.zone_name
  name         = local.apex_dns_name
  type         = "A"
  ttl          = var.dns_ttl
  rrdatas      = ["199.36.158.100"]
}

# api. CNAME to Google's Cloud Run host, per the domain-mapping
# convention (the mapping's certificate provisioning reads it).
# Gated with the mapping: without a mapping the hostname would
# resolve to Google's frontend with no service behind it.
resource "google_dns_record_set" "api_cname" {
  count = var.enable_api_mapping ? 1 : 0

  project      = var.project_id
  managed_zone = var.zone_name
  name         = local.api_dns_name
  type         = "CNAME"
  ttl          = var.dns_ttl
  rrdatas      = ["ghs.googlehosted.com."]
}
