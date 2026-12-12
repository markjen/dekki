#!/usr/bin/env bash
# Generate per-flavor Firebase platform configs (#69) from the
# Terraform-registered apps (infra/modules/firebase_apps).
#
# Usage: scripts/fetch-firebase-configs.sh <staging|production>
#
# Reads the app IDs from the environment root's Terraform outputs
# (so run it after an apply that created the registrations) and
# downloads google-services.json / GoogleService-Info.plist through
# the Firebase Management API into gitignored per-flavor locations.
# The artifacts identify the project/app; they are generated, never
# committed. The app does not bundle the Firebase SDK, so builds do
# not require these files — see infra/modules/firebase_apps/README.md.
#
# Requires: terraform (initialized root), gcloud authenticated with
# Firebase read access to the project, curl, python3.
set -euo pipefail

usage() {
  echo "Usage: fetch-firebase-configs.sh <staging|production>" >&2
  exit 2
}

[[ $# -eq 1 ]] || usage
env=$1
case "$env" in
  staging) flavor=staging project=dekki-staging ;;
  production) flavor=prod project=dekki-prod ;;
  *) usage ;;
esac

repo_root=$(cd "$(dirname "$0")/.." && pwd)
root="$repo_root/infra/envs/$env"

app_ids=$(terraform -chdir="$root" output -json firebase_app_ids) || {
  echo "No firebase_app_ids output for $env — has the apply that registers the apps run?" >&2
  exit 1
}
android_app_id=$(printf '%s' "$app_ids" | python3 -c 'import json,sys; print(json.load(sys.stdin)["android"])')
apple_app_id=$(printf '%s' "$app_ids" | python3 -c 'import json,sys; print(json.load(sys.stdin)["apple"])')

token=$(gcloud auth print-access-token)

fetch_config() {
  # $1 = platform segment (androidApps|iosApps), $2 = app id, $3 = destination
  local url="https://firebase.googleapis.com/v1beta1/projects/$project/$1/$2/getConfig"
  mkdir -p "$(dirname "$3")"
  # Temp file + mv: a failed fetch must not truncate a previously
  # generated config to zero bytes.
  local tmp
  tmp=$(mktemp "$(dirname "$3")/.fetch-firebase-config.XXXXXX")
  trap 'rm -f "$tmp"' RETURN
  curl -fsS -H "Authorization: Bearer $token" \
    -H "x-goog-user-project: $project" "$url" |
    python3 -c 'import base64,json,sys; sys.stdout.buffer.write(base64.b64decode(json.load(sys.stdin)["configFileContents"]))' \
    >"$tmp"
  mv "$tmp" "$3"
  trap - RETURN
  echo "wrote $3"
}

fetch_config androidApps "$android_app_id" \
  "$repo_root/app/android/app/src/$flavor/google-services.json"
fetch_config iosApps "$apple_app_id" \
  "$repo_root/app/ios/Runner/Firebase/$flavor/GoogleService-Info.plist"
