// swift-tools-version: {{ pack.platform.swiftTools }}
import PackageDescription
{% set name = file.id | pascal %}
{% set impl = file.data.implementations[pack.target] if file.data.implementations is defined and pack.target in file.data.implementations else none %}

// The contract of {{ file.id }} run against the module people wrote for it{% if impl %}, {{ impl.module }}{% endif %}.
let package = Package(
  name: "{{ name }}Conformance",
  platforms: [.iOS("{{ pack.platform.os }}")],
  dependencies: [
    .package(path: "../{{ name }}"),
{% if impl %}
    .package(path: "../../../{{ impl.module }}"),
{% endif %}
  ],
  targets: [
    .testTarget(
      name: "{{ name }}ConformanceTests",
      dependencies: [
        .product(name: "{{ name }}Contract", package: "{{ name }}"),
{% if impl %}
        .product(name: "{{ impl.module | split("/") | last }}", package: "{{ impl.module | split("/") | last }}"),
{% endif %}
      ]
    ),
  ]
)
