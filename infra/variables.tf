# variables.tf: every input to the M2 staging stack.
# Meets: CLAUDE.md s9/s10 (AV owns domains, AWS account and decisions such as minor sign-ups),
# CLAUDE.md s11 (open decisions are required inputs, not guesses) and QC brief s4.

# ---- naming and tags --------------------------------------------------------

# Length limits keep "<project>-<environment>-api" within the 32-character ALB and target group name limit.
variable "project" {
  description = "Project slug used in resource names and the project tag."
  type        = string
  default     = "pet-companion"

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{1,13}$", var.project))
    error_message = "project must be 2 to 14 lowercase letters, digits or hyphens, starting with a letter."
  }
}

variable "environment" {
  description = "Environment name used in resource names and the environment tag. Staging only for Claude Code (CLAUDE.md s9)."
  type        = string
  default     = "staging"

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{1,9}$", var.environment))
    error_message = "environment must be 2 to 10 lowercase letters, digits or hyphens, starting with a letter."
  }
}

# ---- network ---------------------------------------------------------------

variable "vpc_cidr" {
  description = "Private address range for the VPC."
  type        = string
  default     = "10.40.0.0/16"

  validation {
    condition     = can(cidrhost(var.vpc_cidr, 0)) && tonumber(split("/", var.vpc_cidr)[1]) <= 20
    error_message = "vpc_cidr must be a valid IPv4 CIDR of /20 or larger."
  }
}

variable "az_count" {
  description = "How many ap-south-1 availability zones get a private and a public subnet."
  type        = number
  # QC-NOTE: default 2 keeps staging interface-endpoint cost down; ap-south-1 has 3 AZs, set 3 for production-like HA.
  default = 2

  validation {
    condition     = var.az_count >= 2 && var.az_count <= 3
    error_message = "az_count must be 2 or 3 (RDS subnet groups need at least two AZs)."
  }
}

# ---- load balancer ---------------------------------------------------------

variable "certificate_arn" {
  description = "ARN of an ACM certificate in ap-south-1 for the HTTPS listener. Supplied by AV (domains belong to AV)."
  type        = string

  validation {
    condition     = can(regex("^arn:aws[a-z-]*:acm:ap-south-1:[0-9]{12}:certificate/.+$", var.certificate_arn))
    error_message = "certificate_arn must be an ACM certificate ARN in ap-south-1."
  }
}

variable "alb_deletion_protection" {
  description = "Turn on deletion protection for the load balancer."
  type        = bool
  default     = true
}

# ---- container and service -------------------------------------------------

variable "api_image" {
  description = "Full image reference for pet-api, pinned by an immutable tag or a sha256 digest. No default and no latest tag."
  type        = string

  validation {
    condition     = can(regex("^[^\\s]+(:[A-Za-z0-9_.-]+|@sha256:[a-f0-9]{64})$", var.api_image)) && !endswith(lower(var.api_image), ":latest")
    error_message = "api_image must carry an explicit tag or sha256 digest, and the tag must not be latest."
  }
}

variable "cpu_architecture" {
  description = "Fargate CPU architecture for the task; must match the image build."
  type        = string
  default     = "X86_64"

  validation {
    condition     = contains(["X86_64", "ARM64"], var.cpu_architecture)
    error_message = "cpu_architecture must be X86_64 or ARM64."
  }
}

variable "container_user" {
  description = "Non-root uid:gid the container runs as."
  type        = string
  # QC-NOTE: no backend Dockerfile exists yet; 10001:10001 must match the user created in the pet-api image.
  default = "10001:10001"

  validation {
    condition     = can(regex("^[1-9][0-9]*:[1-9][0-9]*$", var.container_user))
    error_message = "container_user must be a non-root numeric uid:gid (neither can be 0)."
  }
}

variable "task_cpu" {
  description = "Fargate task CPU units."
  type        = number
  default     = 256
}

variable "task_memory" {
  description = "Fargate task memory in MiB."
  type        = number
  default     = 512
}

variable "desired_count" {
  description = "Number of running API tasks. Keep 0 until AV has populated the DATABASE_URL secret."
  type        = number
  # QC-NOTE: default 0 so the service does not crash-loop before AV populates DATABASE_URL; set 1 or more afterwards.
  default = 0

  validation {
    condition     = var.desired_count >= 0 && var.desired_count <= 10
    error_message = "desired_count must be between 0 and 10."
  }
}

variable "session_ttl_hours" {
  description = "SESSION_TTL_HOURS passed to the API."
  type        = number
  # QC-NOTE: 720 (30 days) matches the api default (backend/crates/api/src/config.rs); a builder default, not an AV decision.
  default = 720

  validation {
    condition     = var.session_ttl_hours >= 1 && var.session_ttl_hours <= 8784 && floor(var.session_ttl_hours) == var.session_ttl_hours
    error_message = "session_ttl_hours must be a whole number from 1 to 8784."
  }
}

variable "consent_request_ttl_hours" {
  description = "CONSENT_REQUEST_TTL_HOURS passed to the API (parental consent request lifetime, rule 11)."
  type        = number
  # QC-NOTE: 72 hours matches the api default; a builder default, not an AV decision.
  default = 72

  validation {
    condition     = var.consent_request_ttl_hours >= 1 && var.consent_request_ttl_hours <= 8784 && floor(var.consent_request_ttl_hours) == var.consent_request_ttl_hours
    error_message = "consent_request_ttl_hours must be a whole number from 1 to 8784."
  }
}

variable "db_max_connections" {
  description = "DB_MAX_CONNECTIONS passed to the API (Postgres pool size per task)."
  type        = number
  default     = 10

  validation {
    condition     = var.db_max_connections >= 1 && var.db_max_connections <= 1000 && floor(var.db_max_connections) == var.db_max_connections
    error_message = "db_max_connections must be a whole number from 1 to 1000."
  }
}

variable "max_failed_logins" {
  description = "MAX_FAILED_LOGINS passed to the API: wrong passwords in a row before a short lock."
  type        = number
  default     = 10

  validation {
    condition     = var.max_failed_logins >= 1 && var.max_failed_logins <= 1000 && floor(var.max_failed_logins) == var.max_failed_logins
    error_message = "max_failed_logins must be a whole number from 1 to 1000."
  }
}

variable "login_lockout_minutes" {
  description = "LOGIN_LOCKOUT_MINUTES passed to the API: how long that lock lasts."
  type        = number
  default     = 15

  validation {
    condition     = var.login_lockout_minutes >= 1 && var.login_lockout_minutes <= 1440 && floor(var.login_lockout_minutes) == var.login_lockout_minutes
    error_message = "login_lockout_minutes must be a whole number from 1 to 1440."
  }
}

variable "password_check_concurrency" {
  description = "PASSWORD_CHECK_CONCURRENCY passed to the API: Argon2id checks at once per task (about 19 MiB each). Raise with task_memory."
  type        = number
  default     = 4

  validation {
    condition     = var.password_check_concurrency >= 1 && var.password_check_concurrency <= 64 && floor(var.password_check_concurrency) == var.password_check_concurrency
    error_message = "password_check_concurrency must be a whole number from 1 to 64."
  }
}

variable "password_check_wait_ms" {
  description = "PASSWORD_CHECK_WAIT_MS passed to the API: how long a request waits for a password-check slot before a 503."
  type        = number
  default     = 3000

  validation {
    condition     = var.password_check_wait_ms >= 1 && var.password_check_wait_ms <= 60000 && floor(var.password_check_wait_ms) == var.password_check_wait_ms
    error_message = "password_check_wait_ms must be a whole number from 1 to 60000."
  }
}

variable "minor_signups" {
  description = "MINOR_SIGNUPS passed to the API: enabled or disabled. AV decides (CLAUDE.md s11); there is no default."
  type        = string

  validation {
    condition     = contains(["enabled", "disabled"], var.minor_signups)
    error_message = "minor_signups must be enabled or disabled."
  }
}

# ---- database --------------------------------------------------------------

variable "db_engine_version" {
  description = "Postgres engine version (major 16)."
  type        = string
  default     = "16"

  validation {
    condition     = can(regex("^16(\\.[0-9]+)?$", var.db_engine_version))
    error_message = "db_engine_version must be Postgres 16 (for example 16 or 16.4)."
  }
}

variable "db_instance_class" {
  description = "RDS instance class."
  type        = string
  default     = "db.t4g.micro"
}

variable "db_allocated_storage" {
  description = "Initial RDS storage in GiB."
  type        = number
  default     = 20
}

variable "db_max_allocated_storage" {
  description = "Upper bound for RDS storage autoscaling in GiB."
  type        = number
  default     = 100
}

variable "db_name" {
  description = "Initial database name."
  type        = string
  default     = "pet"
}

variable "db_master_username" {
  description = "RDS master user name. The password is generated and kept in Secrets Manager by RDS, never in code."
  type        = string
  default     = "pet_admin"
}

variable "db_multi_az" {
  description = "Run RDS in Multi-AZ. Off for staging."
  type        = bool
  default     = false
}

variable "db_backup_retention_days" {
  description = "Days RDS keeps automated backups, in ap-south-1 and in the ap-south-2 copy."
  type        = number
  default     = 7

  validation {
    condition     = var.db_backup_retention_days >= 1 && var.db_backup_retention_days <= 35
    error_message = "db_backup_retention_days must be between 1 and 35 (backup replication needs at least 1)."
  }
}

# ---- media bucket ----------------------------------------------------------

variable "media_noncurrent_retention_days" {
  description = "Days a deleted or overwritten media object version is kept before S3 removes it. An account deletion is complete in S3 about this many days plus one after the delete (lifecycle rounds up to midnight UTC and runs asynchronously; allow up to two extra days)."
  type        = number
  default     = 7

  validation {
    condition     = var.media_noncurrent_retention_days >= 1 && var.media_noncurrent_retention_days <= 30
    error_message = "media_noncurrent_retention_days must be between 1 and 30."
  }
}

# ---- logs ------------------------------------------------------------------

variable "log_retention_days" {
  description = "CloudWatch retention for API logs."
  type        = number
  default     = 30

  validation {
    condition     = contains([1, 3, 5, 7, 14, 30, 60, 90, 120, 150, 180, 365, 400, 545, 731, 1096, 1827, 2192, 2557, 2922, 3288, 3653], var.log_retention_days)
    error_message = "log_retention_days must be a value CloudWatch Logs accepts (for example 7, 14, 30, 90)."
  }
}
