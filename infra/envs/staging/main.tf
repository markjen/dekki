# Staging application root. DNS attaches in a separate dns.tf file
# in this directory (#53); do not add DNS resources here.

provider "google" {
  project = var.project_id
  region  = var.region
}

module "app" {
  source = "../../modules/app"

  project_id    = var.project_id
  region        = var.region
  env           = var.env
  service_image = var.service_image
  max_instances = var.max_instances
}
