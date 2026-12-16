{% import "templates/macros.tpl" as m %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}
{% set t = element.data %}

{% if element.variant == "enum" %}
{{ m.doc(t) }}public enum {{ t.id | pascal }}: String, Codable, CaseIterable, Hashable, Sendable {
{% for v in t["values"] %}
{{ m.doc(v, "  ") }}  case {{ v.id | escape }} = {{ v.id | literal }}
{% endfor %}
}
{% else %}
{{ m.doc(t) }}public struct {{ t.id | pascal }}: Codable, Hashable, Sendable {
{% for f in t.fields %}
{{ m.doc(f, "  ") }}  public var {{ f.id | escape }}: {{ f.type | native }}
{% endfor %}

  public init({% for f in t.fields %}{{ f.id | escape }}: {{ f.type | native }}{% if f.type is startingwith("optional<") %} = nil{% endif %}{% if not loop.last %}, {% endif %}{% endfor %}) {
{% for f in t.fields %}
    self.{{ f.id | escape }} = {{ f.id | escape }}
{% endfor %}
  }
{% if element.variant == "entity" %}

  /// The value that identifies it.
  public var identity: {% for f in t.fields if f.id == t.identity %}{{ f.type | native }}{% endfor %} { {{ t.identity | escape }} }
{% endif %}
}
{% endif %}
