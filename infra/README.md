# infra: M2 staging stack (Terraform)

Terraform for the M2 backend skeleton. It covers CLAUDE.md sections 3, 4 and 9 and the Terraform items in section 4 of the QC brief.

**Status: written, never planned or applied.** Terraform and the AWS CLI are not installed on the build machine, and it has no AWS credentials. Nobody has run `terraform validate`, `plan` or `apply` on this code. AV runs the first `init`, `validate` and `plan` against the staging account. Claude Code does not deploy (CLAUDE.md s9).

## What it creates

Everything is in `ap-south-1` (Mumbai) except the backup copy, which goes to `ap-south-2` (Hyderabad).

| File | Creates |
| --- | --- |
| `versions.tf` | Terraform >= 1.11 (S3-native state locking), AWS provider ~> 6.0, default provider in `ap-south-1`, aliased `backup` provider in `ap-south-2`, partial S3 backend |
| `locals.tf` | Name prefix `<project>-<environment>`, default tags (`project`, `environment`, `managed_by`), account, partition and region lookups |
| `network.tf` | VPC with DNS on; private subnets (ECS, RDS, endpoints) and public subnets (ALB only) across `az_count` AZs; internet gateway; locked default security group. **No NAT gateway.** The public route table has a default route to the internet gateway (it admits nothing by itself; the ALB security group allows only CloudFront) |
| `endpoints.tf` | S3 gateway endpoint; interface endpoints for `ecr.api`, `ecr.dkr`, `logs`, `secretsmanager` with private DNS; endpoint security group allowing 443 only from the ECS security group |
| `kms.tf` | Customer managed keys with rotation for RDS, backup copy (in `ap-south-2`), media bucket, secrets, ECR and logs. The logs key policy allows CloudWatch Logs for the one log group; the backup key policy allows use only through RDS in `ap-south-2` |
| `rds.tf` | Postgres 16: private subnets, `publicly_accessible = false`, ingress 5432 only from the ECS security group, KMS-encrypted storage, master password managed by RDS in Secrets Manager, `rds.force_ssl = 1`, deletion protection, final snapshot, copy tags to snapshots, Performance Insights off |
| `backups.tf` | Replicates automated backups to `ap-south-2`, encrypted with the `ap-south-2` key |
| `s3.tf` | Private media bucket: all four public access blocks, `BucketOwnerEnforced` (no ACLs), SSE-KMS with bucket key, versioning, lifecycle rules, and a policy that denies anything not on TLS 1.2 or newer |
| `ecr.tf` | `pet-api` repository: immutable tags, scan on push, KMS encryption, untagged image cleanup |
| `secrets.tf` | Empty `DATABASE_URL` secret (KMS-encrypted). It has no value in Terraform or in state |
| `logs.tf` | API log group, KMS-encrypted, retention `log_retention_days` (default 30) |
| `iam.tf` | Execution role: pulls the one repository, writes the one log group, reads the one secret and decrypts with the secrets key. Task role: object actions on `accounts/*` in the media bucket, listing limited to the `accounts/` prefix, media key use |
| `ecs.tf` | Fargate cluster with Container Insights; API task definition (read-only root, non-root user, all capabilities dropped, secrets block for `DATABASE_URL`, every API setting from a variable); one-off `migrate` task definition running `pet-db-migrate`; service in private subnets without public IPs. Task egress goes only to the RDS security group on 5432, the endpoint security group on 443 and the S3 prefix list on 443 |
| `alb.tf` | Internet-facing ALB with an HTTPS listener only (TLS 1.3/1.2 policy), `drop_invalid_header_fields`, ingress only from the CloudFront origin-facing prefix list, target group HTTP 8080 with `/healthz` checks |
| `outputs.tf` | ALB DNS name, ECR URL, bucket name, secret ARNs (never values), DB host, cluster and service names |

There is no `0.0.0.0/0` or `::/0` security group rule, ingress or egress. The only `0.0.0.0/0` in the code is the public subnets' default route to the internet gateway, which the ALB needs to answer CloudFront; it admits nothing by itself.

## What AV must supply

1. **State backend.** A state bucket in `ap-south-1`. Then run `terraform init -backend-config=backend.staging.hcl`, where that file sets `bucket`, `key`, `region = "ap-south-1"` and `use_lockfile = true`. Do not commit the file; `infra/.gitignore` already ignores `backend.*.hcl`.
2. **Required variables.** These have no defaults:
   - `certificate_arn`: an ACM certificate **in ap-south-1** for the API host name. The domains belong to AV.
   - `api_image`: the full image reference from the ECR output, with an immutable tag or a `@sha256:` digest. `latest` is rejected.
   - `minor_signups`: `enabled` or `disabled`. This is AV's call (CLAUDE.md s11).
3. **Enable the opt-in region `ap-south-2`** on the account before the first apply. Also confirm that RDS supports backup replication from Mumbai to Hyderabad: `aws rds describe-source-regions --region ap-south-2`.
4. **Create the application role and populate `DATABASE_URL`.** This step has no ready path yet: the database admits only the API tasks, ECS Exec is off and there is no bastion (docs/OPEN_QUESTIONS.md, 2026-12-21, staging bootstrap). Once AV picks one, connect once with the RDS-managed master secret (`db_master_user_secret_arn`) and create a dedicated least-privilege role that owns the `pet` schema objects. Put its URL in the secret named by `database_url_secret_arn`. Do not use the master user: its secret rotates, and a copied password goes stale. Use `sslmode=verify-full` with the RDS CA bundle once the image ships it; until then `sslmode=require` encrypts but does not verify the server certificate (see docs/OPEN_QUESTIONS.md, 2026-12-21).
5. **Build the image, run migrations, then start the API.** Push an image holding both `pet-api` and `pet-db-migrate` to the ECR repository (there is no Dockerfile yet; see docs/OPEN_QUESTIONS.md). Run the one-off migration task: `aws ecs run-task --cluster <ecs_cluster_name> --task-definition <migrate_task_definition> --launch-type FARGATE --network-configuration 'awsvpcConfiguration={subnets=[<private_subnet_ids>],securityGroups=[<ecs_security_group_id>],assignPublicIp=DISABLED}'`, and wait for it to exit 0. Only then set `desired_count` to 1 or more. The default is 0, so the service does not crash-loop before the secret and schema exist. Run the migration task again before deploying any image that adds a migration.
6. **Front the ALB with CloudFront.** The ALB accepts traffic only from CloudFront origin-facing ranges, so it is unreachable until a distribution points at it. AV adds the distribution, domain and DNS once DNS exists. CloudFront is not created in M2.

## Data retention

| Data | Where | How long |
| --- | --- | --- |
| Postgres automated backups | `ap-south-1` | `db_backup_retention_days` (default 7) |
| Backup copy | `ap-south-2`, encrypted with a key in `ap-south-2` | Same `db_backup_retention_days` |
| Final snapshot on destroy | `ap-south-1` | Kept until AV deletes it |
| Media objects after deletion | S3 noncurrent versions | Removed about `media_noncurrent_retention_days` (default 7) + 1 days after the delete, up to 2 days more; leftover delete markers are then cleaned up |
| API logs | CloudWatch, `ap-south-1` | `log_retention_days` (default 30) |

When an account is deleted, its media is fully gone from S3 about `media_noncurrent_retention_days` + 1 days after the delete call (S3 lifecycle rounds expiry up to the next midnight UTC and runs asynchronously, so allow up to 2 extra days). Its rows leave the live database at once, and leave backups when the backup window (`db_backup_retention_days`) rolls past. The privacy policy (AV and the lawyer, CLAUDE.md s10) should state both windows.

## What lands later

| Item | Milestone |
| --- | --- |
| SQS queues for art jobs, plus the matching VPC endpoint | M3 |
| WAF on CloudFront with rate-based rules for sign-in, sign-up and consent requests; a secret origin header so the ALB only answers AV's distribution | M3 (with CloudFront) |
| CloudFront distribution, signed URLs for pet photos and art (QC brief s4), origin access control for the media bucket | M3 |
| ElastiCache (Valkey) for presence and live sync | M5 |
| NAT or tightly scoped egress for FCM, APNs and Windows push | M5 |
| Razorpay and store webhooks (egress and secrets) | M8 |
| Production environment and second region | AV, after M10 / global launch |

## Files not committed

`infra/.gitignore` keeps out `.terraform/`, `.terraform.lock.hcl`, state files, plans, `*.tfvars` and backend config files.
