{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation

/// The errors of {{ file.id }}, as its use cases give them. The raw value is the error's ID in the IR.
public enum {{ name }}Error: String, Error, CaseIterable, Sendable {
{% for e in file.data.errors | default([]) %}
{{ m.doc(e, "  ") }}  case {{ e.id | camel | escape }} = {{ e.id | literal }}
{% endfor %}

  /// How the person deals with it: `retry`, `correct` or `acknowledge`.
  public var handling: String {
    switch self {
{% for e in file.data.errors | default([]) %}
    case .{{ e.id | camel | escape }}: return {{ e.handling | literal }}
{% endfor %}
    }
  }

  /// Where it is shown: `blocking`, `notice` or `field`.
  public var surface: String {
    switch self {
{% for e in file.data.errors | default([]) %}
    case .{{ e.id | camel | escape }}: return {{ e.outcome.surface | literal }}
{% endfor %}
    }
  }

  /// The key of the text the person reads.
  public var message: String {
    switch self {
{% for e in file.data.errors | default([]) %}
    case .{{ e.id | camel | escape }}: return {{ e.outcome.message | literal }}
{% endfor %}
    }
  }
}
