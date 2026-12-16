{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation
import SherpaRuntime
import SherpaTesting
import {{ name }}{{ m.imports(file.requires) }}

/// {{ file.id }} answered by a scenario's script: each call takes the answer the vectors recorded
/// for it, under the alias the feature gives the port.
public struct Fake{{ name }}Port: {{ name }}Port {
  private let script: Script
  private let alias: String

  public init(script: Script, alias: String) {
    self.script = script
    self.alias = alias
  }
{% for o in file.data.operations %}

  public func {{ o.id | escape }}({{ m.params(o.input) }}) async throws({{ name }}Error) -> {{ o.output | native }} {
{% if o.input %}
    let answer = await script.answer(alias + {{ ("." ~ o.id) | literal }}, with: [
{% for p in o.input %}
      {{ p.id | literal }}: Wire.json({{ p.id | escape }}),
{% endfor %}
    ])
{% else %}
    let answer = await script.answer(alias + {{ ("." ~ o.id) | literal }}, with: [:])
{% endif %}
    switch answer {
    case .returns{% if o.output != "unit" %}(let value){% endif %}:
{% if o.output == "unit" %}
      return
{% else %}
      return Script.value(value, as: {{ o.output | native }}.self)
{% endif %}
    case .fails(let id):
{% if o.raises | default([]) %}
      guard let error = {{ name }}Error(rawValue: id) else { fatalError("sherpa: {{ o.id }} does not raise \(id)") }
      throw error
{% else %}
      fatalError("sherpa: {{ o.id }} raises nothing, not \(id)")
{% endif %}
    }
  }
{% endfor %}
}
