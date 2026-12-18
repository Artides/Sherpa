// swift-tools-version: 6.0
import PackageDescription

// The device implementation of lend.loan-store, written by people and wired by the app.
let package = Package(
  name: "LoanStore",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LoanStore", targets: ["LoanStore"]),
  ],
  dependencies: [
    .package(path: "../../../generated/ios/AppRuntime"),
    .package(path: "../../../generated/ios/LendLoanStore"),
    .package(path: "../../../generated/ios/LendDomain"),
  ],
  targets: [
    .target(
      name: "LoanStore",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendLoanStore", package: "LendLoanStore"),
        .product(name: "LendDomain", package: "LendDomain"),
      ]
    ),
  ]
)
