// Generated lend.friends/flow from lend.friends@0.1.0 key b6a4e377e4ca by ios@1.0.0. Do not edit.
import Observation
import SwiftUI
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// The screens of lend.friends that are open, and the moves between them, as its navigation
/// declares them. The stack moves only through the routes of the IR.
@MainActor
@Observable
public final class LendFriendsFlow {
  /// An open screen with its state holder.
  public enum Screen {
    case friendList(FriendListModel)
    case addFriend(AddFriendModel)

    /// The screen's ID in the IR.
    public var id: String {
      switch self {
      case .friendList: return "FriendList"
      case .addFriend: return "AddFriend"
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
  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort
  private let onExit: @MainActor (LendFriendsExit) async -> Void

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort, onExit: @escaping @MainActor (LendFriendsExit) async -> Void = { _ in }) {
    self.store = store
    self.contacts = contacts
    self.onExit = onExit
  }

  /// Opens the feature at its entry main.
  public func startMain() async {
    await openFriendList(modal: false)
  }

  /// Opens FriendList on top of the other screens.
  public func openFriendList(modal: Bool) async {
    let model = FriendListModel(store: store, contacts: contacts, navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .friendList(model), modal: modal))
    await model.start()
  }

  /// Opens AddFriend on top of the other screens.
  public func openAddFriend(modal: Bool) async {
    let model = AddFriendModel(store: store, contacts: contacts, navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .addFriend(model), modal: modal))
    await model.start()
  }

  /// Makes the move a screen asked for.
  public func go(_ route: LendFriendsRoute) async {
    switch route {
    case .openAdd:
      await openAddFriend(modal: false)
    case .closeAdd:
      if !stack.isEmpty { stack.removeLast() }
      if case .friendList(let model)? = stack.last?.screen { await model.send(.refreshed) }
    }
  }

  /// Opens the entry `entry` when it takes no argument; false otherwise.
  public func enter(_ entry: String) async -> Bool {
    switch entry {
    case "main":
      await startMain()
      return true
    default:
      return false
    }
  }

  /// Opens `screen` with the arguments a scenario gives; false for a screen the feature does not have.
  public func testStart(_ screen: String, _ with: JSONValue) async -> Bool {
    switch screen {
    case "FriendList":
      await openFriendList(modal: false)
      return true
    case "AddFriend":
      await openAddFriend(modal: false)
      return true
    default:
      return false
    }
  }

  /// Sends the event a scenario names to the screen on top; false when it has no such event.
  public func testSend(_ event: String, _ with: JSONValue) async -> Bool {
    switch stack.last?.screen {
    case .friendList(let model)?:
      guard let e = FriendListEvent.decoded(event, with) else { return false }
      await model.send(e)
      return true
    case .addFriend(let model)?:
      guard let e = AddFriendEvent.decoded(event, with) else { return false }
      await model.send(e)
      return true
    case nil:
      return false
    }
  }

  /// What a test observes after a step: the stack and the screen on top, in the vectors' terms.
  public func testObserved() -> [String: JSONValue] {
    var observed: [String: JSONValue] = ["stack": .array(stack.map { .string($0.screen.id) })]
    switch stack.last?.screen {
    case .friendList(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string("FriendList")
    case .addFriend(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string("AddFriend")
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

/// lend.friends on screen: a navigation stack per presented layer of the flow.
public struct LendFriendsFlowView: View {
  @State private var flow: LendFriendsFlow
  private let start: @MainActor (LendFriendsFlow) async -> Void

  public init(flow: LendFriendsFlow, start: @escaping @MainActor (LendFriendsFlow) async -> Void) {
    _flow = State(initialValue: flow)
    self.start = start
  }

  public var body: some View {
    LendFriendsLayer(flow: flow, from: 0)
      .task { if flow.stack.isEmpty { await start(flow) } }
  }
}

/// The screens from `from` up to the next one presented over them.
struct LendFriendsLayer: View {
  let flow: LendFriendsFlow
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
        LendFriendsLayer(flow: flow, from: end).interactiveDismissDisabled()
      }
    }
  }

  @ViewBuilder
  private func screen(at index: Int) -> some View {
    if index < flow.stack.count {
      switch flow.stack[index].screen {
      case .friendList(let model): FriendListView(model: model)
      case .addFriend(let model): AddFriendView(model: model)
      }
    }
  }
}
