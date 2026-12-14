{{header}}
import Foundation

/// {{description}}
public enum {{Id}} {
  /// The events of the machine. The raw value is the event's ID in the IR.
  public enum Event: String, Sendable, CaseIterable {
{{#each events}}
    /// {{description}}
    case {{name}}
{{/each}}
  }

  /// The subject after the event: its {{subject.field}} is the state the transition leads to.
  /// nil when the machine ignores the event in the subject's state, or the state is terminal.
  public static func apply(_ event: Event, to subject: {{subject.type}}) -> {{subject.type}}? {
    fatalError("sherpa: not generated")
  }
}
