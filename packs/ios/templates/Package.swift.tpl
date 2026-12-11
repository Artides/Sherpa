// swift-tools-version: 6.0
{{header}}
import PackageDescription

let package = Package(
  name: "{{packageName}}",
  defaultLocalization: "{{sourceLanguage}}",
  platforms: [.iOS(.v17)],
  products: [
{{#each modules}}
    .library(name: "{{Module}}", targets: ["{{Module}}"]),
{{/each}}
  ],
  targets: [
{{#each modules}}
    .target(name: "{{Module}}", dependencies: [{{#each deps sep=", "}}"{{this}}"{{/each}}]{{#if hasResources}}, resources: [.process("Resources")]{{/if}}),
{{#if hasTests}}
    .testTarget(name: "{{Module}}Tests", dependencies: ["{{Module}}"], resources: [{{#each testData sep=", "}}.copy("{{this}}"){{/each}}]),
{{/if}}
{{/each}}
  ]
)
