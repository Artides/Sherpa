{% import "templates/macros.tpl" as m %}
// swift-tools-version: {{ pack.platform.swiftTools }}
import PackageDescription

// {{ file.id }}: {{ file.data.title }}
let package = Package(
  name: "{{ file.id | pascal }}",
  platforms: [.iOS("{{ pack.platform.os }}"), .macOS("14.0")],
  products: [
    .library(name: "{{ file.id | pascal }}", targets: ["{{ file.id | pascal }}"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
{{ m.package_deps(file.requires) }}  ],
  targets: [
    .target(
      name: "{{ file.id | pascal }}",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
{{ m.product_deps(file.requires) }}      ]
    ),
    .testTarget(
      name: "{{ file.id | pascal }}Tests",
      dependencies: ["{{ file.id | pascal }}"],
      resources: [.copy("vectors.json")]
    ),
  ]
)
