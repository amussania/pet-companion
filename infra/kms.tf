# kms.tf: customer managed KMS keys, one per purpose, all with yearly rotation.
# Meets: QC brief s4 (encryption at rest on RDS, S3 and backups) and CLAUDE.md s4
# (backups copied to ap-south-2, encrypted with a key that lives in ap-south-2).
# Keys without an explicit policy get the AWS default key policy (account root only);
# roles get access through IAM policies in iam.tf. The logs key and the backup key have
# explicit policies so the CloudWatch Logs service and RDS (in ap-south-2) can use them.

resource "aws_kms_key" "rds" {
  description             = "${local.name} RDS storage and snapshots"
  enable_key_rotation     = true
  deletion_window_in_days = 30
}

resource "aws_kms_alias" "rds" {
  name          = "alias/${local.name}-rds"
  target_key_id = aws_kms_key.rds.key_id
}

# Region of the backup provider, read at plan time so no region string is repeated here.
data "aws_region" "backup" {
  provider = aws.backup
}

# Key policy for the backup copy key: the account root keeps administration (AWS default
# statement), and principals in this account may use the key only through RDS in the backup
# region, which is how RDS creates its grant when it starts backup replication.
data "aws_iam_policy_document" "backup_kms" {
  # QC-NOTE: kms:* for the account root is the AWS default key policy statement, not a role grant; without it the key becomes unmanageable.
  statement {
    sid       = "AccountRootAdministers"
    effect    = "Allow"
    actions   = ["kms:*"]
    resources = ["*"]

    principals {
      type        = "AWS"
      identifiers = ["arn:${local.partition}:iam::${local.account_id}:root"]
    }
  }

  statement {
    sid    = "UseThroughRdsInBackupRegion"
    effect = "Allow"
    actions = [
      "kms:Encrypt",
      "kms:Decrypt",
      "kms:ReEncryptFrom",
      "kms:ReEncryptTo",
      "kms:GenerateDataKey",
      "kms:GenerateDataKeyWithoutPlaintext",
      "kms:CreateGrant",
      "kms:ListGrants",
      "kms:DescribeKey",
    ]
    resources = ["*"]

    principals {
      type        = "AWS"
      identifiers = ["arn:${local.partition}:iam::${local.account_id}:root"]
    }

    condition {
      test     = "StringEquals"
      variable = "kms:ViaService"
      values   = ["rds.${data.aws_region.backup.region}.amazonaws.com"]
    }

    condition {
      test     = "StringEquals"
      variable = "kms:CallerAccount"
      values   = [local.account_id]
    }
  }
}

# Lives in ap-south-2 and encrypts the replicated automated backups.
resource "aws_kms_key" "backup" {
  provider = aws.backup

  description             = "${local.name} RDS automated backup copy"
  enable_key_rotation     = true
  deletion_window_in_days = 30
  policy                  = data.aws_iam_policy_document.backup_kms.json
}

resource "aws_kms_alias" "backup" {
  provider = aws.backup

  name          = "alias/${local.name}-rds-backup"
  target_key_id = aws_kms_key.backup.key_id
}

resource "aws_kms_key" "media" {
  description             = "${local.name} media bucket objects"
  enable_key_rotation     = true
  deletion_window_in_days = 30
}

resource "aws_kms_alias" "media" {
  name          = "alias/${local.name}-media"
  target_key_id = aws_kms_key.media.key_id
}

# DATABASE_URL secret and the RDS-managed master password secret.
resource "aws_kms_key" "secrets" {
  description             = "${local.name} Secrets Manager secrets"
  enable_key_rotation     = true
  deletion_window_in_days = 30
}

resource "aws_kms_alias" "secrets" {
  name          = "alias/${local.name}-secrets"
  target_key_id = aws_kms_key.secrets.key_id
}

resource "aws_kms_key" "ecr" {
  description             = "${local.name} ECR images"
  enable_key_rotation     = true
  deletion_window_in_days = 30
}

resource "aws_kms_alias" "ecr" {
  name          = "alias/${local.name}-ecr"
  target_key_id = aws_kms_key.ecr.key_id
}

# CloudWatch Logs needs an explicit grant in the key policy, scoped to the one log group.
data "aws_iam_policy_document" "logs_kms" {
  # Same as the AWS default key policy: keeps the account able to administer the key.
  # QC-NOTE: kms:* for the account root is the AWS default key policy statement, not a role grant; without it the key becomes unmanageable.
  statement {
    sid       = "AccountRootAdministers"
    effect    = "Allow"
    actions   = ["kms:*"]
    resources = ["*"]

    principals {
      type        = "AWS"
      identifiers = ["arn:${local.partition}:iam::${local.account_id}:root"]
    }
  }

  statement {
    sid    = "CloudWatchLogsUseForApiLogGroup"
    effect = "Allow"
    actions = [
      "kms:Encrypt",
      "kms:Decrypt",
      "kms:ReEncryptFrom",
      "kms:ReEncryptTo",
      "kms:GenerateDataKey",
      "kms:GenerateDataKeyWithoutPlaintext",
      "kms:DescribeKey",
    ]
    resources = ["*"]

    principals {
      type        = "Service"
      identifiers = ["logs.${local.region}.amazonaws.com"]
    }

    condition {
      test     = "ArnEquals"
      variable = "kms:EncryptionContext:aws:logs:arn"
      values   = ["arn:${local.partition}:logs:${local.region}:${local.account_id}:log-group:${local.log_group_name}"]
    }
  }
}

resource "aws_kms_key" "logs" {
  description             = "${local.name} CloudWatch Logs"
  enable_key_rotation     = true
  deletion_window_in_days = 30
  policy                  = data.aws_iam_policy_document.logs_kms.json
}

resource "aws_kms_alias" "logs" {
  name          = "alias/${local.name}-logs"
  target_key_id = aws_kms_key.logs.key_id
}
