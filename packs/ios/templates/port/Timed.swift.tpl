{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}

/// {{ file.id }} with the time limits of the IR: a call that takes longer than its limit gives the
/// error the IR names for it.
public struct Timed{{ name }}Port: {{ name }}Port {
  private let wrapped: any {{ name }}Port

  public init(_ wrapped: any {{ name }}Port) {
    self.wrapped = wrapped
  }
{% for o in file.data.operations %}

  public func {{ o.id | escape }}({{ m.params(o.input) }}) async throws({{ name }}Error) -> {{ o.output | native }} {
{% if o.timing is defined and o.timing.timeoutMs is defined and o.timing.onTimeout is defined %}
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: {{ o.timing.timeoutMs }}, onTimeout: {{ name }}Error.{{ o.timing.onTimeout | camel | escape }}) { () async throws({{ name }}Error) -> {{ o.output | native }} in
      try await wrapped.{{ o.id | escape }}({% for p in o.input %}{{ p.id | escape }}: {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %})
    }
{% else %}
    try await wrapped.{{ o.id | escape }}({% for p in o.input %}{{ p.id | escape }}: {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %})
{% endif %}
  }
{% endfor %}
}
