// swift-tools-version: 6.0
import PackageDescription

// The contract of lend.clock run against the module people wrote for it, native/ios/SystemClock.
let package = Package(
  name: "LendClockConformance",
  platforms: [.iOS("17.0")],
  dependencies: [
    .package(path: "../LendClock"),
    .package(path: "../../../native/ios/SystemClock"),
  ],
  targets: [
    .testTarget(
      name: "LendClockConformanceTests",
      dependencies: [
        .product(name: "LendClockContract", package: "LendClock"),
        .product(name: "SystemClock", package: "SystemClock"),
      ]
    ),
  ]
)
