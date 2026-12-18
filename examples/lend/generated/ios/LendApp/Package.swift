// swift-tools-version: 6.0
import PackageDescription

// lend.app: Lend
let package = Package(
  name: "LendApp",
  platforms: [.iOS("17.0")],
  products: [
    .library(name: "LendApp", targets: ["LendApp"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
    .package(path: "../LendLoans"),
    .package(path: "../LendFriends"),
    .package(path: "../LendLoanStore"),
    .package(path: "../LendReminders"),
    .package(path: "../LendContacts"),
    .package(path: "../LendClock"),
    .package(path: "../../../native/ios/SystemClock"),
    .package(path: "../../../native/ios/DeviceContacts"),
    .package(path: "../../../native/ios/Reminders"),
    .package(path: "../../../native/ios/LoanStore"),
  ],
  targets: [
    .target(
      name: "LendApp",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendLoans", package: "LendLoans"),
        .product(name: "LendFriends", package: "LendFriends"),
        .product(name: "LendLoanStore", package: "LendLoanStore"),
        .product(name: "LendReminders", package: "LendReminders"),
        .product(name: "LendContacts", package: "LendContacts"),
        .product(name: "LendClock", package: "LendClock"),
        .product(name: "SystemClock", package: "SystemClock"),
        .product(name: "DeviceContacts", package: "DeviceContacts"),
        .product(name: "Reminders", package: "Reminders"),
        .product(name: "LoanStore", package: "LoanStore"),
      ]
    ),
    .testTarget(
      name: "LendAppTests",
      dependencies: [
        "LendApp",
        .product(name: "AppTesting", package: "AppRuntime"),
        .product(name: "LendLoanStoreTesting", package: "LendLoanStore"),
        .product(name: "LendRemindersTesting", package: "LendReminders"),
        .product(name: "LendContactsTesting", package: "LendContacts"),
        .product(name: "LendClockTesting", package: "LendClock"),
      ],
      resources: [.copy("loans.vectors.json"), .copy("friends.vectors.json")]
    ),
  ]
)
