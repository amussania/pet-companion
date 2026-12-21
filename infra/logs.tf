# logs.tf: CloudWatch log group for the API, KMS encrypted, with a fixed retention.
# Meets: QC brief s4 (encryption at rest) and CLAUDE.md s4 (tracing output kept in ap-south-1).

resource "aws_cloudwatch_log_group" "api" {
  name              = local.log_group_name
  retention_in_days = var.log_retention_days
  kms_key_id        = aws_kms_key.logs.arn
}
