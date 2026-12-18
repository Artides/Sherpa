{# Shared pieces of the Android templates. #}
{# A KDoc line from a description, when there is one. #}
{% macro doc(x, pad="") %}
{% if x.description is defined %}
{{ pad }}/** {{ x.description }} */
{% endif %}
{% endmacro %}
{# The imports of the packages of the IR files `file` requires, sorted. #}
{% macro imports(file) %}
{% for r in file.requires | sort(attribute="ir") %}
import {{ r.ir | segments(".") }}.*
{% endfor %}
{% endmacro %}
{# The Gradle projects of the IR files `file` requires, as `api` dependencies. #}
{% macro project_deps(file) %}
{% for r in file.requires %}
    api(project(":{{ r.ir | kebab }}"))
{% endfor %}
{% endmacro %}
{# The test fixtures of the ports `file` requires. #}
{% macro fake_deps(file) %}
{% for r in file.requires if r.kind == "port" %}
    testImplementation(testFixtures(project(":{{ r.ir | kebab }}")))
{% endfor %}
{% endmacro %}
{% macro params(list) %}{% for p in list %}{{ p.id | escape }}: {{ p.type | native }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{% macro args(list) %}{% for p in list %}{{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{% macro named_args(list) %}{% for p in list %}{{ p.id | escape }} = {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}{% endmacro %}
{# The enum entries of the nodes of a view, in document order, recursing into children. #}
{% macro node_entries(nodes, pad) %}
{% for n in nodes %}
{% for kind, body in n | items %}
{{ pad }}/** The {{ kind }} {{ body.id }}. */
{{ pad }}{{ body.id | pascal | escape }}({{ body.id | literal }}),
{{ node_entries(body.children | default([]), pad) }}{% endfor %}
{% endfor %}
{% endmacro %}
{# The ports of a feature as constructor parameters, one per line. #}
{% macro port_params(file, pad, prefix="") %}
{% for r in file.requires if r.kind == "port" %}
{{ pad }}{{ prefix }}{{ r.alias | escape }}: {{ r.ir | pascal }}Port,
{% endfor %}
{% endmacro %}
{% macro port_pass(file, pad) %}
{% for r in file.requires if r.kind == "port" %}
{{ pad }}{{ r.alias | escape }} = {{ r.alias | escape }},
{% endfor %}
{% endmacro %}
