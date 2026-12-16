// swift-tools-version: 6.0
import PackageDescription

// The runtime of the generated packages: the wire format of the IR's values, and the scripted
// ports and observation lines of the tests.
let package = Package(
  name: "SherpaRuntime",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "SherpaRuntime", targets: ["SherpaRuntime"]),
    .library(name: "SherpaTesting", targets: ["SherpaTesting"]),
  ],
  targets: [
    .target(name: "SherpaRuntime"),
    .target(name: "SherpaTesting", dependencies: ["SherpaRuntime"]),
  ]
)
