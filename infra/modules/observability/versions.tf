# Dekki observability module (#101).
#
# Dashboards, log-based metrics, alerts, billing budgets and uptime
# checks for one environment. Nothing here serves traffic: it only
# observes the Cloud Run table service, Firestore and the public hosts
# the application module and DNS module create. Apply through the
# reviewed path (see infra/README.md); never hand-create these
# resources in the console.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
    # time_sleep below (#594): waits out the log-based-metric
    # propagation window before alert policies are created.
    time = {
      source  = "hashicorp/time"
      version = "~> 0.12"
    }
  }
}
