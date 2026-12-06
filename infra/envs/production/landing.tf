# Landing page for the apex domain (#62, #61): the Eleventy info
# site (site/) served from its own named Firebase Hosting site.
#
# This is NOT a second instantiation of modules/web — that module
# serves the Flutter web app from the play. host, and the apex
# custom domain lived on its site only until the info site landed.
# That time is now: the apex custom domain moves off site
# dekki-prod onto this site (the modules/web apex resource is
# removed in the same change), and the apex ownership TXT in dns.tf
# moves from hosting-site=dekki-prod to hosting-site=dekki-landing.
#
# The site does not exist yet (verified Dec 5 2026: dekki-prod has
# only its default site), so Terraform creates it — no import. The
# apex A record (199.36.158.100, modules/web apex_a) stays: it
# routes apex traffic to Firebase Hosting whichever site owns the
# domain. play.dekki.games stays on dekki-prod, untouched.
#
# Deploy: .github/workflows/site-deploy-prod.yml builds site/ and
# runs `firebase deploy --only hosting` with site/firebase.json
# against this site on push to main. The apex custom domain's
# managed certificate re-provisions on the move (usually within a
# few hours, up to 24); verify with curl after the apply and allow
# time for the cert — the apex may briefly serve the old app or
# Firebase's "Site Not Found" during the move.

resource "google_firebase_hosting_site" "landing" {
  provider = google-beta

  project = var.project_id
  site_id = "dekki-landing"
}

# Custom domain for the apex host, on the landing site. Managed TLS
# is automatic (Let's Encrypt; the zone's CAA already allows it).
# Firebase verifies apex ownership from the
# `hosting-site=dekki-landing` TXT record (see
# infra/envs/production/dns.tf — the dns module's
# extra_apex_txt_records); anything further it requires appears in
# this resource's required_dns_updates — check the
# landing_apex_custom_domain_required_dns_updates output after
# apply. Do not hand-create DNS records — everything is
# Terraform-managed.
resource "google_firebase_hosting_custom_domain" "landing_apex" {
  provider = google-beta

  project       = var.project_id
  site_id       = google_firebase_hosting_site.landing.site_id
  custom_domain = var.domain
}
