{# Shared pieces of the iOS templates. #}
{% macro doc(x, pad="") %}
{% if x.description is defined %}
{{ pad }}/// {{ x.description }}
{% endif %}
{% endmacro %}
{% macro package_deps(requires) %}
{% for r in requires %}
    .package(path: "../{{ r.ir | pascal }}"),
{% endfor %}
{% endmacro %}
{% macro product_deps(requires) %}
{% for r in requires %}
        .product(name: "{{ r.ir | pascal }}", package: "{{ r.ir | pascal }}"),
{% endfor %}
{% endmacro %}
{% macro imports(requires) %}{% for r in requires %}{{ "\n" }}import {{ r.ir | pascal }}{% endfor %}{% endmacro %}
{% macro params(list) %}{% for p in list %}{{ p.id | escape }}: {{ p.type | native }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{% macro node_cases(nodes) %}
{% for n in nodes %}
{% for kind, body in n | items %}
  /// The {{ kind }} {{ body.id }}.
  case {{ body.id | escape }} = {{ body.id | literal }}
{{ node_cases(body.children | default([])) }}{% endfor %}
{% endfor %}
{% endmacro %}
{% macro node_ids(nodes) %}{% for n in nodes %}{% for kind, body in n | items %}{{ body.id }} {{ node_ids(body.children | default([])) }}{% endfor %}{% endfor %}{% endmacro %}
{% macro ports_of(file) %}{% for r in file.requires if r.kind == "port" %}{{ r.alias | escape }}: any {{ r.ir | pascal }}Port{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{% macro ports_pass(file) %}{% for r in file.requires if r.kind == "port" %}{{ r.alias | escape }}: {{ r.alias | escape }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
