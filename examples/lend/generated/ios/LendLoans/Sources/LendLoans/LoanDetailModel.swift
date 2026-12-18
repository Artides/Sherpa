// Generated lend.loans/screenModel/LoanDetail from lend.loans@0.1.0 key 43f36e934947 by ios@1.0.0. Do not edit.
import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// The state holder of LoanDetail. One loan, with actions to mark it returned or lost.
@MainActor
@Observable
public final class LoanDetailModel: LoanDetailModeling {
  public private(set) var phase: LoanDetailPhase
  public private(set) var current: LendDomain.Loan
  public private(set) var failure: String

  private let store: any LendLoanStorePort
  private let reminders: any LendRemindersPort
  private let clock: any LendClockPort
  private let navigate: @MainActor (LendLoansRoute) async -> Void

  public init(loan: LendDomain.Loan, store: any LendLoanStorePort, reminders: any LendRemindersPort, clock: any LendClockPort, navigate: @escaping @MainActor (LendLoansRoute) async -> Void) {
    self.store = store
    self.reminders = reminders
    self.clock = clock
    self.navigate = navigate
    self.phase = .viewing
    self.current = loan
    self.failure = ""
  }

  public func isVisible(_ node: LoanDetailNode) -> Bool {
    switch node {
    case .thingText, .friendText, .lentText, .dueText, .statusText: return true
    case .noteText: return current.note != nil
    case .returnButton: return phase == .viewing
    case .lostButton: return phase == .viewing
    case .savingBusy: return phase == .saving
    case .saveError: return failure == LendLoansError.saveFailed.rawValue
    case .closedNote: return failure == LendLoansError.notOnLoan.rawValue
    case .uncertainNote: return failure == LendLoansError.saveUncertain.rawValue
    case .reminderNote: return failure == LendLoansError.reminderFailed.rawValue
    case .closeDetail: return phase != .saving
    }
  }

  public func isEnabled(_ node: LoanDetailNode) -> Bool {
    true
  }

  public func start() async {
    phase = .viewing
  }

  public func send(_ event: LoanDetailEvent) async {
    switch (phase, event) {
    case (.viewing, .returnTapped):
      // markReturned
      failure = ""
      phase = .saving
      let loan = current
      do throws(LendLoansError) {
        let result = try await ReturnLoan(store: store, reminders: reminders, clock: clock)(loan: loan)
        await send(.done(result: result))
      } catch {
        await send(.changeFailed(error: error.rawValue))
      }
    case (.viewing, .lostTapped):
      // markLost
      failure = ""
      phase = .saving
      let loan = current
      do throws(LendLoansError) {
        let result = try await LoseLoan(store: store, reminders: reminders, clock: clock)(loan: loan)
        await send(.done(result: result))
      } catch {
        await send(.changeFailed(error: error.rawValue))
      }
    case (.saving, .done):
      // finished
      phase = .closed
      await navigate(.backToList)
    case (.saving, .changeFailed(let error)):
      failure = error
      if error == LendLoansError.saveFailed.rawValue || error == LendLoansError.notOnLoan.rawValue {
        // canRetry
        phase = .viewing
      } else {
        // mustRead
        phase = .settled
      }
    case (.viewing, .closeTapped), (.settled, .closeTapped):
      // close
      phase = .closed
      await navigate(.backToList)
    default:
      // Ignored: nothing is being stored, the store is awaited, or only closing is left.
      break
    }
  }
}
