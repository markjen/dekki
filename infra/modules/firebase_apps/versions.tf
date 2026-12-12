# Firebase app registrations for sign-in (#69).
#
# One instantiation per player-facing environment (staging,
# production). Registers the Android, Apple and web apps with the
# environment's Firebase project so platform sign-in can work:
# native Google sign-in needs the Android package + signing SHA-1
# registered (that is what makes Google mint the Android OAuth
# client), iOS needs the bundle ID registered, and the web app is
# the Identity Platform web client surface. The sandbox root does
# not instantiate this module: it serves no first-party app and
# stays anonymous-only.
#
# Registering an app enables no provider by itself. Google/Apple
# IdP configs live in infra/modules/app/identity.tf and stay absent
# until the operator supplies credentials; app buttons stay gated
# by dart-defines. Guest play is unaffected by this module.
#
# The google_firebase_*_app resources exist only in the google-beta
# provider. Platform config artifacts (google-services.json /
# GoogleService-Info.plist) are generated from these registrations
# by scripts/fetch-firebase-configs.sh and never committed — see
# README.md.

terraform {
  required_version = "1.9.8"

  required_providers {
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 8.0"
    }
  }
}
