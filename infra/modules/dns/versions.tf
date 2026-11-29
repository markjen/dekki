# Reusable Dekki DNS module (#53).
#
# One instantiation per environment (staging, production, sandbox).
# Each creates one public Cloud DNS managed zone — the apex zone
# (subdomain "") in the production project, staging.dekki.games in
# the staging project, sandbox.dekki.games in the sandbox project —
# plus the policy records that belong on every zone (CAA, SPF, DKIM,
# DMARC) and, on the apex zone only, the NS (+DS) delegations of the
# child zones. Host records (A/AAAA for play., api., the apex info
# site) are NOT here: they come with Firebase Hosting (#61/#62) and
# the Cloud Run custom-domain wiring.
#
# Mail: no mail provider is chosen yet (support mailbox still a
# placeholder, docs/legal/support.md), so the defaults publish
# restrictive records — SPF "-all" (no host may send as this zone),
# DMARC p=none (monitoring only, no rua mailbox yet), no MX, no
# DKIM. Choosing a provider means setting mx_records, spf_record,
# dkim_records and dmarc_rua on the apex instantiation; the module
# takes them as variables so no code change is needed then.
#
# DNSSEC: on by default. On a child zone (staging., sandbox.) that
# is safe without a DS record in the parent — validators treat the
# zone as unsigned, not bogus — and the parent publishes the child's
# DS via delegation_ds_records once the apex zone exists. On the apex
# zone, the DS record this module outputs (dnssec_ds_records) is
# added by hand in the registrar (Squarespace DNS > DNSSEC > Add
# record); Squarespace disables its own automatic DNSSEC when custom
# nameservers are set, so the Cloud DNS DS is what signs the domain.
# See infra/README.md (DNS, #53) for the registrar steps.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
  }
}
