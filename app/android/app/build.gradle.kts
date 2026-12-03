plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    val uploadKeystore = providers.environmentVariable("DEKKI_ANDROID_UPLOAD_KEYSTORE").orNull
    namespace = "app.dekki.dekki"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // Placeholder Application ID until store listing (#117) confirms the final ID.
        applicationId = "app.dekki"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    flavorDimensions += "environment"
    productFlavors {
        create("dev") {
            dimension = "environment"
            applicationIdSuffix = ".dev"
            manifestPlaceholders["appName"] = "Dekki Dev"
        }
        create("staging") {
            dimension = "environment"
            applicationIdSuffix = ".staging"
            manifestPlaceholders["appName"] = "Dekki Staging"
        }
        create("prod") {
            dimension = "environment"
            manifestPlaceholders["appName"] = "Dekki"
        }
    }

    signingConfigs {
        if (uploadKeystore != null) {
            create("upload") {
                storeFile = file(uploadKeystore)
                storePassword = providers.environmentVariable("DEKKI_ANDROID_UPLOAD_STORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("DEKKI_ANDROID_UPLOAD_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("DEKKI_ANDROID_UPLOAD_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        release {
            // Local release-mode runs can use debug signing. The store workflow
            // supplies an upload keystore and checks the resulting signature.
            signingConfig = signingConfigs.getByName(if (uploadKeystore != null) "upload" else "debug")
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}
