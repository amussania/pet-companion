# network.tf: VPC, private subnets for ECS and RDS, public subnets for the ALB only.
# Meets: QC brief s4 (database not reachable from the internet; no open 0.0.0.0/0 anywhere)
# and CLAUDE.md s3/s4 (ECS Fargate and RDS in ap-south-1). No NAT gateway in M2.

data "aws_availability_zones" "available" {
  state = "available"

  filter {
    name   = "opt-in-status"
    values = ["opt-in-not-required"]
  }
}

# CloudFront origin-facing address ranges, AWS managed. Used by the ALB security group
# and the public route table so the ALB only talks to CloudFront.
data "aws_ec2_managed_prefix_list" "cloudfront" {
  name = "com.amazonaws.global.cloudfront.origin-facing"
}

resource "aws_vpc" "main" {
  cidr_block = var.vpc_cidr
  # Both needed for interface endpoint private DNS.
  enable_dns_support   = true
  enable_dns_hostnames = true

  tags = {
    Name = "${local.name}-vpc"
  }
}

# Lock the VPC default security group: no rules at all, so nothing can use it by accident.
resource "aws_default_security_group" "default" {
  vpc_id = aws_vpc.main.id

  tags = {
    Name = "${local.name}-default-locked"
  }
}

# ---- private subnets: ECS tasks, RDS, interface endpoints -------------------

resource "aws_subnet" "private" {
  count = var.az_count

  vpc_id                  = aws_vpc.main.id
  cidr_block              = cidrsubnet(var.vpc_cidr, 4, count.index)
  availability_zone       = local.azs[count.index]
  map_public_ip_on_launch = false

  tags = {
    Name = "${local.name}-private-${local.azs[count.index]}"
    tier = "private"
  }
}

# Only the local route plus the S3 gateway endpoint route (endpoints.tf). No internet path.
resource "aws_route_table" "private" {
  vpc_id = aws_vpc.main.id

  tags = {
    Name = "${local.name}-private"
  }
}

resource "aws_route_table_association" "private" {
  count = var.az_count

  subnet_id      = aws_subnet.private[count.index].id
  route_table_id = aws_route_table.private.id
}

# ---- public subnets: the ALB only -------------------------------------------

resource "aws_subnet" "public" {
  count = var.az_count

  vpc_id                  = aws_vpc.main.id
  cidr_block              = cidrsubnet(var.vpc_cidr, 4, count.index + 8)
  availability_zone       = local.azs[count.index]
  map_public_ip_on_launch = false

  tags = {
    Name = "${local.name}-public-${local.azs[count.index]}"
    tier = "public"
  }
}

resource "aws_internet_gateway" "main" {
  vpc_id = aws_vpc.main.id

  tags = {
    Name = "${local.name}-igw"
  }
}

resource "aws_route_table" "public" {
  vpc_id = aws_vpc.main.id

  tags = {
    Name = "${local.name}-public"
  }
}

# Default route for the public subnets, which hold only the ALB. A route decides where replies
# go; it lets nothing in. Who may reach the ALB is decided by its security group (alb.tf), which
# admits port 443 from the CloudFront origin-facing prefix list only. Private subnets (ECS, RDS)
# have no internet route at all.
# QC-NOTE: replaced the builder's first draft (a route to the CloudFront prefix list only), which
# would exceed the default 50-routes-per-table quota (the list weighs about 55) and fail apply.
resource "aws_route" "public_default" {
  route_table_id         = aws_route_table.public.id
  destination_cidr_block = "0.0.0.0/0"
  gateway_id             = aws_internet_gateway.main.id
}

resource "aws_route_table_association" "public" {
  count = var.az_count

  subnet_id      = aws_subnet.public[count.index].id
  route_table_id = aws_route_table.public.id
}
