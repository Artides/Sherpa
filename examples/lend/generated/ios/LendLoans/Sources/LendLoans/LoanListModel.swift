// Generated lend.loans/screenModel/LoanList from lend.loans@0.1.0 key aa8492903a79 by ios@1.0.0. Do not edit.
import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of LoanList. The loans that are lent or due, due ones first.
@MainActor
@Observable
public final class LoanListModel: LoanListModeling {
  public private(set) var phase: LoanListPhase
  public private(set) var loans: [LendDomain.Loan]
  public private(set) var failure: String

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
    self.loans = []
    self.failure = ""
  }

  public func isVisible(_ node: LoanListNode) -> Bool {
    switch node {
    case .busy: return phase == .loading
    case .loadError: return phase == .failed
    case .retryButton: return phase == .failed
    case .noLoans: return phase == .ready && loans.isEmpty
    case .loanRows: return true
    case .loanRow: return !loans.isEmpty
    case .dueBadge: return loans.contains { $0.status == .due }
    case .openLoanButton: return !loans.isEmpty
    case .newLoanButton: return phase == .ready
    case .friendsButton: return phase == .ready
    }
  }

  public func isEnabled(_ node: LoanListNode) -> Bool {
    true
  }

  public func start() async {
    await enter(.loading)
  }

  public func send(_ event: LoanListEvent) async {
    switch (phase, event) {
    case (.loading, .loaded(let result)):
      // gotLoans
      loans = result
      await enter(.ready)
    case (.loading, .loadFailed(let error)):
      // noLoans
      failure = error
      await enter(.failed)
    case (.ready, .openTapped(let loan)):
      // openOne
      await enter(.ready)
      await navigate(.openLoan(loan: loan))
    case (.ready, .newTapped):
      // newOne
      await enter(.ready)
      await navigate(.openNew)
    case (.ready, .refreshed), (.failed, .refreshed):
      // reload
      await enter(.loading)
    case (.failed, .retryTapped):
      // retry
      await enter(.loading)
    case (.ready, .friendsTapped):
      // toFriends
      await enter(.ready)
      await navigate(.openFriends)
    default:
      // Ignored: the list waits for the store, nothing is being read, or only a retry is offered.
      break
    }
  }

  /// Moves to `next` and runs what it runs on entry.
  private func enter(_ next: LoanListPhase) async {
    phase = next
    if next == .loading {
      do throws(LendLoansError) {
        let result = try await LoadLoans(store: store, reminders: reminders, clock: clock)()
        await send(.loaded(result: result))
      } catch {
        await send(.loadFailed(error: error.rawValue))
      }
    }
  }
}
