// swift-tools-version: 6.0
import PackageDescription

// The runtime of the generated packages: the wire format of the IR's values, and the scripted
// ports and observation lines of the tests.
let package = Package(
  name: "AppRuntime",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "AppRuntime", targets: ["AppRuntime"]),
    .library(name: "AppTesting", targets: ["AppTesting"]),
  ],
  targets: [
    .target(name: "AppRuntime"),
    .target(name: "AppTesting", dependencies: ["AppRuntime"]),
  ]
)
