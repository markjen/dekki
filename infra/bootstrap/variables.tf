# Inputs for the Dekki bootstrap root. Defaults are the projects created
# by hand on 2026-11-28 (see ../README.md § Operator inputs); override
# with -var or a tfvars file only if the projects are ever recreated.
#
# billing_account_id and operator_email have NO defaults on purpose:
# they identify a person and a billing account, and do not belong as
# committed defaults in a public repo (review note on PR #133). The
# operator supplies them in an untracked terraform.tfvars (see
# terraform.tfvars.example); the plan workflow reads them from the
# repo variables TF_VAR_BILLING_ACCOUNT_ID / TF_VAR_OPERATOR_EMAIL.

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
  description = "Billing account the projects are linked to. No default: supply via terraform.tfvars (operator) or TF_VAR_BILLING_ACCOUNT_ID (plan workflow)."
  type        = string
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

variable "enable_sandbox_iam_reader_members" {
  description = "Plan the sandbox audit-bucket/timer-queue IAM-reader members (#106). Default false: dekki-audit-sandbox and dekki-timers-sandbox do not exist until the first sandbox apply creates them, and an IAM member on a nonexistent bucket or queue would fail a bootstrap apply. Flip to true after that first sandbox apply — in the operator tfvars and in the TF_VAR_ENABLE_SANDBOX_IAM_READER_MEMBERS repo variable the CI bootstrap plans read — then re-apply this root."
  type        = bool
  default     = false
}

variable "operator_email" {
  description = "Human operator who runs the first apply and holds state admin while bootstrap applies are operator-driven. No default: supply via terraform.tfvars (operator) or TF_VAR_OPERATOR_EMAIL (plan workflow)."
  type        = string
}
