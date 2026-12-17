// swift-tools-version: 6.0
import PackageDescription

// lend.contacts: Contacts
let package = Package(
  name: "LendContacts",
  platforms: [.iOS("17.0"), .macOS("14.0")],
  products: [
    .library(name: "LendContacts", targets: ["LendContacts"]),
    .library(name: "LendContactsTesting", targets: ["LendContactsTesting"]),
    .library(name: "LendContactsContract", targets: ["LendContactsContract"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
  ],
  targets: [
    .target(
      name: "LendContacts",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
      ]
    ),
    .target(
      name: "LendContactsTesting",
      dependencies: ["LendContacts", .product(name: "AppTesting", package: "AppRuntime")]
    ),
    .target(
      name: "LendContactsContract",
      dependencies: ["LendContacts", .product(name: "AppTesting", package: "AppRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
