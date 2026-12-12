# Sandbox environment root (#106): the third-party developer sandbox
# in the dekki-sandbox project (bootstrap, #39). State lives in the
# shared bucket under prefix envs/sandbox, separate from staging and
# production, so no sandbox apply can touch another environment's
# state. The apply identity (dekki-apply-sandbox) can apply this
# root alone through terraform-apply.yml once the operator
# prerequisites in docs/api/sandbox.md are done; merging this root
# applies nothing (the deploy pipeline dispatches staging, then
# production, only). No google-beta provider: the sandbox serves no
# web app, so the Firebase Hosting module is not instantiated here.

terraform {
  required_version = "1.9.8"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 8.0"
    }
  }

  backend "gcs" {
    bucket = "dekki-tfstate"
    prefix = "envs/sandbox"
  }
}
