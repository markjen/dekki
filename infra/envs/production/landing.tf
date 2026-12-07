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
#
# The www host (#584) rides on the same site: www.dekki.games never
# had a custom-domain mapping, so it did not resolve at all, and
# Search Console reported it blocked by robots.txt. The www custom
# domain below plus its CNAME serve the landing site there too; the
# canonical link in site/src/_includes/base.njk consolidates
# www-served pages to the apex. No redirect: Firebase Hosting has
# no apex redirect for a custom domain, and serving the same site
# under www with a canonical is the documented fix.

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
# apex_custom_domain_required_dns_updates output after
# apply. Do not hand-create DNS records — everything is
# Terraform-managed.
resource "google_firebase_hosting_custom_domain" "landing_apex" {
  provider = google-beta

  project       = var.project_id
  site_id       = google_firebase_hosting_site.landing.site_id
  custom_domain = var.domain
}

# Custom domain for the www host, on the same landing site (#584).
# Managed TLS is automatic (Let's Encrypt; the zone's CAA already
# allows it). Firebase verifies a subdomain from its CNAME — the
# anycast A records did NOT satisfy it for play. (Dec 5 2026, see
# modules/web play_cname), so www gets a CNAME to the site's
# default Hosting URL, not an A record. Anything further Firebase
# requires appears in this resource's required_dns_updates — check
# the www_custom_domain_required_dns_updates output after apply.
# Do not hand-create DNS records — everything is Terraform-managed.
resource "google_firebase_hosting_custom_domain" "landing_www" {
  provider = google-beta

  project       = var.project_id
  site_id       = google_firebase_hosting_site.landing.site_id
  custom_domain = "www.${var.domain}"
}

# www CNAME to the landing site's default Hosting URL. A CNAME
# cannot coexist with A/AAAA at the same label — there are none at
# www, so nothing to remove.
resource "google_dns_record_set" "www_cname" {
  project      = var.project_id
  managed_zone = module.dns.zone_name
  name         = "www.${var.domain}."
  type         = "CNAME"
  ttl          = 300
  rrdatas      = ["dekki-landing.web.app."]
}
