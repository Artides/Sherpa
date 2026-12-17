// Generated lend.reminders/fake from lend.reminders@0.1.0 key 5b5a02ac7091 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime
import AppTesting
import LendReminders
import LendDomain

/// lend.reminders answered by a scenario's script: each call takes the answer the vectors recorded
/// for it, under the alias the feature gives the port.
public struct FakeLendRemindersPort: LendRemindersPort {
  private let script: Script
  private let alias: String

  public init(script: Script, alias: String) {
    self.script = script
    self.alias = alias
  }

  public func schedule(loan: LendDomain.Loan) async throws(LendRemindersError) -> Bool {
    let answer = await script.answer(alias + ".schedule", with: [
      "loan": Wire.json(loan),
    ])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: Bool.self)
    case .fails(let id):
      guard let error = LendRemindersError(rawValue: id) else { fatalError("schedule does not raise \(id)") }
      throw error
    }
  }

  public func cancel(loanId: String) async throws(LendRemindersError) -> Void {
    let answer = await script.answer(alias + ".cancel", with: [
      "loanId": Wire.json(loanId),
    ])
    switch answer {
    case .returns:
      return
    case .fails(let id):
      guard let error = LendRemindersError(rawValue: id) else { fatalError("cancel does not raise \(id)") }
      throw error
    }
  }
}
