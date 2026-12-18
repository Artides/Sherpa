// swift-tools-version: 6.0
import PackageDescription

// lend.reminders: Reminders
let package = Package(
  name: "LendReminders",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LendReminders", targets: ["LendReminders"]),
    .library(name: "LendRemindersTesting", targets: ["LendRemindersTesting"]),
    .library(name: "LendRemindersContract", targets: ["LendRemindersContract"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
    .package(path: "../LendDomain"),
  ],
  targets: [
    .target(
      name: "LendReminders",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendDomain", package: "LendDomain"),
      ]
    ),
    .target(
      name: "LendRemindersTesting",
      dependencies: ["LendReminders", .product(name: "AppTesting", package: "AppRuntime")]
    ),
    .target(
      name: "LendRemindersContract",
      dependencies: ["LendReminders", .product(name: "AppTesting", package: "AppRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
