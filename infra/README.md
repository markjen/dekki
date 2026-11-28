# Cloud infrastructure as code

Every Google Cloud resource for Dekki is defined in versioned Terraform before it is provisioned or changed. Every environment has a reviewed plan and an attributable apply. This directory documents the delivery contract for the first cloud slice.

| Scope | Terraform ownership |
| --- | --- |
| Bootstrap | Project and billing linkage where supported, API enablement, remote state bucket, state IAM, Workload Identity Federation and GitHub deploy identities. |
| Application | Artifact Registry, Cloud Run services and identities, Firestore database and indexes, Identity Platform configuration and authorized domains. |
| Data and security | Audit and archive buckets, KMS where required, Secret Manager containers and access, service IAM, and retention rules. Keep secret values out of Git, plan output and Terraform state wherever the provider supports separate value delivery. |
| Operations | Alerts, dashboards, budgets, log sinks, timer queues, DNS and network resources when introduced. |

Separate bootstrap and per-environment Terraform roots. Pin Terraform and provider versions and commit provider lockfiles. Bootstrap by applying a checked-in root with an authorized operator and migrate the initial state to the versioned, locked GCS state backend. Document approved actions whose APIs cannot be automated alongside the code. Record their inputs and operator and import any supported resource into state. Use separate state and narrow identities for staging and production.

Run format, validate and plan checks on GitHub-hosted runners. Use Workload Identity Federation for short-lived Google credentials with repository, ref and environment conditions. Untrusted PR workflows run without cloud credentials. Use a reviewed, permissioned workflow for credentialed plans and keep sensitive plan artifacts restricted. Apply from a protected environment after review against the expected commit, and run drift detection through the same Terraform roots. Fix drift in code and reconcile through the pipeline. Emergency recovery changes still need a matching IaC update and reconciliation.

See [architecture](../docs/architecture.md) for the service choices and rollout order.
