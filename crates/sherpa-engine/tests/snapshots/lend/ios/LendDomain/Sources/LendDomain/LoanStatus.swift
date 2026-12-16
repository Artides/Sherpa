// sherpa: generated lend.domain/type/LoanStatus from lend.domain@0.1.0 key 4283566b6afb by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// Where a loan is in its life.
public enum LoanStatus: String, Codable, CaseIterable, Hashable, Sendable {
  /// The thing is out and not yet due.
  case lent = "lent"
  /// The due date has come.
  case due = "due"
  /// The thing came back.
  case returned = "returned"
  /// The thing is not coming back.
  case lost = "lost"
}
