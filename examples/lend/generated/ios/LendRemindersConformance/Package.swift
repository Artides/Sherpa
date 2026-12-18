// swift-tools-version: 6.0
import PackageDescription

// The contract of lend.reminders run against the module people wrote for it, native/ios/Reminders.
let package = Package(
  name: "LendRemindersConformance",
  platforms: [.iOS("17.0")],
  dependencies: [
    .package(path: "../LendReminders"),
    .package(path: "../../../native/ios/Reminders"),
  ],
  targets: [
    .testTarget(
      name: "LendRemindersConformanceTests",
      dependencies: [
        .product(name: "LendRemindersContract", package: "LendReminders"),
        .product(name: "Reminders", package: "Reminders"),
      ]
    ),
  ]
)
