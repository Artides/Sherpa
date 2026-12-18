{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
// swift-tools-version: {{ pack.platform.swiftTools }}
import PackageDescription

// {{ file.id }}: {{ file.data.title }}
let package = Package(
  name: "{{ name }}",
  platforms: [.iOS("{{ pack.platform.os }}"), .macOS("14.0")],
  products: [
    .library(name: "{{ name }}", targets: ["{{ name }}"]),
    .library(name: "{{ name }}Testing", targets: ["{{ name }}Testing"]),
    .library(name: "{{ name }}Contract", targets: ["{{ name }}Contract"]),
  ],
  dependencies: [
    .package(path: "../AppRuntime"),
{{ m.package_deps(file.requires) }}  ],
  targets: [
    .target(
      name: "{{ name }}",
      dependencies: [
        .product(name: "AppRuntime", package: "AppRuntime"),
{{ m.product_deps(file.requires) }}      ]
    ),
    .target(
      name: "{{ name }}Testing",
      dependencies: ["{{ name }}", .product(name: "AppTesting", package: "AppRuntime")]
    ),
    .target(
      name: "{{ name }}Contract",
      dependencies: ["{{ name }}", .product(name: "AppTesting", package: "AppRuntime")],
      resources: [.copy("cases.json")]
    ),
  ]
)
