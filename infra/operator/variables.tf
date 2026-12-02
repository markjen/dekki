# Inputs for the operator root. Defaults are the staging
# environment; override with -var or a tfvars file when applying
# for another environment. The staging binding follows these
# variables; the production binding (#304) is a second static
# resource in main.tf with production values pinned, because this
# root holds one state file — re-applying it with production
# variables would replace the staging binding instead of adding one.

variable "project_id" {
  description = "GCP project ID for the environment."
  type        = string
  default     = "dekki-staging"
}

variable "env" {
  description = "Environment name."
  type        = string
  default     = "staging"
}

variable "firestore_database" {
  description = "Firestore database ID the runtime binding is conditioned on."
  type        = string
  default     = "(default)"
}
