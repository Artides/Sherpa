// swift-tools-version: 6.0
import PackageDescription

// lend.domain: Loans and friends
let package = Package(
  name: "LendDomain",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LendDomain", targets: ["LendDomain"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
  ],
  targets: [
    .target(
      name: "LendDomain",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
      ]
    ),
    .testTarget(
      name: "LendDomainTests",
      dependencies: ["LendDomain"],
      resources: [.copy("vectors.json")]
    ),
  ]
)
