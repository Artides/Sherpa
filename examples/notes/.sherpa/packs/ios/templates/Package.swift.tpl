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
    // Everything at once. With it the package always has more than one product, so Xcode always makes the scheme {{packageName}}-Package.
    .library(name: "{{packageName}}", targets: [{{#if usesWire}}"SherpaRuntime", {{/if}}{{#each modules sep=", "}}"{{Module}}"{{/each}}]),
  ],
  targets: [
{{#if usesWire}}
    .target(name: "SherpaRuntime"),
{{/if}}
{{#each modules}}
    .target(name: "{{Module}}", dependencies: [{{#if usesWire}}"SherpaRuntime"{{#if deps}}, {{/if}}{{/if}}{{#each deps sep=", "}}"{{this}}"{{/each}}]{{#if hasResources}}, resources: [.process("Resources")]{{/if}}),
{{#if hasTests}}
    .testTarget(name: "{{Module}}Tests", dependencies: ["{{Module}}"], resources: [{{#each testData sep=", "}}.copy("{{this}}"){{/each}}]),
{{/if}}
{{/each}}
  ]
)
