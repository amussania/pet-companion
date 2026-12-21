# outputs.tf: values AV and the deploy pipeline need after apply. No secret values are output.
# Meets: CLAUDE.md s6 (secrets never printed) and s10 (AV wires DNS and CloudFront to the ALB).

output "alb_dns_name" {
  description = "ALB DNS name, to be set as the CloudFront origin by AV."
  value       = aws_lb.api.dns_name
}

output "ecr_repository_url" {
  description = "Push pet-api images here, tagged immutably."
  value       = aws_ecr_repository.api.repository_url
}

output "media_bucket_name" {
  description = "Private media bucket name (MEDIA_BUCKET)."
  value       = aws_s3_bucket.media.bucket
}

output "database_url_secret_arn" {
  description = "Secrets Manager secret that AV populates with DATABASE_URL."
  value       = aws_secretsmanager_secret.database_url.arn
}

output "db_master_user_secret_arn" {
  description = "Secret holding the RDS-managed master password (value not output)."
  value       = aws_db_instance.main.master_user_secret[0].secret_arn
}

output "db_endpoint" {
  description = "Private Postgres host name."
  value       = aws_db_instance.main.address
}

output "ecs_cluster_name" {
  description = "ECS cluster name."
  value       = aws_ecs_cluster.main.name
}

output "ecs_service_name" {
  description = "ECS service name."
  value       = aws_ecs_service.api.name
}

output "vpc_id" {
  description = "VPC ID."
  value       = aws_vpc.main.id
}

output "backup_replication_arn" {
  description = "ARN of the replicated automated backups in the backup region."
  value       = aws_db_instance_automated_backups_replication.to_backup_region.id
}

output "migrate_task_definition" {
  description = "Task definition family that runs pet-db-migrate (run it with aws ecs run-task before raising desired_count)."
  value       = aws_ecs_task_definition.migrate.family
}

output "private_subnet_ids" {
  description = "Private subnets for the one-off migration task."
  value       = aws_subnet.private[*].id
}

output "ecs_security_group_id" {
  description = "Security group for the one-off migration task (same as the API tasks)."
  value       = aws_security_group.ecs.id
}
