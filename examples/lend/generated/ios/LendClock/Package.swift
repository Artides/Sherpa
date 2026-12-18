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
    .package(path: "../AppRuntime"),
  ],
  targets: [
    .target(
      name: "LendClock",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
      ]
    ),
    .target(
      name: "LendClockTesting",
      dependencies: ["LendClock", .product(name: "AppTesting", package: "AppRuntime")]
    ),
    .target(
      name: "LendClockContract",
      dependencies: ["LendClock", .product(name: "AppTesting", package: "AppRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
