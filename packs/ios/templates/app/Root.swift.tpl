{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set c = file.data %}
{# The port expression a feature's flow gets for the port `ir`. #}
{% macro port_for(ir) %}{% for alias, p in app.ports | items if p.ir == ir %}{% if p.scope == "app" %}self.{{ alias | escape }}{% else %}self.make{{ alias | pascal }}(){% endif %}{% endfor %}{% endmacro %}
{% macro feature_ir(alias) %}{% for r in file.requires if r.alias == alias %}{{ r.ir }}{% endfor %}{% endmacro %}
import Observation
import SwiftUI
import SherpaRuntime{{ m.imports(file.requires) }}{% for alias, p in app.ports | items if p.module is defined %}{{ "\n" }}import {{ p.module | split("/") | last }}{% endfor %}


/// The app {{ app.name }}: its features, opened from its entry and from each other's exits, over
/// the ports it wires.
@MainActor
@Observable
public final class {{ name }}Root {
  /// An open feature.
  public enum Feature {
{% for f in c.features %}
    case {{ f.feature | camel | escape }}({{ feature_ir(f.feature) | pascal }}Flow)
{% endfor %}
  }

  /// The open features, the first at the bottom.
  public private(set) var features: [Feature] = []
{% for alias, p in app.ports | items %}
{% if p.scope == "app" %}
  private let {{ alias | escape }}: any {{ p.ir | pascal }}Port
{% else %}
  private let make{{ alias | pascal }}: @MainActor () -> any {{ p.ir | pascal }}Port
{% endif %}
{% endfor %}

  public init({% for alias, p in app.ports | items %}{% if p.scope == "app" %}{{ alias | escape }}: any {{ p.ir | pascal }}Port{% else %}{{ alias | escape }}: @escaping @MainActor () -> any {{ p.ir | pascal }}Port{% endif %}{% if not loop.last %}, {% endif %}{% endfor %}) {
{% for alias, p in app.ports | items %}
{% if p.scope == "app" %}
    self.{{ alias | escape }} = {{ alias | escape }}
{% else %}
    self.make{{ alias | pascal }} = {{ alias | escape }}
{% endif %}
{% endfor %}
  }

  /// The root over the implementations people wrote, each held to the time limits of its IR.
  public static func live(environment: SherpaEnvironment) -> {{ name }}Root {
    {{ name }}Root({% for alias, p in app.ports | items %}{{ alias | escape }}: {% if p.scope == "feature" %}{ {% endif %}{% if p.module is defined %}Timed{{ p.ir | pascal }}Port(make{{ p.ir | pascal }}(environment: environment)){% else %}Default{{ p.ir | pascal }}Port(){% endif %}{% if p.scope == "feature" %} }{% endif %}{% if not loop.last %}, {% endif %}{% endfor %})
  }

  /// Opens the app at its entry.
  public func start() async {
{% for f in c.features if c.entry.to is startingwith(f.feature ~ ".") %}
    await {{ f.feature | camel }}(entry: {{ c.entry.to[(f.feature | length) + 1:] | literal }})
{% endfor %}
  }

  /// Leaves the feature on top, back to the one below it.
  public func back() async {
    if features.count > 1 { features.removeLast() }
  }
{% for f in c.features %}
{% set fir = feature_ir(f.feature) %}

  /// A new flow of {{ f.feature }}, on top of the open features, not yet started.
  public func attach{{ f.feature | pascal }}() -> {{ fir | pascal }}Flow {
    let flow = {{ fir | pascal }}Flow({% for pf in project.files if pf.id == fir %}{% for r in pf.requires if r.kind == "port" %}{{ r.alias | escape }}: {{ port_for(r.ir) }}, {% endfor %}{% endfor %}onExit: { [weak self] exit in await self?.leave{{ f.feature | pascal }}(exit) })
    features.append(.{{ f.feature | camel | escape }}(flow))
    return flow
  }

  /// Opens {{ f.feature }} at its entry `entry`.
  public func {{ f.feature | camel }}(entry: String) async {
    _ = await attach{{ f.feature | pascal }}().enter(entry)
  }

  private func leave{{ f.feature | pascal }}(_ exit: {{ fir | pascal }}Exit) async {
{% for l in c.navigation | default([]) if l.from is startingwith(f.feature ~ ".") %}
{% for g in c.features if l.to is startingwith(g.feature ~ ".") %}
    if case .{{ l.from[(f.feature | length) + 1:] | escape }} = exit {
      await {{ g.feature | camel }}(entry: {{ l.to[(g.feature | length) + 1:] | literal }})
    }
{% endfor %}
{% endfor %}
  }
{% endfor %}
}

/// {{ app.name }} on screen: the feature on top.
public struct {{ name }}RootView: View {
  @State private var root: {{ name }}Root

  public init(root: {{ name }}Root) {
    _root = State(initialValue: root)
  }

  public var body: some View {
    Group {
      switch root.features.last {
{% for f in c.features %}
      case .{{ f.feature | camel | escape }}(let flow)?:
        {{ feature_ir(f.feature) | pascal }}FlowView(flow: flow) { _ in }
{% endfor %}
      case nil:
        ProgressView()
      }
    }
    .task { if root.features.isEmpty { await root.start() } }
  }
}
