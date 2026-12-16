// swift-tools-version: 6.0
import PackageDescription

// lend.loans: Loans
let package = Package(
  name: "LendLoans",
  defaultLocalization: "en",
  platforms: [.iOS("17.0")],
  products: [
    .library(name: "LendLoans", targets: ["LendLoans"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
    .package(path: "../LendDomain"),
    .package(path: "../LendLoanStore"),
    .package(path: "../LendReminders"),
    .package(path: "../LendClock"),
  ],
  targets: [
    .target(
      name: "LendLoans",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
        .product(name: "LendDomain", package: "LendDomain"),
        .product(name: "LendLoanStore", package: "LendLoanStore"),
        .product(name: "LendReminders", package: "LendReminders"),
        .product(name: "LendClock", package: "LendClock"),
      ],
      resources: [.process("Resources")]
    ),
    .testTarget(
      name: "LendLoansTests",
      dependencies: [
        "LendLoans",
        .product(name: "SherpaTesting", package: "SherpaRuntime"),
        .product(name: "LendLoanStoreTesting", package: "LendLoanStore"),
        .product(name: "LendRemindersTesting", package: "LendReminders"),
        .product(name: "LendClockTesting", package: "LendClock"),
      ],
      resources: [.copy("vectors.json")]
    ),
  ]
)
