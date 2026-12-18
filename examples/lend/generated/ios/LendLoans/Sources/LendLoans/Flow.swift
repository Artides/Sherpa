// Generated lend.loans/flow from lend.loans@0.1.0 key 481133a26470 by ios@1.0.0. Do not edit.
import Observation
import SwiftUI
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The screens of lend.loans that are open, and the moves between them, as its navigation
/// declares them. The stack moves only through the routes of the IR.
@MainActor
@Observable
public final class LendLoansFlow {
  /// An open screen with its state holder.
  public enum Screen {
    case loanList(LoanListModel)
    case loanDetail(LoanDetailModel)
    case addLoan(AddLoanModel)

    /// The screen's ID in the IR.
    public var id: String {
      switch self {
      case .loanList: return "LoanList"
      case .loanDetail: return "LoanDetail"
      case .addLoan: return "AddLoan"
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
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort
  private let onExit: @MainActor (LendLoansExit) async -> Void

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, onExit: @escaping @MainActor (LendLoansExit) async -> Void = { _ in }) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
    self.onExit = onExit
  }

  /// Opens the feature at its entry main.
  public func startMain() async {
    await openLoanList(modal: false)
  }

  /// Opens LoanList on top of the other screens.
  public func openLoanList(modal: Bool) async {
    let model = LoanListModel(store: store, reminders: reminders, clock: clock, navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .loanList(model), modal: modal))
    await model.start()
  }

  /// Opens LoanDetail on top of the other screens.
  public func openLoanDetail(loan: LendDomain.Loan, modal: Bool) async {
    let model = LoanDetailModel(loan: loan, store: store, reminders: reminders, clock: clock, navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .loanDetail(model), modal: modal))
    await model.start()
  }

  /// Opens AddLoan on top of the other screens.
  public func openAddLoan(modal: Bool) async {
    let model = AddLoanModel(store: store, reminders: reminders, clock: clock, navigate: { [weak self] route in await self?.go(route) })
    opened += 1
    stack.append(Entry(id: opened, screen: .addLoan(model), modal: modal))
    await model.start()
  }

  /// Makes the move a screen asked for.
  public func go(_ route: LendLoansRoute) async {
    switch route {
    case .openLoan(let loan):
      await openLoanDetail(loan: loan, modal: false)
    case .openNew:
      await openAddLoan(modal: true)
    case .backToList:
      if !stack.isEmpty { stack.removeLast() }
      if case .loanList(let model)? = stack.last?.screen { await model.send(.refreshed) }
    case .closeNew:
      if !stack.isEmpty { stack.removeLast() }
      if case .loanList(let model)? = stack.last?.screen { await model.send(.refreshed) }
    case .openFriends:
      await onExit(.openFriends)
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
    case "LoanList":
      await openLoanList(modal: false)
      return true
    case "LoanDetail":
      guard let loan = try? Wire.decode(LendDomain.Loan.self, from: with["loan"]) else { return false }
      await openLoanDetail(loan: loan, modal: false)
      return true
    case "AddLoan":
      await openAddLoan(modal: false)
      return true
    default:
      return false
    }
  }

  /// Sends the event a scenario names to the screen on top; false when it has no such event.
  public func testSend(_ event: String, _ with: JSONValue) async -> Bool {
    switch stack.last?.screen {
    case .loanList(let model)?:
      guard let e = LoanListEvent.decoded(event, with) else { return false }
      await model.send(e)
      return true
    case .loanDetail(let model)?:
      guard let e = LoanDetailEvent.decoded(event, with) else { return false }
      await model.send(e)
      return true
    case .addLoan(let model)?:
      guard let e = AddLoanEvent.decoded(event, with) else { return false }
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
    case .loanList(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string("LoanList")
    case .loanDetail(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string("LoanDetail")
    case .addLoan(let model)?:
      observed.merge(model.testObserved()) { a, _ in a }
      observed["screen"] = .string("AddLoan")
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

/// lend.loans on screen: a navigation stack per presented layer of the flow.
public struct LendLoansFlowView: View {
  @State private var flow: LendLoansFlow
  private let start: @MainActor (LendLoansFlow) async -> Void

  public init(flow: LendLoansFlow, start: @escaping @MainActor (LendLoansFlow) async -> Void) {
    _flow = State(initialValue: flow)
    self.start = start
  }

  public var body: some View {
    LendLoansLayer(flow: flow, from: 0)
      .task { if flow.stack.isEmpty { await start(flow) } }
  }
}

/// The screens from `from` up to the next one presented over them.
struct LendLoansLayer: View {
  let flow: LendLoansFlow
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
        LendLoansLayer(flow: flow, from: end).interactiveDismissDisabled()
      }
    }
  }

  @ViewBuilder
  private func screen(at index: Int) -> some View {
    if index < flow.stack.count {
      switch flow.stack[index].screen {
      case .loanList(let model): LoanListView(model: model)
      case .loanDetail(let model): LoanDetailView(model: model)
      case .addLoan(let model): AddLoanView(model: model)
      }
    }
  }
}
