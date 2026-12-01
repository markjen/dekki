// swift-tools-version: 5.9
// The swift-tools-version declares the minimum version of Swift required to build this package.

import Foundation
import PackageDescription

// The Rust FFI is built into DekkiFfi.xcframework by
// scripts/build-ios-ffi.sh, next to this manifest. The plain
// `flutter-ios` CI job has no Rust toolchain, so the framework is only
// vendored when the file exists: without it the Dart side still builds
// (the iOS loader uses DynamicLibrary.process(), which resolves the
// symbols at runtime), and the mobile-native workflow builds the app
// with the framework. The manifest is evaluated fresh on each clean
// checkout; after building the framework for the first time locally,
// clean the build folder so Xcode re-resolves the package.
let manifestDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let hasFfi = FileManager.default.fileExists(
    atPath: manifestDir.appendingPathComponent("DekkiFfi.xcframework").path
)

let package = Package(
    name: "dekki_host",
    platforms: [
        .iOS("15.0")
    ],
    products: [
        .library(name: "dekki-host", targets: ["dekki_host"])
    ],
    dependencies: [
        .package(name: "FlutterFramework", path: "../FlutterFramework")
    ],
    targets: [
        .target(
            name: "dekki_host",
            dependencies: [
                .product(name: "FlutterFramework", package: "FlutterFramework"),
            ] + (hasFfi ? [.target(name: "DekkiFfi")] : []),
            resources: [
                // If your plugin requires a privacy manifest, for example if it uses any required
                // reason APIs, update the PrivacyInfo.xcprivacy file to describe your plugin's
                // privacy impact, and then uncomment these lines. For more information,
                // see https://developer.apple.com/documentation/bundleresources/privacy_manifest_files
                // .process("PrivacyInfo.xcprivacy"),

                // If you have other resources that need to be bundled with your plugin, refer to
                // the following instructions to add them:
                // https://developer.apple.com/documentation/xcode/bundling-resources-with-a-swift-package
            ]
        ),
    ] + (hasFfi ? [.binaryTarget(name: "DekkiFfi", path: "DekkiFfi.xcframework")] : [])
)
