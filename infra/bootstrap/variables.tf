# Inputs for the Dekki bootstrap root. Defaults are the projects created
# by hand on 2026-11-28 (see ../README.md § Operator inputs); override
# with -var or a tfvars file only if the projects are ever recreated.

variable "project_ids" {
  description = "GCP project IDs per environment. These projects already exist and are imported, not created."
  type        = map(string)
  default = {
    staging    = "dekki-staging"
    production = "dekki-prod"
    sandbox    = "dekki-sandbox"
  }
}

variable "project_numbers" {
  description = "GCP project numbers per environment, used in Workload Identity Federation principal sets."
  type        = map(string)
  default = {
    staging    = "633758633000"
    production = "72223511323"
    sandbox    = "1058726932536"
  }
}

variable "project_names" {
  description = "Display names per environment, matching the names set when the projects were created."
  type        = map(string)
  default = {
    staging    = "Dekki Staging"
    production = "Dekki Production"
    sandbox    = "Dekki Sandbox"
  }
}

variable "billing_account_id" {
  description = "Billing account the projects are linked to (My Billing Account)."
  type        = string
  default     = "01A109-24E28A-C1DE6A"
}

variable "github_repo" {
  description = "GitHub repository federated by Workload Identity Federation, as owner/name."
  type        = string
  default     = "markjen/dekki"
}

variable "region" {
  description = "Region for regional resources (state bucket location)."
  type        = string
  default     = "us-central1"
}

variable "state_bucket_name" {
  description = "Globally unique name of the GCS bucket holding Terraform state."
  type        = string
  default     = "dekki-tfstate"
}

variable "operator_email" {
  description = "Human operator who runs the first apply and holds state admin while bootstrap applies are operator-driven."
  type        = string
  default     = "markjen@gmail.com"
}
