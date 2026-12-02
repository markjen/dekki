# Cloud Tasks timer target (#94).
#
# The queue itself lives in main.tf (created by #52, targetless). This
# file wires the HTTP target: the invoker identity Cloud Tasks mints
# its OIDC delivery tokens as, and its `run.invoker` grant on the
# table service. The service verifies those tokens in
# `crates/service/src/timer_gcp.rs` (RS256, issuer
# `accounts.google.com`, audience the callback URL, `email` the
# invoker below), so a stolen or forged token from any other identity
# is refused at the application layer — the `run.invoker` grant is
# the transport gate, the OIDC check is the authorization gate.
#
# The service's timer config comes from the env vars on the Cloud Run
# container in main.tf. The OIDC signing keys are NOT Terraform
# values: Google's certs are public and rotate, so the deploy
# pipeline (#93) fetches them into `DEKKI_TASK_JWKS_JSON` and
# refreshes them; without keys the binary does not serve the
# callback at all (fail closed).

resource "google_service_account" "timer_invoker" {
  project      = var.project_id
  account_id   = "dekki-invoker-${var.env}"
  display_name = "dekki ${var.env} timer invoker"
  description  = "Cloud Tasks OIDC identity that invokes the timer callback on the table service. Holds run.invoker on the service only; it never enqueues tasks or reads data."
}

# The invoker may invoke the service; it holds nothing else. The
# service itself stays publicly invocable (`allUsers` in main.tf)
# because the Connect API authenticates in the app — the timer
# callback is the one route that trusts the OIDC token instead.
resource "google_cloud_run_v2_service_iam_member" "timer_invoker" {
  project  = var.project_id
  location = google_cloud_run_v2_service.table.location
  name     = google_cloud_run_v2_service.table.name
  role     = "roles/run.invoker"
  member   = "serviceAccount:${google_service_account.timer_invoker.email}"
}

output "timer_invoker_service_account" {
  description = "Email of the Cloud Tasks OIDC identity that invokes the timer callback."
  value       = google_service_account.timer_invoker.email
}

output "timer_callback_url" {
  description = "HTTPS URL of the timer callback; also the OIDC audience for task tokens. Empty while var.service_url is unset (timers disabled)."
  value       = local.timer_callback_url
}
