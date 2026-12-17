{% import "templates/macros.tpl" as m %}
{% set u = element.data %}
import Foundation
import AppRuntime{{ m.imports(file.requires) }}

{{ m.doc(u) }}public struct {{ u.id | pascal }}: Sendable {
{% for r in file.requires if r.kind == "port" %}
  private let {{ r.alias | escape }}: any {{ r.ir | pascal }}Port
{% endfor %}

  public init({{ m.ports_of(file) }}) {
{% for r in file.requires if r.kind == "port" %}
    self.{{ r.alias | escape }} = {{ r.alias | escape }}
{% endfor %}
  }

  /// Runs the steps of {{ u.id }}{% if u.errors | default([]) %}; it fails with {{ u.errors | join(", ") }}{% endif %}.
{% for st in u.steps | default([]) %}
{% for kind, body in st | items %}
  /// - {{ body.id }} ({{ kind }}){% if body.description is defined %}: {{ body.description }}{% endif %}

{% endfor %}
{% endfor %}
  public func callAsFunction({{ m.params(u.input) }}) async throws({{ file.id | pascal }}Error) -> {{ u.output | native }} {
    fatalError("not implemented: generated stub")
  }
}
