// sherpa: generated lend.loans/featureErrors from lend.loans@0.1.0 key 838625480cba by ios@1.0.0. Do not edit.
import Foundation

/// The errors of lend.loans, as its use cases give them. The raw value is the error's ID in the IR.
public enum LendLoansError: String, Error, CaseIterable, Sendable {
  /// The store could not be read.
  case loadFailed = "LoadFailed"
  /// The thing has no name or the due date is out of range.
  case invalidLoan = "InvalidLoan"
  /// The store refused the save; nothing changed.
  case saveFailed = "SaveFailed"
  /// The store did not answer in time; the loan may or may not be stored.
  case saveUncertain = "SaveUncertain"
  /// The loan was already returned or lost.
  case notOnLoan = "NotOnLoan"
  /// The loan was saved but its reminder could not be changed.
  case reminderFailed = "ReminderFailed"

  /// How the person deals with it: `retry`, `correct` or `acknowledge`.
  public var handling: String {
    switch self {
    case .loadFailed: return "retry"
    case .invalidLoan: return "correct"
    case .saveFailed: return "retry"
    case .saveUncertain: return "acknowledge"
    case .notOnLoan: return "acknowledge"
    case .reminderFailed: return "acknowledge"
    }
  }

  /// Where it is shown: `blocking`, `notice` or `field`.
  public var surface: String {
    switch self {
    case .loadFailed: return "blocking"
    case .invalidLoan: return "field"
    case .saveFailed: return "notice"
    case .saveUncertain: return "blocking"
    case .notOnLoan: return "notice"
    case .reminderFailed: return "notice"
    }
  }

  /// The key of the text the person reads.
  public var message: String {
    switch self {
    case .loadFailed: return "loadFailed"
    case .invalidLoan: return "thingMissing"
    case .saveFailed: return "saveFailed"
    case .saveUncertain: return "saveUncertain"
    case .notOnLoan: return "alreadyClosed"
    case .reminderFailed: return "reminderFailed"
    }
  }
}
