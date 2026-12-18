/* The texts of {{ file.id }} in {{ item.language }}. A key with no text here shows its text in {{ file.data.strings.language }}. */
{% for k in file.data.strings.keys %}
{% if k.id in item.texts %}
{% set ns = namespace(text=item.texts[k.id]) %}
{% for a in k.args | default([]) %}
{% set ns.text = ns.text | replace("{" ~ a ~ "}", loop.index | placeholder) %}
{% endfor %}
{{ k.id | literal }} = {{ ns.text | literal }};
{% endif %}
{% endfor %}
