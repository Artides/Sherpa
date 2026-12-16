// swift-tools-version: 6.0
{{header}}
// The library {{library.name}} as it is published (M17): every module it ships, the generated ones and those people own, and
// one product, {{library.name}}, whose module re-exports the surface (api.json) and nothing else. `sherpa` stages it under
// its build folder with the sources beside it, as Sources/<module>; the consumer app finds it there as an outsider would.
import PackageDescription

let package = Package(
  name: "{{library.name}}",
  defaultLocalization: "{{app.sourceLanguage}}",
  platforms: [.iOS(.v17)],
  products: [
    .library(name: "{{library.name}}", targets: ["{{library.name}}"]),
  ],
  targets: [
{{#if library.usesWire}}
    .target(name: "SherpaRuntime"),
{{/if}}
{{#each library.modules}}
    .target(name: "{{Module}}", dependencies: [{{#if usesWire}}"SherpaRuntime"{{#if deps}}, {{/if}}{{/if}}{{#each deps sep=", "}}"{{this}}"{{/each}}]{{#if hasResources}}, resources: [.process("Resources")]{{/if}}),
{{/each}}
{{#each library.owned}}
    .target(name: "{{moduleName}}", dependencies: [{{#each portDeps sep=", "}}"{{this}}"{{/each}}]), // from {{module}}
{{/each}}
    .target(
      name: "{{library.name}}",
      dependencies: [{{#each library.exposedModules sep=", "}}"{{Module}}"{{/each}}{{#each library.owned}}, "{{moduleName}}"{{/each}}],
      resources: [.copy("PrivacyInfo.xcprivacy")]),
  ]
)
