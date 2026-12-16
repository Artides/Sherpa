// swift-tools-version: 6.0
import PackageDescription

// lend.clock: Clock
let package = Package(
  name: "LendClock",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LendClock", targets: ["LendClock"]),
    .library(name: "LendClockTesting", targets: ["LendClockTesting"]),
    .library(name: "LendClockContract", targets: ["LendClockContract"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
  ],
  targets: [
    .target(
      name: "LendClock",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
      ]
    ),
    .target(
      name: "LendClockTesting",
      dependencies: ["LendClock", .product(name: "SherpaTesting", package: "SherpaRuntime")]
    ),
    .target(
      name: "LendClockContract",
      dependencies: ["LendClock", .product(name: "SherpaTesting", package: "SherpaRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
