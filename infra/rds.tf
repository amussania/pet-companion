# rds.tf: Postgres 16 on RDS, private, encrypted, TLS only, master password managed by RDS.
# Meets: QC brief s4 (database not reachable from the internet; encryption at rest on RDS and
# backups), CLAUDE.md s4 (RDS Postgres 16+) and CLAUDE.md s6 (secrets never in code).

resource "aws_db_subnet_group" "main" {
  name        = "${local.name}-db"
  description = "Private subnets for ${local.name} Postgres"
  subnet_ids  = aws_subnet.private[*].id
}

resource "aws_db_parameter_group" "pg16" {
  name        = "${local.name}-pg16"
  family      = "postgres16"
  description = "${local.name} Postgres 16, TLS required"

  # Reject any connection that is not TLS.
  parameter {
    name  = "rds.force_ssl"
    value = "1"
  }
}

# Inline rules only on this group: Postgres from the ECS service security group, nothing else.
# No egress rules: the database never starts outbound connections.
resource "aws_security_group" "rds" {
  name        = "${local.name}-rds"
  description = "Postgres from the API service only"
  vpc_id      = aws_vpc.main.id

  ingress {
    description     = "Postgres from ECS tasks"
    from_port       = 5432
    to_port         = 5432
    protocol        = "tcp"
    security_groups = [aws_security_group.ecs.id]
  }

  tags = {
    Name = "${local.name}-rds"
  }
}

resource "aws_db_instance" "main" {
  identifier     = "${local.name}-pg"
  engine         = "postgres"
  engine_version = var.db_engine_version
  instance_class = var.db_instance_class

  allocated_storage     = var.db_allocated_storage
  max_allocated_storage = var.db_max_allocated_storage
  storage_type          = "gp3"
  storage_encrypted     = true
  kms_key_id            = aws_kms_key.rds.arn

  db_name  = var.db_name
  username = var.db_master_username
  # RDS generates the master password and keeps it in Secrets Manager; no password argument.
  manage_master_user_password   = true
  master_user_secret_kms_key_id = aws_kms_key.secrets.arn

  db_subnet_group_name   = aws_db_subnet_group.main.name
  vpc_security_group_ids = [aws_security_group.rds.id]
  parameter_group_name   = aws_db_parameter_group.pg16.name
  publicly_accessible    = false
  multi_az               = var.db_multi_az
  ca_cert_identifier     = "rds-ca-rsa2048-g1"

  backup_retention_period = var.db_backup_retention_days
  # 18:30-19:30 UTC is 00:00-01:00 IST.
  backup_window         = "18:30-19:30"
  maintenance_window    = "sun:20:00-sun:21:00"
  copy_tags_to_snapshot = true

  deletion_protection       = true
  skip_final_snapshot       = false
  final_snapshot_identifier = "${local.name}-pg-final"

  performance_insights_enabled = false
  auto_minor_version_upgrade   = true
  apply_immediately            = false
}
