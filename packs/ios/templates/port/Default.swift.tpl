{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}

/// {{ file.id }} when the app has no implementation of it on this platform: the port is optional,
/// so each call gives the default the IR declares for it, or else the first error it may raise.
public struct Default{{ name }}Port: {{ name }}Port {
  public init() {}
{% for o in file.data.operations %}

  public func {{ o.id | escape }}({{ m.params(o.input) }}) async throws({{ name }}Error) -> {{ o.output | native }} {
{% if o.default is defined %}
{% if o.output == "unit" %}
    return
{% else %}
    return Wire.constant({{ o.default.returnsJson | literal }}, as: {{ o.output | native }}.self)
{% endif %}
{% elif o.raises | default([]) %}
    throw .{{ (o.raises | first).error | camel | escape }}
{% else %}
    fatalError("sherpa: {{ o.id }} of the optional port {{ file.id }} raises nothing and has no implementation")
{% endif %}
  }
{% endfor %}
}
