// Generated lend.loans/screenModel/AddLoan from lend.loans@0.1.0 key 5c1d17a37750 by ios@1.0.0. Do not edit.
import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of AddLoan. Records a thing lent to one saved friend.
@MainActor
@Observable
public final class AddLoanModel: AddLoanModeling {
  public private(set) var phase: AddLoanPhase
  public private(set) var friends: [LendDomain.Friend]
  public private(set) var thing: String
  public private(set) var friend: LendDomain.Friend
  public private(set) var dueDays: Int
  public private(set) var failure: String
  public var canSave: Bool { phase == .editing && !thing.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !friend.id.isEmpty }

  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort
  private let navigate: @MainActor (LendLoansRoute) async -> Void

  public init(store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, navigate: @escaping @MainActor (LendLoansRoute) async -> Void) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
    self.navigate = navigate
    self.phase = .loading
    self.friends = []
    self.thing = ""
    self.friend = LendDomain.Friend(id: "", name: "")
    self.dueDays = 14
    self.failure = ""
  }

  public func isVisible(_ node: AddLoanNode) -> Bool {
    switch node {
    case .friendsBusy: return phase == .loading
    case .addFriendFirst: return phase == .editing && friends.isEmpty
    case .thingInput: return true
    case .friendRows: return true
    case .pickFriend: return !friends.isEmpty
    case .chosenText: return !friend.id.isEmpty
    case .dueText: return true
    case .soonerButton: return true
    case .laterButton: return true
    case .saveLoan: return true
    case .savingBusy: return phase == .saving
    case .saveError: return failure == LendLoansError.saveFailed.rawValue
    case .uncertainNote: return failure == LendLoansError.saveUncertain.rawValue
    case .reminderNote: return failure == LendLoansError.reminderFailed.rawValue
    case .friendsError: return failure == LendLoansError.loadFailed.rawValue
    case .closeForm: return phase == .editing || phase == .settled
    }
  }

  public func isEnabled(_ node: AddLoanNode) -> Bool {
    switch node {
    case .saveLoan: return canSave
    default: return true
    }
  }

  /// Whether the thing field shows its error.
  var thingHasError: Bool {
    failure == LendLoansError.invalidLoan.rawValue
  }

  public func start() async {
    await enter(.loading)
  }

  public func send(_ event: AddLoanEvent) async {
    switch (phase, event) {
    case (.loading, .friendsLoaded(let result)):
      // gotFriends
      friends = result
      await enter(.editing)
    case (.loading, .friendsFailed(let error)):
      // noFriends
      failure = error
      await enter(.settled)
    case (.editing, .thingChanged(let value)):
      // edit
      thing = value
    case (.editing, .friendPicked(let picked)):
      // pick
      friend = picked
    case (.editing, .soonerTapped):
      // sooner, or notSooner within a week
      if dueDays > 7 { dueDays -= 7 }
    case (.editing, .laterTapped):
      // later, or notLater near the year's limit
      if dueDays <= 358 { dueDays += 7 }
    case (.editing, .saveTapped):
      guard canSave else {
        // notYet
        return
      }
      // save
      failure = ""
      await enter(.saving)
      let (thing, friend, dueDays) = (self.thing, self.friend, self.dueDays)
      do throws(LendLoansError) {
        let saved = try await LendThing(store: store, reminders: reminders, clock: clock)(thing: thing, friend: friend, dueDays: dueDays)
        await send(.saved(result: saved))
      } catch {
        await send(.saveFailed(error: error.rawValue))
      }
    case (.saving, .saved):
      // finish
      await enter(.closed)
      await navigate(.closeNew)
    case (.saving, .saveFailed(let error)):
      failure = error
      if error == LendLoansError.saveFailed.rawValue || error == LendLoansError.invalidLoan.rawValue {
        // retryable
        await enter(.editing)
      } else {
        // unsure
        await enter(.settled)
      }
    case (.editing, .closeTapped), (.settled, .closeTapped):
      // close
      await enter(.closed)
      await navigate(.closeNew)
    default:
      // Ignored: the form waits for the friends or the store, or only closing is left.
      break
    }
  }

  /// Moves to `next` and runs what it runs on entry.
  private func enter(_ next: AddLoanPhase) async {
    phase = next
    if next == .loading {
      do throws(LendLoansError) {
        let result = try await LoadFriends(store: store, reminders: reminders, clock: clock)()
        await send(.friendsLoaded(result: result))
      } catch {
        await send(.friendsFailed(error: error.rawValue))
      }
    }
  }
}
