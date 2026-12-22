# alb.tf: internet-facing ALB, HTTPS only, reachable only from CloudFront origin-facing ranges.
# Meets: QC brief s4 (no open 0.0.0.0/0 ingress; TLS only) and CLAUDE.md s10 (domains and
# certificates belong to AV, passed in as certificate_arn). CloudFront itself is added later.

resource "aws_security_group" "alb" {
  name        = "${local.name}-alb"
  description = "ALB: HTTPS from CloudFront origin-facing ranges, HTTP to API tasks"
  vpc_id      = aws_vpc.main.id

  tags = {
    Name = "${local.name}-alb"
  }
}

# QC-NOTE: this prefix list counts as about 55 rules against the security group rules quota (default 60), so leave headroom when adding rules here.
resource "aws_vpc_security_group_ingress_rule" "alb_https_from_cloudfront" {
  security_group_id = aws_security_group.alb.id
  description       = "HTTPS from CloudFront origin-facing ranges"
  prefix_list_id    = data.aws_ec2_managed_prefix_list.cloudfront.id
  ip_protocol       = "tcp"
  from_port         = 443
  to_port           = 443
}

resource "aws_vpc_security_group_egress_rule" "alb_to_ecs" {
  security_group_id            = aws_security_group.alb.id
  description                  = "API port to ECS tasks"
  referenced_security_group_id = aws_security_group.ecs.id
  ip_protocol                  = "tcp"
  from_port                    = local.container_port
  to_port                      = local.container_port
}

# QC-NOTE: ALB access logs are not enabled; that needs a separate log bucket with an ELB delivery policy. Decide with AV whether staging needs them.
resource "aws_lb" "api" {
  name               = "${local.name}-api"
  internal           = false
  load_balancer_type = "application"
  subnets            = aws_subnet.public[*].id
  security_groups    = [aws_security_group.alb.id]

  drop_invalid_header_fields = true
  enable_deletion_protection = var.alb_deletion_protection
}

resource "aws_lb_target_group" "api" {
  name        = "${local.name}-api"
  port        = local.container_port
  protocol    = "HTTP"
  target_type = "ip"
  vpc_id      = aws_vpc.main.id

  deregistration_delay = 30

  health_check {
    enabled             = true
    path                = "/healthz"
    port                = "traffic-port"
    protocol            = "HTTP"
    matcher             = "200"
    interval            = 15
    timeout             = 5
    healthy_threshold   = 2
    unhealthy_threshold = 3
  }
}

# HTTPS only. There is no port 80 listener at all.
resource "aws_lb_listener" "https" {
  load_balancer_arn = aws_lb.api.arn
  port              = 443
  protocol          = "HTTPS"
  ssl_policy        = "ELBSecurityPolicy-TLS13-1-2-2021-06"
  certificate_arn   = var.certificate_arn

  default_action {
    type             = "forward"
    target_group_arn = aws_lb_target_group.api.arn
  }
}

# M3: the artists' internal review routes (F-04, /internal/*) are never served through the public
# load balancer. Until AV decides how artists reach their page (a separate internal host or
# listener; docs/OPEN_QUESTIONS.md 2026-12-22), the public listener answers 404 for them.
resource "aws_lb_listener_rule" "no_internal_routes" {
  listener_arn = aws_lb_listener.https.arn
  priority     = 10

  action {
    type = "fixed-response"

    fixed_response {
      content_type = "application/json"
      message_body = "{\"error\":{\"code\":\"not_found\"}}"
      status_code  = "404"
    }
  }

  condition {
    path_pattern {
      values = ["/internal/*", "/internal"]
    }
  }
}
