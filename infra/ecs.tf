# ecs.tf: Fargate cluster, task definition and service for pet-api, in private subnets.
# Meets: CLAUDE.md s4 (ECS Fargate in ap-south-1), CLAUDE.md s6 (secrets from Secrets Manager),
# CLAUDE.md s11 (MINOR_SIGNUPS is AV's decision, no default) and QC brief s4 (no open egress).

resource "aws_ecs_cluster" "main" {
  name = "${local.name}-cluster"

  setting {
    name  = "containerInsights"
    value = "enabled"
  }
}

# ---- task security group ----------------------------------------------------
# Standalone rules only (the ALB and ECS groups reference each other). No inline rules here.

resource "aws_security_group" "ecs" {
  name        = "${local.name}-ecs"
  description = "pet-api tasks: HTTP from the ALB, egress to RDS, endpoints and S3 only"
  vpc_id      = aws_vpc.main.id

  tags = {
    Name = "${local.name}-ecs"
  }
}

resource "aws_vpc_security_group_ingress_rule" "ecs_from_alb" {
  security_group_id            = aws_security_group.ecs.id
  description                  = "API port from the load balancer"
  referenced_security_group_id = aws_security_group.alb.id
  ip_protocol                  = "tcp"
  from_port                    = local.container_port
  to_port                      = local.container_port
}

resource "aws_vpc_security_group_egress_rule" "ecs_https_to_endpoints" {
  security_group_id            = aws_security_group.ecs.id
  description                  = "HTTPS to the interface endpoints only"
  referenced_security_group_id = aws_security_group.endpoints.id
  ip_protocol                  = "tcp"
  from_port                    = 443
  to_port                      = 443
}

resource "aws_vpc_security_group_egress_rule" "ecs_postgres_to_rds" {
  security_group_id            = aws_security_group.ecs.id
  description                  = "Postgres to the RDS instance only"
  referenced_security_group_id = aws_security_group.rds.id
  ip_protocol                  = "tcp"
  from_port                    = 5432
  to_port                      = 5432
}

resource "aws_vpc_security_group_egress_rule" "ecs_https_to_s3" {
  security_group_id = aws_security_group.ecs.id
  description       = "HTTPS to S3 through the gateway endpoint"
  prefix_list_id    = aws_vpc_endpoint.s3.prefix_list_id
  ip_protocol       = "tcp"
  from_port         = 443
  to_port           = 443
}

# ---- task definition ----------------------------------------------------------

resource "aws_ecs_task_definition" "api" {
  family                   = "${local.name}-api"
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = tostring(var.task_cpu)
  memory                   = tostring(var.task_memory)
  execution_role_arn       = aws_iam_role.execution.arn
  task_role_arn            = aws_iam_role.task.arn

  runtime_platform {
    operating_system_family = "LINUX"
    cpu_architecture        = var.cpu_architecture
  }

  # QC-NOTE: root filesystem is read-only and there is no writable volume; if pet-api needs a temp directory, add an ephemeral volume mounted at /tmp.
  container_definitions = jsonencode([
    {
      name                   = local.container_name
      image                  = var.api_image
      essential              = true
      user                   = var.container_user
      readonlyRootFilesystem = true

      linuxParameters = {
        capabilities = {
          drop = ["ALL"]
        }
      }

      portMappings = [
        {
          containerPort = local.container_port
          protocol      = "tcp"
        }
      ]

      environment = [
        { name = "BIND_ADDR", value = "0.0.0.0:${local.container_port}" },
        { name = "SESSION_TTL_HOURS", value = tostring(var.session_ttl_hours) },
        { name = "CONSENT_REQUEST_TTL_HOURS", value = tostring(var.consent_request_ttl_hours) },
        { name = "MINOR_SIGNUPS", value = var.minor_signups },
        { name = "DB_MAX_CONNECTIONS", value = tostring(var.db_max_connections) },
        { name = "MAX_FAILED_LOGINS", value = tostring(var.max_failed_logins) },
        { name = "LOGIN_LOCKOUT_MINUTES", value = tostring(var.login_lockout_minutes) },
        { name = "PASSWORD_CHECK_CONCURRENCY", value = tostring(var.password_check_concurrency) },
        { name = "PASSWORD_CHECK_WAIT_MS", value = tostring(var.password_check_wait_ms) },
        # QC-NOTE: not read yet; the pet studio's S3 adapter reads it when it lands (M3 ships the
        # MediaStore trait with a fail-closed production stand-in, no AWS calls).
        { name = "MEDIA_BUCKET", value = aws_s3_bucket.media.bucket },
      ]

      # Value injected by ECS at start from Secrets Manager; never in Terraform or the image.
      # QC-NOTE (M3): pet-api refuses to start without GEMINI_API_KEY. The tasks have no NAT
      # gateway, so the generator cannot reach Google from staging yet; no job reaches it until
      # the SQS adapter exists (docs/OPEN_QUESTIONS.md 2026-12-22, egress to the Gemini API).
      secrets = [
        { name = "DATABASE_URL", valueFrom = aws_secretsmanager_secret.database_url.arn },
        { name = "GEMINI_API_KEY", valueFrom = aws_secretsmanager_secret.gemini_api_key.arn },
      ]

      logConfiguration = {
        logDriver = "awslogs"
        options = {
          "awslogs-group"         = aws_cloudwatch_log_group.api.name
          "awslogs-region"        = local.region
          "awslogs-stream-prefix" = "api"
        }
      }
    }
  ])
}

# ---- migration task -------------------------------------------------------------
# One-off task that applies the forward-only migrations (pet-db-migrate) with the same image,
# network and secret as the API. AV runs it with `aws ecs run-task` before raising
# desired_count and after every image that adds a migration (infra/README.md, step 5).
# QC-NOTE: assumes the image puts pet-db-migrate on PATH next to pet-api; there is no Dockerfile
# yet (docs/OPEN_QUESTIONS.md, 2026-12-21).

resource "aws_ecs_task_definition" "migrate" {
  family                   = "${local.name}-migrate"
  requires_compatibilities = ["FARGATE"]
  network_mode             = "awsvpc"
  cpu                      = "256"
  memory                   = "512"
  execution_role_arn       = aws_iam_role.execution.arn
  # No task role: a migration calls no AWS API.

  runtime_platform {
    operating_system_family = "LINUX"
    cpu_architecture        = var.cpu_architecture
  }

  container_definitions = jsonencode([
    {
      name                   = "migrate"
      image                  = var.api_image
      essential              = true
      user                   = var.container_user
      readonlyRootFilesystem = true
      command                = ["pet-db-migrate"]

      linuxParameters = {
        capabilities = {
          drop = ["ALL"]
        }
      }

      secrets = [
        { name = "DATABASE_URL", valueFrom = aws_secretsmanager_secret.database_url.arn },
      ]

      logConfiguration = {
        logDriver = "awslogs"
        options = {
          "awslogs-group"         = aws_cloudwatch_log_group.api.name
          "awslogs-region"        = local.region
          "awslogs-stream-prefix" = "migrate"
        }
      }
    }
  ])
}

# ---- service ------------------------------------------------------------------

resource "aws_ecs_service" "api" {
  name            = "${local.name}-api"
  cluster         = aws_ecs_cluster.main.id
  task_definition = aws_ecs_task_definition.api.arn
  desired_count   = var.desired_count
  launch_type     = "FARGATE"

  enable_execute_command            = false
  health_check_grace_period_seconds = 30
  propagate_tags                    = "SERVICE"

  network_configuration {
    subnets          = aws_subnet.private[*].id
    security_groups  = [aws_security_group.ecs.id]
    assign_public_ip = false
  }

  load_balancer {
    target_group_arn = aws_lb_target_group.api.arn
    container_name   = local.container_name
    container_port   = local.container_port
  }

  deployment_circuit_breaker {
    enable   = true
    rollback = true
  }

  # Tasks need the endpoints to pull the image and fetch the secret.
  depends_on = [
    aws_lb_listener.https,
    aws_vpc_endpoint.interface,
    aws_vpc_endpoint.s3,
    aws_iam_role_policy.execution,
  ]
}
