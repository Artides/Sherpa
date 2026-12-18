// Generated lend.friends/useCase/addFriend from lend.friends@0.1.0 key 59cf29219193 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// Saves a friend whose name no other friend has, ignoring case.
public struct AddFriend: Sendable {
  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort) {
    self.store = store
    self.contacts = contacts
  }

  /// Runs the steps of addFriend; it fails with InvalidName, DuplicateName, SaveFailed.
  /// - readExisting (call): Reads the friends already saved.
  /// - nameIsNew (check): No saved friend has the same name, ignoring case.
  /// - makeFriend (let): The new friend, with the contact reference when there is one.
  /// - validFriend (check): The name is not blank and at most 60 characters.
  /// - storeFriend (call): Saves the new friend.
  /// - giveSaved (return): Gives the friend as stored.
  public func callAsFunction(name: String, contact: String) async throws(LendFriendsError) -> LendDomain.Friend {
    // readExisting
    let existing: [LendDomain.Friend]
    do throws(LendLoanStoreError) {
      existing = try await store.listFriends()
    } catch {
      throw LendFriendsError.saveFailed
    }
    // nameIsNew: names compared with ASCII letters folded to lower case.
    let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
    let wanted = Self.lowerASCII(trimmed)
    if existing.contains(where: { Self.lowerASCII($0.name) == wanted }) {
      throw LendFriendsError.duplicateName
    }
    // makeFriend
    let draft = contact.isEmpty
      ? LendDomain.Friend(id: "", name: trimmed)
      : LendDomain.Friend(id: "", name: trimmed, contact: contact)
    // validFriend
    if draft.brokenInvariant() != nil {
      throw LendFriendsError.invalidName
    }
    // storeFriend
    let saved: LendDomain.Friend
    do throws(LendLoanStoreError) {
      saved = try await store.saveFriend(friend: draft)
    } catch {
      throw LendFriendsError.saveFailed
    }
    // giveSaved
    return saved
  }

  /// `text` with the ASCII capitals A to Z made small; every other character kept.
  private static func lowerASCII(_ text: String) -> String {
    String(String.UnicodeScalarView(text.unicodeScalars.map { scalar in
      (65...90).contains(scalar.value) ? Unicode.Scalar(scalar.value + 32) ?? scalar : scalar
    }))
  }
}
