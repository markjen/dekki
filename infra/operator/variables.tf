# Inputs for the operator root. Defaults are the staging
# environment; override with -var or a tfvars file when applying
# for another environment. Only staging is applied today (prod and
# sandbox app roots do not exist yet).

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
