// sherpa: generated lend.domain/type/Loan from lend.domain@0.1.0 key 6873fbb4ad65 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// A thing lent to a friend.
public struct Loan: Codable, Hashable, Sendable {
  /// How the store finds the loan again; empty for a loan not yet saved.
  public var id: String
  /// What was lent, in the user's words.
  public var thing: String
  /// Who has the thing.
  public var friend: LendDomain.Friend
  /// When the thing was lent.
  public var lentOn: Date
  /// When the thing is due back.
  public var dueOn: Date
  /// Where the loan is in its life.
  public var status: LendDomain.LoanStatus
  /// Anything the user adds about the loan.
  public var note: String?

  public init(id: String, thing: String, friend: LendDomain.Friend, lentOn: Date, dueOn: Date, status: LendDomain.LoanStatus, note: String? = nil) {
    self.id = id
    self.thing = thing
    self.friend = friend
    self.lentOn = lentOn
    self.dueOn = dueOn
    self.status = status
    self.note = note
  }

  /// The value that identifies it.
  public var identity: String { id }
}
