# backups.tf: copy RDS automated backups to ap-south-2 (Hyderabad), encrypted with a key there.
# Meets: CLAUDE.md s4 (backups copied to ap-south-2) and QC brief s4 (only the backup copy
# leaves ap-south-1; encryption at rest on backups).

# QC-NOTE: not verified on a live account that RDS offers cross-Region automated backup replication from ap-south-1 to ap-south-2, nor with manage_master_user_password; AV can check with: aws rds describe-source-regions --region ap-south-2
resource "aws_db_instance_automated_backups_replication" "to_backup_region" {
  provider = aws.backup

  source_db_instance_arn = aws_db_instance.main.arn
  kms_key_id             = aws_kms_key.backup.arn
  retention_period       = var.db_backup_retention_days
}
