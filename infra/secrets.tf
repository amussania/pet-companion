# secrets.tf: the DATABASE_URL and GEMINI_API_KEY secret containers. Terraform creates them empty; AV populates them.
# Meets: CLAUDE.md s6 (secrets come from AWS Secrets Manager, never committed) and QC brief s4.
# There is deliberately no aws_secretsmanager_secret_version here, so no value ever enters state.

# QC-NOTE: the RDS-managed master secret rotates on a schedule, so DATABASE_URL should use a separate least-privilege app role (with sslmode=require), not the master password, or it goes stale after rotation.
resource "aws_secretsmanager_secret" "database_url" {
  name                    = "${local.name}/api/database-url"
  description             = "Postgres connection URL for pet-api. Populated by AV, not by Terraform."
  kms_key_id              = aws_kms_key.secrets.arn
  recovery_window_in_days = 7
}

# M3: the Gemini API key for the art generator (AV, 2026-12-21: key only from GEMINI_API_KEY, filled
# from Secrets Manager; AV owns the Google account and billing). Created empty; AV puts the value
# in by hand. No secret version here, so the key never enters Terraform state.
resource "aws_secretsmanager_secret" "gemini_api_key" {
  name                    = "${local.name}/api/gemini-api-key"
  description             = "Gemini API key for pet-api's art generator. Populated by AV, not by Terraform."
  kms_key_id              = aws_kms_key.secrets.arn
  recovery_window_in_days = 7
}
