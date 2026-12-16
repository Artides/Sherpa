// sherpa: generated lend.loan-store/port from lend.loan-store@0.1.0 key 54d6e63e4121 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain

/// The errors of lend.loan-store. The raw value is the error's ID in the IR.
public enum LendLoanStoreError: String, Error, CaseIterable, Sendable {
  /// The store could not be read or written; nothing changed.
  case unavailable = "Unavailable"
  /// The store did not answer in time; the loan may or may not be stored.
  case timedOut = "TimedOut"
}

/// Keeps the loans and the friends on this device.
public protocol LendLoanStorePort: Sendable {
  /// Gives every stored loan.
  /// - Raises `Unavailable`, with effect none.
  func listLoans() async throws(LendLoanStoreError) -> [LendDomain.Loan]
  /// Stores a loan; a loan with an empty ID is new and gets one.
  /// - Raises `Unavailable`, with effect none.
  /// - Raises `TimedOut`, with effect unknown.
  func saveLoan(loan: LendDomain.Loan) async throws(LendLoanStoreError) -> LendDomain.Loan
  /// Gives every stored friend.
  /// - Raises `Unavailable`, with effect none.
  func listFriends() async throws(LendLoanStoreError) -> [LendDomain.Friend]
  /// Stores a friend; a friend with an empty ID is new and gets one.
  /// - Raises `Unavailable`, with effect none.
  func saveFriend(friend: LendDomain.Friend) async throws(LendLoanStoreError) -> LendDomain.Friend
}
