{% import "templates/macros.tpl" as m %}
{% set name = file.id | pascal %}
{% set nav = file.data.navigation %}
import Observation
import SwiftUI
import AppRuntime{{ m.imports(file.requires) }}

/// The screens of {{ file.id }} that are open, and the moves between them, as its navigation
/// declares them. The stack moves only through the routes of the IR.
@MainActor
@Observable
public final class {{ name }}Flow {
  /// An open screen with its state holder.
  public enum Screen {
{% for s in file.data.screens %}
    case {{ s.id | camel | escape }}({{ s.id | pascal }}Model)
{% endfor %}

    /// The screen's ID in the IR.
    public var id: String {
      switch self {
{% for s in file.data.screens %}
      case .{{ s.id | camel | escape }}: return {{ s.id | literal }}
{% endfor %}
      }
    }
  }

  /// One place of the stack: a screen, and whether it was presented over the screens below.
  public struct Entry: Identifiable {
    public let id: Int
    public let screen: Screen
    public let modal: Bool
  }

  /// The open screens, the first at the bottom.
  public private(set) var stack: [Entry] = []
  private var opened = 0
{% for r in file.requires if r.kind == "port" %}
  private let {{ r.alias | escape }}: any {{ r.ir | pascal }}Port
{% endfor %}
  private let onExit: @MainActor ({{ name }}Exit) async -> Void

  public init({{ m.ports_of(file) }}{% if m.ports_of(file) %}, {% endif %}onExit: @escaping @MainActor ({{ name }}Exit) async -> Void = { _ in }) {
{% for r in file.requires if r.kind == "port" %}
    self.{{ r.alias | escape }} = {{ r.alias | escape }}
{% endfor %}
    self.onExit = onExit
  }
{% for e in nav.entries %}

  /// Opens the feature at its entry {{ e.id }}.
  public func start{{ e.id | pascal }}({% for s in file.data.screens if s.id == e.screen %}{{ m.params(s.params | default([])) }}{% endfor %}) async {
{% for s in file.data.screens if s.id == e.screen %}
    await open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.id | escape }}, {% endfor %}modal: false)
{% endfor %}
  }
{% endfor %}
{% for s in file.data.screens %}

  /// Opens {{ s.id }} on top of the other screens.
  public func open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.type | native }}, {% endfor %}modal: Bool) async {
    let model = {{ s.id | pascal }}Model({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.id | escape }}, {% endfor %}{{ m.ports_pass(file) }}{% if m.ports_pass(file) %}, {% endif %}navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .{{ s.id | camel | escape }}(model), modal: modal))
    await model.start()
  }
{% endfor %}

  /// Makes the move a screen asked for.
  public func go(_ route: {{ name }}Route) async {
    switch route {
{% for r in nav.routes %}
{% if r.kind == "back" %}
    case .{{ r.id | escape }}:
      if !stack.isEmpty { stack.removeLast() }
{% if r.onArrive is defined %}
{% for s in file.data.screens if s.id == r.to %}
      if case .{{ s.id | camel | escape }}(let model)? = stack.last?.screen { await model.send(.{{ r.onArrive.event | escape }}) }
{% endfor %}
{% endif %}
{% else %}
{% for s in file.data.screens if s.id == r.to %}
    case .{{ r.id | escape }}{% if s.params | default([]) %}({% for p in s.params %}let {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}){% endif %}:
      await open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.id | escape }}, {% endfor %}modal: {{ "true" if r.kind == "modal" else "false" }})
{% endfor %}
{% endif %}
{% endfor %}
{% for x in nav.exits | default([]) %}
    case .{{ x.id | escape }}{% if x.params | default([]) %}({% for p in x.params %}let {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}){% endif %}:
      await onExit(.{{ x.id | escape }}{% if x.params | default([]) %}({% for p in x.params %}{{ p.id | escape }}: {{ p.id | escape }}{% if not loop.last %}, {% endif %}{% endfor %}){% endif %})
{% endfor %}
    }
  }

  /// Opens the entry `entry` when it takes no argument; false otherwise.
  public func enter(_ entry: String) async -> Bool {
    switch entry {
{% for e in nav.entries %}
{% for s in file.data.screens if s.id == e.screen and not s.params | default([]) %}
    case {{ e.id | literal }}:
      await start{{ e.id | pascal }}()
      return true
{% endfor %}
{% endfor %}
    default:
      return false
    }
  }

  /// Opens `screen` with the arguments a scenario gives; false for a screen the feature does not have.
  public func testStart(_ screen: String, _ with: JSONValue) async -> Bool {
    switch screen {
{% for s in file.data.screens %}
    case {{ s.id | literal }}:
{% if s.params | default([]) %}
      guard {% for p in s.params %}let {{ p.id | escape }} = try? Wire.decode({{ p.type | native }}.self, from: with[{{ p.id | literal }}]){% if not loop.last %}, {% endif %}{% endfor %} else { return false }
{% endif %}
      await open{{ s.id | pascal }}({% for p in s.params | default([]) %}{{ p.id | escape }}: {{ p.id | escape }}, {% endfor %}modal: false)
      return true
{% endfor %}
    default:
      return false
    }
  }

  /// Sends the event a scenario names to the screen on top; false when it has no such event.
  public func testSend(_ event: String, _ with: JSONValue) async -> Bool {
    switch stack.last?.screen {
{% for s in file.data.screens %}
    case .{{ s.id | camel | escape }}(let model)?:
      guard let e = {{ s.id | pascal }}Event.decoded(event, with) else { return false }
      await model.send(e)
      return true
{% endfor %}
    case nil:
      return false
    }
  }

  /// What a test observes after a step: the stack and the screen on top, in the vectors' terms.
  public func testObserved() -> [String: JSONValue] {
    var observed: [String: JSONValue] = ["stack": .array(stack.map { .string($0.screen.id) })]
    switch stack.last?.screen {
{% for s in file.data.screens %}
    case .{{ s.id | camel | escape }}(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string({{ s.id | literal }})
{% endfor %}
    case nil:
      // With no screen open, the flow shows nothing: the vectors record no screen, no state and
      // empty members.
      observed["screen"] = .null
      observed["state"] = .null
      observed["fields"] = .object([:])
      observed["derived"] = .object([:])
      observed["visible"] = .object([:])
    }
    return observed
  }
}

/// {{ file.id }} on screen: a navigation stack per presented layer of the flow.
public struct {{ name }}FlowView: View {
  @State private var flow: {{ name }}Flow
  private let start: @MainActor ({{ name }}Flow) async -> Void

  public init(flow: {{ name }}Flow, start: @escaping @MainActor ({{ name }}Flow) async -> Void) {
    _flow = State(initialValue: flow)
    self.start = start
  }

  public var body: some View {
    {{ name }}Layer(flow: flow, from: 0)
      .task { if flow.stack.isEmpty { await start(flow) } }
  }
}

/// The screens from `from` up to the next one presented over them.
struct {{ name }}Layer: View {
  let flow: {{ name }}Flow
  let from: Int

  private var end: Int {
    guard from < flow.stack.count else { return from }
    return flow.stack[(from + 1)...].firstIndex { $0.modal } ?? flow.stack.count
  }

  var body: some View {
    if from < flow.stack.count {
      NavigationStack(path: .constant(Array((from + 1)..<end))) {
        screen(at: from)
          .navigationDestination(for: Int.self) { index in
            screen(at: index).navigationBarBackButtonHidden(true)
          }
      }
      .sheet(isPresented: .constant(end < flow.stack.count)) {
        {{ name }}Layer(flow: flow, from: end).interactiveDismissDisabled()
      }
    }
  }

  @ViewBuilder
  private func screen(at index: Int) -> some View {
    if index < flow.stack.count {
      switch flow.stack[index].screen {
{% for s in file.data.screens %}
      case .{{ s.id | camel | escape }}(let model): {{ s.id | pascal }}View(model: model)
{% endfor %}
      }
    }
  }
}
