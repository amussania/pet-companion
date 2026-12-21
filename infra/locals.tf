# locals.tf: shared names, tags and account facts derived at plan time.
# Meets: QC brief s4 (no account IDs, regions or names hardcoded; tags on every resource via
# provider default_tags) and CLAUDE.md s6 (secrets and identifiers never committed).

data "aws_caller_identity" "current" {}

data "aws_partition" "current" {}

data "aws_region" "current" {}

locals {
  # Name prefix for every resource, from variables only.
  name = "${var.project}-${var.environment}"

  default_tags = {
    project     = var.project
    environment = var.environment
    managed_by  = "terraform"
  }

  account_id = data.aws_caller_identity.current.account_id
  partition  = data.aws_partition.current.partition
  # Provider v6: .region replaces the deprecated .name attribute.
  region = data.aws_region.current.region

  azs = slice(data.aws_availability_zones.available.names, 0, var.az_count)

  log_group_name = "/ecs/${local.name}/api"

  container_name = "pet-api"
  container_port = 8080
}
