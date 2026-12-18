// swift-tools-version: 6.0
import PackageDescription

// The device implementation of lend.reminders, written by people and wired by the app.
let package = Package(
  name: "Reminders",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "Reminders", targets: ["Reminders"]),
  ],
  dependencies: [
    .package(path: "../../../generated/ios/AppRuntime"),
    .package(path: "../../../generated/ios/LendReminders"),
    .package(path: "../../../generated/ios/LendDomain"),
  ],
  targets: [
    .target(
      name: "Reminders",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendReminders", package: "LendReminders"),
        .product(name: "LendDomain", package: "LendDomain"),
      ]
    ),
  ]
)
