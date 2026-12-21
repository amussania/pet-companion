# secrets.tf: the DATABASE_URL secret container. Terraform creates it empty; AV populates it.
# Meets: CLAUDE.md s6 (secrets come from AWS Secrets Manager, never committed) and QC brief s4.
# There is deliberately no aws_secretsmanager_secret_version here, so no value ever enters state.

# QC-NOTE: the RDS-managed master secret rotates on a schedule, so DATABASE_URL should use a separate least-privilege app role (with sslmode=require), not the master password, or it goes stale after rotation.
resource "aws_secretsmanager_secret" "database_url" {
  name                    = "${local.name}/api/database-url"
  description             = "Postgres connection URL for pet-api. Populated by AV, not by Terraform."
  kms_key_id              = aws_kms_key.secrets.arn
  recovery_window_in_days = 7
}
