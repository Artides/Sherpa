{% import "templates/macros.tpl" as m %}
import Foundation
import AppRuntime{{ m.imports(file.requires) }}
{% set l = element.data %}

{{ m.doc(l) }}public enum {{ l.id | pascal }} {
  /// The events of {{ l.id }}.
  public enum Event: String, CaseIterable, Sendable {
{% for e in l.events %}
{{ m.doc(e, "    ") }}    case {{ e.id | escape }} = {{ e.id | literal }}
{% endfor %}
  }

  /// `subject` after `event`, with its `{{ l.subject.field }}` moved as the transitions say; nil when
  /// the event is ignored in the subject's state.
{% for t in l.transitions %}
  /// - {{ t.id }}: {{ t.event }} from {{ t.from | join(", ") }} to {{ t.to }}
{% endfor %}
  public static func apply(_ event: Event, to subject: {{ l.subject.type | native }}) -> {{ l.subject.type | native }}? {
    fatalError("not implemented: generated stub")
  }
}
