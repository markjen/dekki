# Sandbox application root (#106). DNS attaches in dns.tf in this
# directory; do not add DNS resources here.
#
# Isolation is the project boundary: the app module creates this
# environment's own Firestore database, Identity Platform config
# (anonymous sign-in only), KMS keys, audit bucket, timer queue and
# runtime identity inside dekki-sandbox, and the service verifies
# tokens only for that project (DEKKI_IDENTITY_PLATFORM_PROJECT).
# No production data, credential or secret is referenced here, and
# variables.tf pins the project so this root cannot be pointed at
# staging or production.
#
# This root is code only until the operator prerequisites in
# docs/api/sandbox.md are done (image-pull grants, the
# operator-held Firestore grant, apex DNS delegation; the JWKS
# secret containers are seeded by terraform-apply.yml itself).
# Merging it applies nothing: terraform-apply.yml is dispatch-only
# and the deploy pipeline dispatches staging, then production.

provider "google" {
  project = var.project_id
  region  = var.region

  # Operator applies use user credentials, which have no quota project
  # of their own: without this, identitytoolkit calls fail with 403
  # SERVICE_DISABLED ("requires a quota project"). Attributing quota to
  # the managed project fixes it; the apply service account (#93) is
  # unaffected in behavior (its requests are already project-scoped).
  # Copied from the staging root, which hit this on its first apply.
  billing_project       = var.project_id
  user_project_override = true
}

module "app" {
  source = "../../modules/app"

  project_id    = var.project_id
  region        = var.region
  env           = var.env
  service_image = var.service_image

  # Public-endpoint cost cap (#106): no idle instances, and a tight
  # maximum (variables.tf validates the ceiling). This bounds spend
  # from unauthenticated or abusive traffic; it is not a
  # per-principal or per-IP quota, which the service does not have
  # yet — see docs/api/sandbox.md.
  min_instances = 0
  max_instances = var.max_instances

  # The one allowed browser origin for CORS. The sandbox serves no
  # first-party web app, so this names the sandbox site origin that
  # does not exist yet rather than allowing any third-party origin:
  # browser clients on other origins are refused by CORS until a
  # deliberate policy change, while native and server-to-server
  # clients (the starter-client audience) are unaffected.
  allowed_origin = "https://sandbox.dekki.games"

  # Sandbox state is disposable (#106 periodic reset), so keep the
  # shortest daily-backup retention the module allows (1 day)
  # instead of staging's 7 or production's 35. Point-in-time
  # recovery stays as declared in the module.
  firestore_backup_retention = "86400s"

  # JWKS secrets (#93): the containers are owned outside this root
  # (the deploy workflow creates them in staging; for the sandbox,
  # terraform-apply.yml seeds its own pair before planning a
  # sandbox apply — see docs/api/sandbox.md). The module wires
  # them as secret env vars and grants the runtime identity
  # access. Names are the module defaults, passed explicitly so
  # the contract is visible at the
  # root, as in the staging root.
  idp_jwks_secret  = "dekki-idp-jwks"
  task_jwks_secret = "dekki-task-jwks"

  # Provision the invite secret containers only; no versions are
  # attached until the operator seeds sandbox-only invite keys per
  # docs/runbooks/deploy.md. Invite joins stay unusable until then
  # rather than sharing staging or production key material.
  invite_keys = {}

  # service_url is deliberately unset: the run.app hash is assigned
  # by Google on the first apply, and with it unset the service runs
  # with timers disabled (it logs timer_disabled). After the first
  # apply, set it from the module.app.service_uri output and
  # re-apply to enable the timer callback, as the module documents.
}
