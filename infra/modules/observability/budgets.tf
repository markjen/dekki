# Billing budget (#101): one per project, with 50/90/100% thresholds
# on current spend. The amount is a placeholder (see the variable):
# replace it with a staging-measured figure before treating the budget
# as a real guardrail. Notifications go to the alert email channel when
# one is configured; the default IAM recipients stay enabled either way.

resource "google_billing_budget" "dekki" {
  billing_account = var.billing_account_id
  display_name    = "Dekki ${var.env}"

  budget_filter {
    projects = ["projects/${var.project_id}"]
  }

  amount {
    specified_amount {
      currency_code = "USD"
      units         = tostring(var.monthly_budget_usd)
    }
  }

  threshold_rules {
    threshold_percent = 0.5
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 0.9
    spend_basis       = "CURRENT_SPEND"
  }

  threshold_rules {
    threshold_percent = 1
    spend_basis       = "CURRENT_SPEND"
  }

  all_updates_rule {
    monitoring_notification_channels = local.notification_channels
    disable_default_iam_recipients   = false
  }
}
