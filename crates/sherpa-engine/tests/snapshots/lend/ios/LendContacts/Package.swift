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
    .package(path: "../SherpaRuntime"),
  ],
  targets: [
    .target(
      name: "LendContacts",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
      ]
    ),
    .target(
      name: "LendContactsTesting",
      dependencies: ["LendContacts", .product(name: "SherpaTesting", package: "SherpaRuntime")]
    ),
    .target(
      name: "LendContactsContract",
      dependencies: ["LendContacts", .product(name: "SherpaTesting", package: "SherpaRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
