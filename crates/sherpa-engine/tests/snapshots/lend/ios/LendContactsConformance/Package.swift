// swift-tools-version: 6.0
import PackageDescription

// The contract of lend.contacts run against the module people wrote for it, native/ios/Contacts.
let package = Package(
  name: "LendContactsConformance",
  platforms: [.iOS("17.0")],
  dependencies: [
    .package(path: "../LendContacts"),
    .package(path: "../../../native/ios/Contacts"),
  ],
  targets: [
    .testTarget(
      name: "LendContactsConformanceTests",
      dependencies: [
        .product(name: "LendContactsContract", package: "LendContacts"),
        .product(name: "Contacts", package: "Contacts"),
      ]
    ),
  ]
)
