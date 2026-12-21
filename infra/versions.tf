# versions.tf: Terraform and provider versions, the two AWS providers and the state backend.
# Meets: CLAUDE.md s3/s4 (AWS ap-south-1, backups copied to ap-south-2) and QC brief s4
# Terraform item 1 (everything in ap-south-1 unless it is a backup copy to ap-south-2).

terraform {
  required_version = ">= 1.11" # use_lockfile (S3-native state locking) is stable from 1.11

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 6.0"
    }
  }

  # Partial backend on purpose. AV supplies bucket, key, region (ap-south-1) and
  # use_lockfile = true at init time, for example:
  #   terraform init -backend-config=backend.staging.hcl
  # The state bucket belongs to the AWS account, which AV owns (CLAUDE.md s10).
  # .terraform.lock.hcl is not committed (see infra/.gitignore).
  backend "s3" {}
}

# Primary region for every resource (CLAUDE.md s1: launch in India, AWS Mumbai).
provider "aws" {
  region = "ap-south-1"

  default_tags {
    tags = local.default_tags
  }
}

# Backup region, used ONLY for the copy of RDS automated backups and its KMS key.
# QC-NOTE: ap-south-2 (Hyderabad) is an opt-in region; AV must enable it on the account before apply.
provider "aws" {
  alias  = "backup"
  region = "ap-south-2"

  default_tags {
    tags = local.default_tags
  }
}
