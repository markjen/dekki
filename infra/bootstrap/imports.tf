# Import the three projects created by hand on 2026-11-28. These blocks
# are no-ops once the projects are in state; they are kept as the record
# of how the projects entered Terraform management.

import {
  to = google_project.env["staging"]
  id = "dekki-staging"
}

import {
  to = google_project.env["production"]
  id = "dekki-prod"
}

import {
  to = google_project.env["sandbox"]
  id = "dekki-sandbox"
}
