output "app_ids" {
  description = "Firebase app IDs by platform. Feed these to scripts/fetch-firebase-configs.sh to generate google-services.json / GoogleService-Info.plist locally (never committed)."
  value = {
    android = google_firebase_android_app.default.app_id
    apple   = google_firebase_apple_app.default.app_id
    web     = google_firebase_web_app.default.app_id
  }
}

output "app_names" {
  description = "Fully qualified Firebase app resource names (projects/<project>/<platform>Apps/<app_id>) by platform, for Firebase Management API calls."
  value = {
    android = google_firebase_android_app.default.name
    apple   = google_firebase_apple_app.default.name
    web     = google_firebase_web_app.default.name
  }
}
