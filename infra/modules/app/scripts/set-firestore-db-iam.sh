#!/usr/bin/env bash
# Idempotently grant a role on a Firestore database's IAM policy.
#
# Usage: set-firestore-db-iam.sh PROJECT DATABASE ROLE MEMBER
#
# Why a script and not a Terraform resource: the google provider
# (8.12.0) has no google_firestore_database_iam_* resource, so there
# is no declarative way to set IAM on a Firestore database. The grant
# must still be database-scoped, not project-wide: a
# google_project_iam_member for roles/datastore.user would need the
# apply identity's conditional projectIamAdmin, whose condition only
# allows the three write-only telemetry roles — so it cannot grant
# datastore.user. The apply identity DOES hold roles/datastore.owner,
# which includes datastore.databases.setIamPolicy, so this script
# makes the database-level grant under the apply identity's own
# least-privilege permission. Replace with the native Terraform
# resource if the provider adds one.
#
# The script is idempotent (no-op when the binding already exists)
# and preserves the policy etag. It needs gcloud on PATH for the
# access token unless GOOGLE_OAUTH_ACCESS_TOKEN is set (operator
# applies set it; the #93 apply workflow needs setup-gcloud).
set -euo pipefail

PROJECT="$1"
DATABASE="$2"
ROLE="$3"
MEMBER="$4"

TOKEN="${GOOGLE_OAUTH_ACCESS_TOKEN:-$(gcloud auth print-access-token)}"
BASE="https://firestore.googleapis.com/v1/projects/${PROJECT}/databases/${DATABASE}"

POLICY="$(curl -fsS -H "Authorization: Bearer ${TOKEN}" "${BASE}:getIamPolicy")"

if python3 -c 'import json,sys; p=json.load(sys.stdin); sys.exit(0 if any(b.get("role")==sys.argv[1] and sys.argv[2] in b.get("members",[]) for b in p.get("bindings",[])) else 1)' "$ROLE" "$MEMBER" <<<"$POLICY"; then
  echo "Binding ${MEMBER} -> ${ROLE} already present on ${PROJECT}/${DATABASE}; nothing to do."
  exit 0
fi

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT
python3 - "$POLICY" "$ROLE" "$MEMBER" >"$TMP" <<'PYEOF'
import json, sys
policy, role, member = json.loads(sys.argv[1]), sys.argv[2], sys.argv[3]
bindings = policy.get("bindings", [])
for binding in bindings:
    if binding.get("role") == role:
        if member not in binding.get("members", []):
            binding.setdefault("members", []).append(member)
        break
else:
    bindings.append({"role": role, "members": [member]})
policy["bindings"] = bindings
print(json.dumps({"policy": policy}))
PYEOF
curl -fsS -X POST -H "Authorization: Bearer ${TOKEN}" -H "Content-Type: application/json" -d @"$TMP" "${BASE}:setIamPolicy" > /dev/null
echo "Granted ${MEMBER} -> ${ROLE} on ${PROJECT}/${DATABASE}."
