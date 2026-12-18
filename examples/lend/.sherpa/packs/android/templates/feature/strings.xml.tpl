<?xml version="1.0" encoding="utf-8"?>
<!-- The texts of {{ file.id }} in {{ item.language }}. A key with no text here shows its text in {{ file.data.strings.language }}. -->
<resources>
{% for k in file.data.strings.keys %}
{% if k.id in item.texts %}
{% set ns = namespace(text=item.texts[k.id] | replace("\\", "\\\\") | replace("'", "\\'") | replace('"', '\\"') | replace("\n", "\\n") | xml) %}
{% if k.args | default([]) %}
{% set ns.text = ns.text | replace("%", "%%") %}
{% for a in k.args %}
{% set ns.text = ns.text | replace("{" ~ a ~ "}", loop.index | placeholder) %}
{% endfor %}
{% endif %}
{% if ns.text is startingwith("@") or ns.text is startingwith("?") %}
{% set ns.text = "\\" ~ ns.text %}
{% endif %}
    <string name="{{ file.id | segments('_') }}_{{ k.id }}">{{ ns.text }}</string>
{% endif %}
{% endfor %}
</resources>
