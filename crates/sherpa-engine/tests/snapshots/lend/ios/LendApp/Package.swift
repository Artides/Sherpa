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
    .package(path: "../SherpaRuntime"),
    .package(path: "../LendLoans"),
    .package(path: "../LendFriends"),
    .package(path: "../LendLoanStore"),
    .package(path: "../LendReminders"),
    .package(path: "../LendContacts"),
    .package(path: "../LendClock"),
    .package(path: "../../../native/ios/Clock"),
    .package(path: "../../../native/ios/Contacts"),
    .package(path: "../../../native/ios/Reminders"),
    .package(path: "../../../native/ios/LoanStore"),
  ],
  targets: [
    .target(
      name: "LendApp",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
        .product(name: "LendLoans", package: "LendLoans"),
        .product(name: "LendFriends", package: "LendFriends"),
        .product(name: "LendLoanStore", package: "LendLoanStore"),
        .product(name: "LendReminders", package: "LendReminders"),
        .product(name: "LendContacts", package: "LendContacts"),
        .product(name: "LendClock", package: "LendClock"),
        .product(name: "Clock", package: "Clock"),
        .product(name: "Contacts", package: "Contacts"),
        .product(name: "Reminders", package: "Reminders"),
        .product(name: "LoanStore", package: "LoanStore"),
      ]
    ),
    .testTarget(
      name: "LendAppTests",
      dependencies: [
        "LendApp",
        .product(name: "SherpaTesting", package: "SherpaRuntime"),
        .product(name: "LendLoanStoreTesting", package: "LendLoanStore"),
        .product(name: "LendRemindersTesting", package: "LendReminders"),
        .product(name: "LendContactsTesting", package: "LendContacts"),
        .product(name: "LendClockTesting", package: "LendClock"),
      ],
      resources: [.copy("loans.vectors.json"), .copy("friends.vectors.json")]
    ),
  ]
)
