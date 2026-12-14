{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// Where the feature can go. A screen asks for a route; the flow makes the move.
public enum {{ir.Module}}Route: Sendable, Equatable {
{{#each routes}}
  /// {{description}}
  case {{name}}{{#if hasParams}}({{#each params sep=", "}}{{name}}: {{typeNative}}{{/each}}){{/if}}
{{/each}}
}
{{#each screens}}

/// The states of the screen {{id}}.
public enum {{Id}}Phase: String, Codable, Sendable, CaseIterable {
{{#each states}}
  /// {{description}}
  case {{name}}
{{/each}}
}

/// The events of the screen {{id}}.
public enum {{Id}}Event: Sendable, Equatable {
{{#each events}}
  /// {{description}}
  case {{name}}{{#if params}}({{#each params sep=", "}}{{name}}: {{typeNative}}{{/each}}){{/if}}
{{/each}}
}

/// The nodes of the view of the screen {{id}}, in document order. The raw value is the accessibility identifier.
public enum {{Id}}Node: String, Sendable, CaseIterable {
{{#each nodes}}
  case {{id}}
{{/each}}
}

/// What the state holder of the screen {{id}} gives its view and its tests.
@MainActor
public protocol {{Id}}Modeling: AnyObject {
  var phase: {{Id}}Phase { get }
{{#each fields}}
  /// {{description}}
  var {{name}}: {{typeNative}} { get }
{{/each}}
{{#each derived}}
  /// {{description}}
  var {{name}}: {{typeNative}} { get }
{{/each}}
  func isVisible(_ node: {{Id}}Node) -> Bool
  func isEnabled(_ node: {{Id}}Node) -> Bool
  /// Enters the initial state and runs what it runs on entry.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: {{Id}}Event) async
}
{{/each}}
