{% import "templates/macros.tpl" as m %}
import Foundation
import SherpaRuntime{{ m.imports(file.requires) }}
{% set t = element.data %}

extension {{ t.id | pascal }} {
  /// The ID of the first invariant of {{ t.id }} that does not hold, in the order the IR declares
  /// them; nil when every one holds.
{% for i in t.invariants %}
  /// - {{ i.id }}: {{ i.description | default(i.id) }}
{% endfor %}
  public func brokenInvariant() -> String? {
    fatalError("sherpa: not generated")
  }
}
