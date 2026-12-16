// sherpa: generated lend.friends/contracts from lend.friends@0.1.0 key 5b219a79ec00 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// Where lend.friends can go. A screen asks for a route; the flow makes the move.
public enum LendFriendsRoute: Sendable, Equatable {
  /// Pushes the add screen over the list.
  case openAdd
  /// Closes the add screen; the list reloads.
  case closeAdd
}

/// How lend.friends can be left, for the app to wire.
public enum LendFriendsExit: Sendable, Equatable {
}

// MARK: - FriendList

/// The states of the screen FriendList.
public enum FriendListPhase: String, Codable, CaseIterable, Sendable {
  /// The friends are being read.
  case loading = "loading"
  /// The friends are shown.
  case ready = "ready"
  /// The friends could not be read.
  case failed = "failed"
}

/// The events of the screen FriendList.
public enum FriendListEvent: Sendable, Equatable {
  /// The friends were read.
  case loaded(result: [LendDomain.Friend])
  /// The friends could not be read.
  case loadFailed(error: String)
  /// The user adds a friend.
  case addTapped
  /// The list is shown again after the add screen closed.
  case refreshed
  /// The user tries the load again.
  case retryTapped

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func sherpaDecode(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
    case "loaded":
      guard let result = try? Wire.decode([LendDomain.Friend].self, from: with["result"]) else { return nil }
      return .loaded(result: result)
    case "loadFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .loadFailed(error: error)
    case "addTapped":
      return .addTapped
    case "refreshed":
      return .refreshed
    case "retryTapped":
      return .retryTapped
    default:
      return nil
    }
  }
}

/// The nodes of the view of FriendList, in document order. The raw value is the accessibility identifier.
public enum FriendListNode: String, CaseIterable, Sendable {
  /// The progress busy.
  case busy = "busy"
  /// The message loadError.
  case loadError = "loadError"
  /// The action retryButton.
  case retryButton = "retryButton"
  /// The list friendRows.
  case friendRows = "friendRows"
  /// The text friendName.
  case friendName = "friendName"
  /// The action addFriendButton.
  case addFriendButton = "addFriendButton"
}

/// What the state holder of FriendList gives its view and its tests.
@MainActor
public protocol FriendListModeling: AnyObject {
  /// The state the screen is in.
  var phase: FriendListPhase { get }
  /// The friends shown.
  var friends: [LendDomain.Friend] { get }
  /// Whether `node` is shown.
  func isVisible(_ node: FriendListNode) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: FriendListNode) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: FriendListEvent) async
}

extension FriendListModeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func sherpaObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in FriendListNode.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
      "fields": .object([
        "friends": Wire.json(friends),
      ]),
      "derived": .object([:]),
      "visible": .object(visible),
    ]
  }
}

// MARK: - AddFriend

/// The states of the screen AddFriend.
public enum AddFriendPhase: String, Codable, CaseIterable, Sendable {
  /// The contact picker is shown.
  case picking = "picking"
  /// The user checks or types the name.
  case typing = "typing"
  /// The friend is being stored.
  case saving = "saving"
  /// The screen is closed.
  case closed = "closed"
}

/// The events of the screen AddFriend.
public enum AddFriendEvent: Sendable, Equatable {
  /// A contact was picked.
  case picked(result: LendContacts.Picked)
  /// No contact was picked.
  case pickFailed(error: String)
  /// The user types the name.
  case nameChanged(value: String)
  /// The user saves the friend.
  case saveTapped
  /// The friend was stored.
  case saved(result: LendDomain.Friend)
  /// The save ended with an error.
  case saveFailed(error: String)
  /// The user closes the screen.
  case closeTapped

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func sherpaDecode(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
    case "picked":
      guard let result = try? Wire.decode(LendContacts.Picked.self, from: with["result"]) else { return nil }
      return .picked(result: result)
    case "pickFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .pickFailed(error: error)
    case "nameChanged":
      guard let value = try? Wire.decode(String.self, from: with["value"]) else { return nil }
      return .nameChanged(value: value)
    case "saveTapped":
      return .saveTapped
    case "saved":
      guard let result = try? Wire.decode(LendDomain.Friend.self, from: with["result"]) else { return nil }
      return .saved(result: result)
    case "saveFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .saveFailed(error: error)
    case "closeTapped":
      return .closeTapped
    default:
      return nil
    }
  }
}

/// The nodes of the view of AddFriend, in document order. The raw value is the accessibility identifier.
public enum AddFriendNode: String, CaseIterable, Sendable {
  /// The message typeNote.
  case typeNote = "typeNote"
  /// The input nameInput.
  case nameInput = "nameInput"
  /// The action saveFriend.
  case saveFriend = "saveFriend"
  /// The progress savingBusy.
  case savingBusy = "savingBusy"
  /// The message invalidNote.
  case invalidNote = "invalidNote"
  /// The message saveError.
  case saveError = "saveError"
  /// The action closeAdd.
  case closeAdd = "closeAdd"
}

/// What the state holder of AddFriend gives its view and its tests.
@MainActor
public protocol AddFriendModeling: AnyObject {
  /// The state the screen is in.
  var phase: AddFriendPhase { get }
  /// The name, picked or typed.
  var name: String { get }
  /// The contact's reference, or empty when typed.
  var contact: String { get }
  /// The error of the last attempt, if any.
  var failure: String { get }
  /// A name is given.
  var canSave: Bool { get }
  /// Whether `node` is shown.
  func isVisible(_ node: AddFriendNode) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: AddFriendNode) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: AddFriendEvent) async
}

extension AddFriendModeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func sherpaObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in AddFriendNode.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
      "fields": .object([
        "name": Wire.json(name),
        "contact": Wire.json(contact),
        "failure": Wire.json(failure),
      ]),
      "derived": .object([
        "canSave": Wire.json(canSave),
      ]),
      "visible": .object(visible),
    ]
  }
}
