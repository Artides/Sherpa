// sherpa: generated lend.loan-store/fake from lend.loan-store@0.1.0 key d4c1c23cc05d by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import SherpaTesting
import LendLoanStore
import LendDomain

/// lend.loan-store answered by a scenario's script: each call takes the answer the vectors recorded
/// for it, under the alias the feature gives the port.
public struct FakeLendLoanStorePort: LendLoanStorePort {
  private let script: Script
  private let alias: String

  public init(script: Script, alias: String) {
    self.script = script
    self.alias = alias
  }

  public func listLoans() async throws(LendLoanStoreError) -> [LendDomain.Loan] {
    let answer = await script.answer(alias + ".listLoans", with: [:])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: [LendDomain.Loan].self)
    case .fails(let id):
      guard let error = LendLoanStoreError(rawValue: id) else { fatalError("sherpa: listLoans does not raise \(id)") }
      throw error
    }
  }

  public func saveLoan(loan: LendDomain.Loan) async throws(LendLoanStoreError) -> LendDomain.Loan {
    let answer = await script.answer(alias + ".saveLoan", with: [
      "loan": Wire.json(loan),
    ])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: LendDomain.Loan.self)
    case .fails(let id):
      guard let error = LendLoanStoreError(rawValue: id) else { fatalError("sherpa: saveLoan does not raise \(id)") }
      throw error
    }
  }

  public func listFriends() async throws(LendLoanStoreError) -> [LendDomain.Friend] {
    let answer = await script.answer(alias + ".listFriends", with: [:])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: [LendDomain.Friend].self)
    case .fails(let id):
      guard let error = LendLoanStoreError(rawValue: id) else { fatalError("sherpa: listFriends does not raise \(id)") }
      throw error
    }
  }

  public func saveFriend(friend: LendDomain.Friend) async throws(LendLoanStoreError) -> LendDomain.Friend {
    let answer = await script.answer(alias + ".saveFriend", with: [
      "friend": Wire.json(friend),
    ])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: LendDomain.Friend.self)
    case .fails(let id):
      guard let error = LendLoanStoreError(rawValue: id) else { fatalError("sherpa: saveFriend does not raise \(id)") }
      throw error
    }
  }
}
