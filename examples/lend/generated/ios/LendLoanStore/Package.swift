// swift-tools-version: 6.0
import PackageDescription

// lend.loan-store: Loan store
let package = Package(
  name: "LendLoanStore",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LendLoanStore", targets: ["LendLoanStore"]),
    .library(name: "LendLoanStoreTesting", targets: ["LendLoanStoreTesting"]),
    .library(name: "LendLoanStoreContract", targets: ["LendLoanStoreContract"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
    .package(path: "../LendDomain"),
  ],
  targets: [
    .target(
      name: "LendLoanStore",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendDomain", package: "LendDomain"),
      ]
    ),
    .target(
      name: "LendLoanStoreTesting",
      dependencies: ["LendLoanStore", .product(name: "AppTesting", package: "AppRuntime")]
    ),
    .target(
      name: "LendLoanStoreContract",
      dependencies: ["LendLoanStore", .product(name: "AppTesting", package: "AppRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
