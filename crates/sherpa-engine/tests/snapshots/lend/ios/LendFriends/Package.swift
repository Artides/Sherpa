// swift-tools-version: 6.0
import PackageDescription

// lend.friends: Friends
let package = Package(
  name: "LendFriends",
  defaultLocalization: "en",
  platforms: [.iOS("17.0")],
  products: [
    .library(name: "LendFriends", targets: ["LendFriends"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
    .package(path: "../LendDomain"),
    .package(path: "../LendLoanStore"),
    .package(path: "../LendContacts"),
  ],
  targets: [
    .target(
      name: "LendFriends",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
        .product(name: "LendDomain", package: "LendDomain"),
        .product(name: "LendLoanStore", package: "LendLoanStore"),
        .product(name: "LendContacts", package: "LendContacts"),
      ],
      resources: [.process("Resources")]
    ),
    .testTarget(
      name: "LendFriendsTests",
      dependencies: [
        "LendFriends",
        .product(name: "SherpaTesting", package: "SherpaRuntime"),
        .product(name: "LendLoanStoreTesting", package: "LendLoanStore"),
        .product(name: "LendContactsTesting", package: "LendContacts"),
      ],
      resources: [.copy("vectors.json")]
    ),
  ]
)
