// swift-tools-version: 6.0
import PackageDescription

// The device implementation of lend.clock, written by people and wired by the app.
let package = Package(
  name: "SystemClock",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "SystemClock", targets: ["SystemClock"]),
  ],
  dependencies: [
    .package(path: "../../../generated/ios/AppRuntime"),
    .package(path: "../../../generated/ios/LendClock"),
  ],
  targets: [
    .target(
      name: "SystemClock",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendClock", package: "LendClock"),
      ]
    ),
  ]
)
