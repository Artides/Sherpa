// swift-tools-version: 6.0
import PackageDescription

// The contract of lend.loan-store run against the module people wrote for it, native/ios/LoanStore.
let package = Package(
  name: "LendLoanStoreConformance",
  platforms: [.iOS("17.0")],
  dependencies: [
    .package(path: "../LendLoanStore"),
    .package(path: "../../../native/ios/LoanStore"),
  ],
  targets: [
    .testTarget(
      name: "LendLoanStoreConformanceTests",
      dependencies: [
        .product(name: "LendLoanStoreContract", package: "LendLoanStore"),
        .product(name: "LoanStore", package: "LoanStore"),
      ]
    ),
  ]
)
