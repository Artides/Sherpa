{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
import Foundation

/// The texts of {{ file.id }}, by key. The words are in the string table of each language.
public enum {{ name }}Strings {
{% if file.data.strings is defined %}
{% for k in file.data.strings.keys %}
{{ m.doc(k, "  ") }}{% if k.args | default([]) %}
  public static func {{ k.id | escape }}({% for a in k.args %}{{ a | escape }}: String{% if not loop.last %}, {% endif %}{% endfor %}) -> String {
    String(format: String(localized: {{ k.id | literal }}, bundle: .module), {% for a in k.args %}{{ a | escape }}{% if not loop.last %}, {% endif %}{% endfor %})
  }
{% else %}
  public static var {{ k.id | escape }}: String { String(localized: {{ k.id | literal }}, bundle: .module) }
{% endif %}
{% endfor %}
{% endif %}
}
