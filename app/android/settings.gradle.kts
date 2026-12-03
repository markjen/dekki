pluginManagement {
    val flutterSdkPath =
        run {
            val properties = java.util.Properties()
            file("local.properties").inputStream().use { properties.load(it) }
            val flutterSdkPath = properties.getProperty("flutter.sdk")
            require(flutterSdkPath != null) { "flutter.sdk not set in local.properties" }
            flutterSdkPath
        }

    includeBuild("$flutterSdkPath/packages/flutter_tools/gradle")

    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }

    // #379: resolve the Android and Kotlin plugin ids straight to their
    // implementation modules instead of via their Gradle plugin marker
    // artifacts. A marker is a pom-only module whose jar does not exist, so
    // every build probes for it with a HEAD that 404s; Gradle caches that
    // absence for only 24h, while the CI Gradle cache snapshot is frozen
    // (an exact-key hit is never re-saved), so the entry is always expired
    // on a cache hit and the build re-HEADs the marker on every run.
    // Normally the 404 is harmless, but when the registry rate-limits the
    // HEAD (429) the build fails even though every real artifact is cached.
    // Mapping the ids to the real modules removes the marker requests
    // entirely. The pinned versions below stay in the `plugins` block; the
    // mappings only change how each id is resolved.
    resolutionStrategy {
        eachPlugin {
            if (requested.id.id == "com.android.application") {
                useModule("com.android.tools.build:gradle:${requested.version}")
            }
            if (requested.id.id == "org.jetbrains.kotlin.android") {
                useModule("org.jetbrains.kotlin:kotlin-gradle-plugin:${requested.version}")
            }
        }
    }
}

plugins {
    id("dev.flutter.flutter-plugin-loader") version "1.0.0"
    id("com.android.application") version "9.3.1" apply false
    id("org.jetbrains.kotlin.android") version "2.4.20" apply false
}

include(":app")
