// sherpa: generated lend.loan-store/timed from lend.loan-store@0.1.0 key 312e854fb4b2 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain

/// lend.loan-store with the time limits of the IR: a call that takes longer than its limit gives the
/// error the IR names for it.
public struct TimedLendLoanStorePort: LendLoanStorePort {
  private let wrapped: any LendLoanStorePort

  public init(_ wrapped: any LendLoanStorePort) {
    self.wrapped = wrapped
  }

  public func listLoans() async throws(LendLoanStoreError) -> [LendDomain.Loan] {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 5000, onTimeout: LendLoanStoreError.unavailable) { () async throws(LendLoanStoreError) -> [LendDomain.Loan] in
      try await wrapped.listLoans()
    }
  }

  public func saveLoan(loan: LendDomain.Loan) async throws(LendLoanStoreError) -> LendDomain.Loan {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 5000, onTimeout: LendLoanStoreError.timedOut) { () async throws(LendLoanStoreError) -> LendDomain.Loan in
      try await wrapped.saveLoan(loan: loan)
    }
  }

  public func listFriends() async throws(LendLoanStoreError) -> [LendDomain.Friend] {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 5000, onTimeout: LendLoanStoreError.unavailable) { () async throws(LendLoanStoreError) -> [LendDomain.Friend] in
      try await wrapped.listFriends()
    }
  }

  public func saveFriend(friend: LendDomain.Friend) async throws(LendLoanStoreError) -> LendDomain.Friend {
    let wrapped = self.wrapped
    return try await withTimeout(milliseconds: 5000, onTimeout: LendLoanStoreError.unavailable) { () async throws(LendLoanStoreError) -> LendDomain.Friend in
      try await wrapped.saveFriend(friend: friend)
    }
  }
}
