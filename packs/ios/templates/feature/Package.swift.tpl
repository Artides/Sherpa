{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
// swift-tools-version: {{ pack.platform.swiftTools }}
import PackageDescription

// {{ file.id }}: {{ file.data.title }}
let package = Package(
  name: "{{ name }}",
{% if file.data.strings is defined %}
  defaultLocalization: "{{ file.data.strings.language }}",
{% endif %}
  platforms: [.iOS("{{ pack.platform.os }}")],
  products: [
    .library(name: "{{ name }}", targets: ["{{ name }}"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
{{ m.package_deps(file.requires) }}  ],
  targets: [
    .target(
      name: "{{ name }}",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
{{ m.product_deps(file.requires) }}      ]{% if file.data.strings is defined %},
      resources: [.process("Resources")]{% endif %}

    ),
    .testTarget(
      name: "{{ name }}Tests",
      dependencies: [
        "{{ name }}",
        .product(name: "SherpaTesting", package: "SherpaRuntime"),
{% for r in file.requires if r.kind == "port" %}
        .product(name: "{{ r.ir | pascal }}Testing", package: "{{ r.ir | pascal }}"),
{% endfor %}
      ],
      resources: [.copy("vectors.json")]
    ),
  ]
)
