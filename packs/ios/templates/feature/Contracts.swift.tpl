{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set nav = file.data.navigation %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}

/// Where {{ file.id }} can go. A screen asks for a route; the flow makes the move.
public enum {{ name }}Route: Sendable, Equatable {
{% for r in nav.routes %}
{{ m.doc(r, "  ") }}{% if r.kind == "back" %}
  case {{ r.id | escape }}
{% else %}
{% for s in file.data.screens if s.id == r.to %}
  case {{ r.id | escape }}{% if s.params | default([]) %}({{ m.params(s.params) }}){% endif %}

{% endfor %}
{% endif %}
{% endfor %}
{% for x in nav.exits | default([]) %}
  /// Leaves the feature through its exit {{ x.id }}.
  case {{ x.id | escape }}{% if x.params | default([]) %}({{ m.params(x.params) }}){% endif %}

{% endfor %}
}

/// How {{ file.id }} can be left, for the app to wire.
public enum {{ name }}Exit: Sendable, Equatable {
{% for x in nav.exits | default([]) %}
{{ m.doc(x, "  ") }}  case {{ x.id | escape }}{% if x.params | default([]) %}({{ m.params(x.params) }}){% endif %}

{% endfor %}
}
{% for s in file.data.screens %}
{% set sn = s.id | pascal %}

// MARK: - {{ s.id }}

/// The states of the screen {{ s.id }}.
public enum {{ sn }}Phase: String, Codable, CaseIterable, Sendable {
{% for st in s.machine.states %}
{{ m.doc(st, "  ") }}  case {{ st.id | escape }} = {{ st.id | literal }}
{% endfor %}
}

/// The events of the screen {{ s.id }}.
public enum {{ sn }}Event: Sendable, Equatable {
{% for e in s.machine.events %}
{{ m.doc(e, "  ") }}  case {{ e.id | escape }}{% if e.params | default([]) %}({{ m.params(e.params) }}){% endif %}

{% endfor %}

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func sherpaDecode(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
{% for e in s.machine.events %}
    case {{ e.id | literal }}:
{% if e.params | default([]) %}
      guard {% for p in e.params %}let {{ p.id | escape }} = try? Wire.decode({{ p.type | native }}.self, from: with[{{ p.id | literal }}]){% if not loop.last %}, {% endif %}{% endfor %} else { return nil }
      return .{{ e.id | escape }}({% for p in e.params %}{{ p.id | escape }}: {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %})
{% else %}
      return .{{ e.id | escape }}
{% endif %}
{% endfor %}
    default:
      return nil
    }
  }
}

/// The nodes of the view of {{ s.id }}, in document order. The raw value is the accessibility identifier.
public enum {{ sn }}Node: String, CaseIterable, Sendable {
{{ m.node_cases(s.view.nodes) }}}

/// What the state holder of {{ s.id }} gives its view and its tests.
@MainActor
public protocol {{ sn }}Modeling: AnyObject {
  /// The state the screen is in.
  var phase: {{ sn }}Phase { get }
{% for f in s.fields | default([]) %}
{{ m.doc(f, "  ") }}  var {{ f.id | escape }}: {{ f.type | native }} { get }
{% endfor %}
{% for d in s.derived | default([]) %}
{{ m.doc(d, "  ") }}  var {{ d.id | escape }}: {{ d.type | native }} { get }
{% endfor %}
  /// Whether `node` is shown.
  func isVisible(_ node: {{ sn }}Node) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: {{ sn }}Node) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: {{ sn }}Event) async
}

extension {{ sn }}Modeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func sherpaObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in {{ sn }}Node.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
{% if s.fields | default([]) %}
      "fields": .object([
{% for f in s.fields %}
        {{ f.id | literal }}: Wire.json({{ f.id | escape }}),
{% endfor %}
      ]),
{% else %}
      "fields": .object([:]),
{% endif %}
{% if s.derived | default([]) %}
      "derived": .object([
{% for f in s.derived %}
        {{ f.id | literal }}: Wire.json({{ f.id | escape }}),
{% endfor %}
      ]),
{% else %}
      "derived": .object([:]),
{% endif %}
      "visible": .object(visible),
    ]
  }
}
{% endfor %}
