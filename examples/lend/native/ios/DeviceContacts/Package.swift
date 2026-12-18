// swift-tools-version: 6.0
import PackageDescription

// The device implementation of lend.contacts, written by people and wired by the app.
let package = Package(
  name: "DeviceContacts",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "DeviceContacts", targets: ["DeviceContacts"]),
  ],
  dependencies: [
    .package(path: "../../../generated/ios/AppRuntime"),
    .package(path: "../../../generated/ios/LendContacts"),
  ],
  targets: [
    .target(
      name: "DeviceContacts",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
        .product(name: "LendContacts", package: "LendContacts"),
      ]
    ),
  ]
)
