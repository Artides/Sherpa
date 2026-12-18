{% import "templates/macros.tpl" as m %}
{% set s = element.data %}
{% set sn = s.id | pascal %}
import Foundation
import Observation
import AppRuntime{{ m.imports(file.requires) }}

/// The state holder of {{ s.id }}. {{ s.description | default("") }}
@MainActor
@Observable
public final class {{ sn }}Model: {{ sn }}Modeling {
  public private(set) var phase: {{ sn }}Phase
{% for f in s.fields | default([]) %}
  public private(set) var {{ f.id | escape }}: {{ f.type | native }}
{% endfor %}
{% for d in s.derived | default([]) %}
  public var {{ d.id | escape }}: {{ d.type | native }} { fatalError("not implemented: generated stub") }
{% endfor %}

  public init({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.type | native }}, {% endfor %}{{ m.ports_of(file) }}{% if m.ports_of(file) %}, {% endif %}navigate: @escaping @MainActor ({{ file.id | pascal }}Route) async -> Void) {
    fatalError("not implemented: generated stub")
  }

  public func isVisible(_ node: {{ sn }}Node) -> Bool { fatalError("not implemented: generated stub") }

  public func isEnabled(_ node: {{ sn }}Node) -> Bool { fatalError("not implemented: generated stub") }

  public func start() async { fatalError("not implemented: generated stub") }

  public func send(_ event: {{ sn }}Event) async { fatalError("not implemented: generated stub") }
}
