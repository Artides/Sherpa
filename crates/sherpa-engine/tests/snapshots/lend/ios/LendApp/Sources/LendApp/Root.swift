// sherpa: generated lend.app/root from lend.app@0.1.0 key 08a355aba06d by ios@1.0.0. Do not edit.
import Observation
import SwiftUI
import SherpaRuntime
import LendLoans
import LendFriends
import LendLoanStore
import LendReminders
import LendContacts
import LendClock
import Clock
import Contacts
import Reminders
import LoanStore

/// The app Lend: its features, opened from its entry and from each other's exits, over
/// the ports it wires.
@MainActor
@Observable
public final class LendAppRoot {
  /// An open feature.
  public enum Feature {
    case loans(LendLoansFlow)
    case friends(LendFriendsFlow)
  }

  /// The open features, the first at the bottom.
  public private(set) var features: [Feature] = []
  private let clock: any LendClockPort
  private let makeContacts: @MainActor () -> any LendContactsPort
  private let reminders: any LendRemindersPort
  private let store: any LendLoanStorePort

  public init(clock: any LendClockPort, contacts: @escaping @MainActor () -> any LendContactsPort, reminders: any LendRemindersPort, store: any LendLoanStorePort) {
    self.clock = clock
    self.makeContacts = contacts
    self.reminders = reminders
    self.store = store
  }

  /// The root over the implementations people wrote, each held to the time limits of its IR.
  public static func live(environment: SherpaEnvironment) -> LendAppRoot {
    LendAppRoot(clock: TimedLendClockPort(makeLendClock(environment: environment)), contacts: { TimedLendContactsPort(makeLendContacts(environment: environment)) }, reminders: TimedLendRemindersPort(makeLendReminders(environment: environment)), store: TimedLendLoanStorePort(makeLendLoanStore(environment: environment)))
  }

  /// Opens the app at its entry.
  public func start() async {
    await loans(entry: "main")
  }

  /// Leaves the feature on top, back to the one below it.
  public func back() async {
    if features.count > 1 { features.removeLast() }
  }

  /// A new flow of loans, on top of the open features, not yet started.
  public func attachLoans() -> LendLoansFlow {
    let flow = LendLoansFlow(store: self.store, reminders: self.reminders, clock: self.clock, onExit: { [weak self] exit in await self?.leaveLoans(exit) })
    features.append(.loans(flow))
    return flow
  }

  /// Opens loans at its entry `entry`.
  public func loans(entry: String) async {
    _ = await attachLoans().enter(entry)
  }

  private func leaveLoans(_ exit: LendLoansExit) async {
    if case .openFriends = exit {
      await friends(entry: "main")
    }
  }

  /// A new flow of friends, on top of the open features, not yet started.
  public func attachFriends() -> LendFriendsFlow {
    let flow = LendFriendsFlow(store: self.store, contacts: self.makeContacts(), onExit: { [weak self] exit in await self?.leaveFriends(exit) })
    features.append(.friends(flow))
    return flow
  }

  /// Opens friends at its entry `entry`.
  public func friends(entry: String) async {
    _ = await attachFriends().enter(entry)
  }

  private func leaveFriends(_ exit: LendFriendsExit) async {
  }
}

/// Lend on screen: the feature on top.
public struct LendAppRootView: View {
  @State private var root: LendAppRoot

  public init(root: LendAppRoot) {
    _root = State(initialValue: root)
  }

  public var body: some View {
    Group {
      switch root.features.last {
      case .loans(let flow)?:
        LendLoansFlowView(flow: flow) { _ in }
      case .friends(let flow)?:
        LendFriendsFlowView(flow: flow) { _ in }
      case nil:
        ProgressView()
      }
    }
    .task { if root.features.isEmpty { await root.start() } }
  }
}
