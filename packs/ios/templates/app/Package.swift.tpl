{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
// swift-tools-version: {{ pack.platform.swiftTools }}
import PackageDescription

// {{ file.id }}: {{ app.name }}
let package = Package(
  name: "{{ name }}",
  platforms: [.iOS("{{ pack.platform.os }}")],
  products: [
    .library(name: "{{ name }}", targets: ["{{ name }}"]),
  ],
  dependencies: [
    .package(path: "../SherpaRuntime"),
{{ m.package_deps(file.requires) }}{% for alias, p in app.ports | items if p.module is defined %}
    .package(path: "../../../{{ p.module }}"),
{% endfor %}
  ],
  targets: [
    .target(
      name: "{{ name }}",
      dependencies: [
        .product(name: "SherpaRuntime", package: "SherpaRuntime"),
{{ m.product_deps(file.requires) }}{% for alias, p in app.ports | items if p.module is defined %}
        .product(name: "{{ p.module | split("/") | last }}", package: "{{ p.module | split("/") | last }}"),
{% endfor %}
      ]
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
      resources: [{% for f in file.data.features %}.copy("{{ f.feature }}.vectors.json"){% if not loop.last %}, {% endif %}{% endfor %}]
    ),
  ]
)
