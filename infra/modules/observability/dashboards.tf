# Operations dashboard (#101): traffic, latency, errors, Firestore
# usage and the counters the cost metrics divide by. Dollars per 1,000
# hands and cost per idle table-hour are computed from these series —
# the formulas live in the dashboard's text tile and in
# docs/architecture.md; no cost figure here is a measured number until
# staging has produced one (see the PLACEHOLDER notes).

locals {
  dashboard_title = "Dekki ${var.env} — operations"

  run_filter              = "metric.type=\"run.googleapis.com/request_count\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
  run_latency_filter      = "metric.type=\"run.googleapis.com/request_latencies\" resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
  firestore_reads_filter  = "metric.type=\"firestore.googleapis.com/document/read_count\" resource.type=\"firestore_database\" resource.label.\"database_id\"=\"${var.firestore_database}\""
  firestore_writes_filter = "metric.type=\"firestore.googleapis.com/document/write_count\" resource.type=\"firestore_database\" resource.label.\"database_id\"=\"${var.firestore_database}\""
  log_filter              = "resource.type=\"cloud_run_revision\" resource.label.\"service_name\"=\"${var.service_name}\""
}

resource "google_monitoring_dashboard" "dekki" {
  project = var.project_id

  dashboard_json = jsonencode({
    displayName = local.dashboard_title
    mosaicLayout = {
      columns = 12
      tiles = [
        {
          xPos   = 0
          yPos   = 0
          width  = 12
          height = 2
          widget = {
            title = "Cost metrics — how to read this dashboard"
            text = {
              format  = "MARKDOWN"
              content = <<-EOT
                **Dollars per 1,000 hands** = (Firestore + Cloud Run + egress cost over the period) / (hands started / 1,000). Hands started is the `logging.googleapis.com/user/dekki_hands_started` series below; the spend side comes from the billing budget and the Cloud Billing reports until a cost-export query exists.

                **Cost per idle table-hour** = Cloud Run cost while instances are up with no hand in progress, divided by idle table-hours. The denominator comes from the table-liveness series below: the service emits one `table_liveness` line per authorized member view with the phase at view time, and clients poll the view while a table is live, so idle table-hours ≈ idle liveness lines / (polls per hour per watching client × watching clients per table). For an exact distinct-table count, query the logs on the hashed `table` field.

                **PLACEHOLDER:** no cost figure on this dashboard is measured yet. Fill the denominators from staging traffic first (see docs/architecture.md cost metrics); do not quote a dollars-per-hand number until then.
              EOT
            }
          }
        },
        {
          xPos   = 0
          yPos   = 2
          width  = 6
          height = 4
          widget = {
            title = "RPC rate and errors"
            xyChart = {
              dataSets = [
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = local.run_filter
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "requests/s"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_rpc_errors\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "errors/s"
                },
              ]
              yAxis = {
                label = "per second"
                scale = "LINEAR"
              }
            }
          }
        },
        {
          xPos   = 6
          yPos   = 2
          width  = 6
          height = 4
          widget = {
            title = "Latency p95 — Cloud Run, RPC log, store commit and active-wait poll"
            xyChart = {
              dataSets = [
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = local.run_latency_filter
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_PERCENTILE_95"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "Cloud Run request p95"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_rpc_latency_ms\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_PERCENTILE_95"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "RPC log p95"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_commit_latency_ms\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_PERCENTILE_95"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "Store commit p95"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_poll_latency_ms\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_PERCENTILE_95"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "Active-wait poll (GetSession) p95"
                },
              ]
              yAxis = {
                label = "ms"
                scale = "LINEAR"
              }
            }
          }
        },
        {
          xPos   = 0
          yPos   = 6
          width  = 6
          height = 4
          widget = {
            title = "Firestore reads and writes"
            xyChart = {
              dataSets = [
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = local.firestore_reads_filter
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "reads/s"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = local.firestore_writes_filter
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "writes/s"
                },
              ]
              yAxis = {
                label = "per second"
                scale = "LINEAR"
              }
            }
          }
        },
        {
          xPos   = 6
          yPos   = 6
          width  = 6
          height = 4
          widget = {
            title = "Hands started and invite lockouts"
            xyChart = {
              dataSets = [
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_hands_started\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "hands/s"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_invite_lockouts\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "lockouts/s"
                },
              ]
              yAxis = {
                label = "per second"
                scale = "LINEAR"
              }
            }
          }
        },
        {
          xPos   = 0
          yPos   = 10
          width  = 12
          height = 4
          widget = {
            title = "Table liveness — authorized views by phase"
            xyChart = {
              dataSets = [
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_table_liveness_idle\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "idle views/s"
                },
                {
                  timeSeriesQuery = {
                    timeSeriesFilter = {
                      filter = "metric.type=\"logging.googleapis.com/user/dekki_table_liveness_playing\" ${local.log_filter}"
                      aggregation = {
                        alignmentPeriod    = "300s"
                        perSeriesAligner   = "ALIGN_RATE"
                        crossSeriesReducer = "REDUCE_SUM"
                      }
                    }
                  }
                  plotType       = "LINE"
                  legendTemplate = "playing views/s"
                },
              ]
              yAxis = {
                label = "per second"
                scale = "LINEAR"
              }
            }
          }
        },
      ]
    }
  })
}
