{% import "templates/macros.tpl" as m %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}
{% set e = element.data %}

{{ m.doc(e) }}public struct {{ e.id | pascal }}: Error, Codable, Hashable, Sendable {
{% for f in e.fields | default([]) %}
{{ m.doc(f, "  ") }}  public var {{ f.id | escape }}: {{ f.type | native }}
{% endfor %}

  public init({{ m.params(e.fields | default([])) }}) {
{% for f in e.fields | default([]) %}
    self.{{ f.id | escape }} = {{ f.id | escape }}
{% endfor %}
  }
}
