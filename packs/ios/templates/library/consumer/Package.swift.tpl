// swift-tools-version: 6.0
{{header}}
// The consumer of {{library.name}} (M17): an app the engine writes and never ships. Its kit depends on the library as an
// outsider would, through its packaged form, staged beside it under the build folder; never on its sources in the project.
import PackageDescription

let package = Package(
  name: "SherpaConsumer",
  platforms: [.iOS(.v17)],
  products: [.library(name: "ConsumerKit", targets: ["ConsumerKit"])],
{{#if is.libraryForm.xcframework}}
  targets: [
{{#each library.binaries}}
    .binaryTarget(name: "{{this}}", path: "Frameworks/{{this}}.xcframework"),
{{/each}}
    .target(name: "ConsumerKit", dependencies: [{{#each library.binaries sep=", "}}"{{this}}"{{/each}}]),
    .testTarget(name: "ConsumerKitTests", dependencies: ["ConsumerKit"]),
  ]
{{else}}
  dependencies: [.package(path: "../library/{{library.name}}")],
  targets: [
    .target(name: "ConsumerKit", dependencies: [.product(name: "{{library.name}}", package: "{{library.name}}")]),
    .testTarget(name: "ConsumerKitTests", dependencies: ["ConsumerKit"]),
  ]
{{/if}}
)
