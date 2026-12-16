{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}
{% set errors = file.data.errors | default([]) %}

{% if errors %}
/// The errors of {{ file.id }}. The raw value is the error's ID in the IR.
public enum {{ name }}Error: String, Error, CaseIterable, Sendable {
{% for e in errors %}
{{ m.doc(e, "  ") }}  case {{ e.id | camel | escape }} = {{ e.id | literal }}
{% endfor %}
}
{% else %}
/// {{ file.id }} raises no error.
public typealias {{ name }}Error = Never
{% endif %}

{{ m.doc(file.data) }}public protocol {{ name }}Port: Sendable {
{% for o in file.data.operations %}
{{ m.doc(o, "  ") }}{% for r in o.raises | default([]) %}
  /// - Raises `{{ r.error }}`{% if r.effect is defined %}, with effect {{ r.effect }}{% endif %}.
{% endfor %}
  func {{ o.id | escape }}({{ m.params(o.input) }}) async throws({{ name }}Error) -> {{ o.output | native }}
{% endfor %}
}
