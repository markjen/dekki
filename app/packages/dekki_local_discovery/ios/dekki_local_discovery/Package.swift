// swift-tools-version: 5.9

import PackageDescription

let package = Package(
    name: "dekki_local_discovery",
    platforms: [
        .iOS("15.0")
    ],
    products: [
        .library(name: "dekki-local-discovery", targets: ["dekki_local_discovery"])
    ],
    dependencies: [
        .package(name: "FlutterFramework", path: "../FlutterFramework")
    ],
    targets: [
        .target(
            name: "dekki_local_discovery",
            dependencies: [
                .product(name: "FlutterFramework", package: "FlutterFramework")
            ]
        )
    ]
)
