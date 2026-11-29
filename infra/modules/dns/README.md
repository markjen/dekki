# DNS module (`infra/modules/dns`)

One public Cloud DNS managed zone per instantiation, plus the policy
records that belong on every zone. See `infra/README.md` (DNS, #53)
for the registrar record and the remaining manual steps.

## Zone layout

| Instantiation | Zone | Project | Root |
| --- | --- | --- | --- |
| Apex | `dekki.games` | `dekki-prod` | `infra/envs/production/dns.tf` — not yet: no production env root exists, so the apex zone is the follow-up to this PR |
| Staging | `staging.dekki.games` | `dekki-staging` | `infra/envs/staging/dns.tf` (this PR) |
| Sandbox | `sandbox.dekki.games` | `dekki-sandbox` | `infra/envs/sandbox/dns.tf` — with the sandbox env root, when it exists |

The apex instantiation also carries the child delegations
(`delegations` + `delegation_ds_records`): NS records for
`staging.` / `sandbox.` pointing at the child zones' nameservers
(the child roots' `dns_name_servers` outputs), plus the child zones'
DS records (the child roots' `dnssec_ds_records` outputs) so the
DNSSEC chain reaches them. The registrar points at the apex zone
only — never at a child zone's nameservers.

## What each zone gets

- Managed zone with DNSSEC signing on by default (`enable_dnssec`).
  On a child zone this is safe before the parent publishes its DS:
  validators treat the zone as unsigned, not bogus. On the apex zone
  the DS record (module output `dnssec_ds_records`) is added by hand
  at the registrar after apply.
- CAA (`issue` + `issuewild` per issuer): `letsencrypt.org` (Firebase
  Hosting managed certificates) and `pki.goog` (Cloud Run /
  Google-managed certificates). Empty `caa_issuers` disables it.
- SPF TXT at the apex, DMARC TXT at `_dmarc`, DKIM TXT per selector
  under `_domainkey`, MX at the apex — all from variables.
- Delegation NS / DS record sets, from `delegations` /
  `delegation_ds_records` (apex instantiation only).

## Mail status: no provider chosen yet

The support mailbox is still a placeholder
(`docs/legal/support.md`) and no mail provider is chosen, so the
defaults publish restrictive records: SPF `v=spf1 -all` (no host may
send as this zone), DMARC `p=none` with no `rua` (monitoring only,
no reporting mailbox), no MX, no DKIM. Identity Platform auth emails
send from the Firebase sender domain, not from `dekki.games`, so
they need no records here. When a provider is chosen, set
`mx_records`, `spf_record`, `dkim_records` and `dmarc_rua` on the
apex instantiation — no code change is needed.

## What this module deliberately does not do

- **No host records.** A/AAAA for the apex info site, `play.`,
  `api.` and their staging/sandbox equivalents come with Firebase
  Hosting (#61/#62) and the Cloud Run custom-domain wiring.
- **No apex zone yet.** It needs the production env root, which does
  not exist; the apex instantiation is the follow-up PR, with
  `delegations = { staging = <staging dns_name_servers>, ... }`.
- **No registrar changes.** The nameserver switch and the DS record
  at Squarespace are manual steps for the owner (see
  `infra/README.md`).
