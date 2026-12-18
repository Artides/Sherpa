// Generated lend.loans/contracts from lend.loans@0.1.0 key 31c6d852e736 by ios@1.0.0. Do not edit.
import Foundation
import AppRuntime
import LendDomain
import LendLoanStore
import LendReminders
import LendClock

/// Where lend.loans can go. A screen asks for a route; the flow makes the move.
public enum LendLoansRoute: Sendable, Equatable {
  /// Pushes the loan's detail over the list.
  case openLoan(loan: LendDomain.Loan)
  /// Presents the lend form over the list.
  case openNew
  /// Closes the detail; the list reloads.
  case backToList
  /// Closes the form; the list reloads.
  case closeNew
  /// Leaves the feature through its exit openFriends.
  case openFriends
}

/// How lend.loans can be left, for the app to wire.
public enum LendLoansExit: Sendable, Equatable {
  /// Hands over to the friends feature.
  case openFriends
}

// MARK: - LoanList

/// The states of the screen LoanList.
public enum LoanListPhase: String, Codable, CaseIterable, Sendable {
  /// The loans are being read.
  case loading = "loading"
  /// The loans are shown.
  case ready = "ready"
  /// The loans could not be read.
  case failed = "failed"
}

/// The events of the screen LoanList.
public enum LoanListEvent: Sendable, Equatable {
  /// The loans were read.
  case loaded(result: [LendDomain.Loan])
  /// The loans could not be read.
  case loadFailed(error: String)
  /// The list is shown again after another screen closed.
  case refreshed
  /// The user opens a loan.
  case openTapped(loan: LendDomain.Loan)
  /// The user starts a new loan.
  case newTapped
  /// The user tries the load again.
  case retryTapped
  /// The user opens the friends.
  case friendsTapped

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func decoded(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
    case "loaded":
      guard let result = try? Wire.decode([LendDomain.Loan].self, from: with["result"]) else { return nil }
      return .loaded(result: result)
    case "loadFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .loadFailed(error: error)
    case "refreshed":
      return .refreshed
    case "openTapped":
      guard let loan = try? Wire.decode(LendDomain.Loan.self, from: with["loan"]) else { return nil }
      return .openTapped(loan: loan)
    case "newTapped":
      return .newTapped
    case "retryTapped":
      return .retryTapped
    case "friendsTapped":
      return .friendsTapped
    default:
      return nil
    }
  }
}

/// The nodes of the view of LoanList, in document order. The raw value is the accessibility identifier.
public enum LoanListNode: String, CaseIterable, Sendable {
  /// The progress busy.
  case busy = "busy"
  /// The message loadError.
  case loadError = "loadError"
  /// The action retryButton.
  case retryButton = "retryButton"
  /// The message noLoans.
  case noLoans = "noLoans"
  /// The list loanRows.
  case loanRows = "loanRows"
  /// The text loanRow.
  case loanRow = "loanRow"
  /// The text dueBadge.
  case dueBadge = "dueBadge"
  /// The action openLoanButton.
  case openLoanButton = "openLoanButton"
  /// The action newLoanButton.
  case newLoanButton = "newLoanButton"
  /// The action friendsButton.
  case friendsButton = "friendsButton"
}

/// What the state holder of LoanList gives its view and its tests.
@MainActor
public protocol LoanListModeling: AnyObject {
  /// The state the screen is in.
  var phase: LoanListPhase { get }
  /// The open loans shown.
  var loans: [LendDomain.Loan] { get }
  /// The error of the last load, if any.
  var failure: String { get }
  /// Whether `node` is shown.
  func isVisible(_ node: LoanListNode) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: LoanListNode) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: LoanListEvent) async
}

extension LoanListModeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func testObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in LoanListNode.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
      "fields": .object([
        "loans": Wire.json(loans),
        "failure": Wire.json(failure),
      ]),
      "derived": .object([:]),
      "visible": .object(visible),
    ]
  }
}

// MARK: - LoanDetail

/// The states of the screen LoanDetail.
public enum LoanDetailPhase: String, Codable, CaseIterable, Sendable {
  /// The loan is shown.
  case viewing = "viewing"
  /// The change is being stored; while it's saving, both buttons are off.
  case saving = "saving"
  /// The change ended in a way the user must read before closing.
  case settled = "settled"
  /// The screen is closed.
  case closed = "closed"
}

/// The events of the screen LoanDetail.
public enum LoanDetailEvent: Sendable, Equatable {
  /// The user marks the loan returned.
  case returnTapped
  /// The user marks the loan lost.
  case lostTapped
  /// The change was stored.
  case done(result: LendDomain.Loan)
  /// The change ended with an error.
  case changeFailed(error: String)
  /// The user closes the screen.
  case closeTapped

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func decoded(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
    case "returnTapped":
      return .returnTapped
    case "lostTapped":
      return .lostTapped
    case "done":
      guard let result = try? Wire.decode(LendDomain.Loan.self, from: with["result"]) else { return nil }
      return .done(result: result)
    case "changeFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .changeFailed(error: error)
    case "closeTapped":
      return .closeTapped
    default:
      return nil
    }
  }
}

/// The nodes of the view of LoanDetail, in document order. The raw value is the accessibility identifier.
public enum LoanDetailNode: String, CaseIterable, Sendable {
  /// The text thingText.
  case thingText = "thingText"
  /// The text friendText.
  case friendText = "friendText"
  /// The text lentText.
  case lentText = "lentText"
  /// The text dueText.
  case dueText = "dueText"
  /// The text statusText.
  case statusText = "statusText"
  /// The text noteText.
  case noteText = "noteText"
  /// The action returnButton.
  case returnButton = "returnButton"
  /// The action lostButton.
  case lostButton = "lostButton"
  /// The progress savingBusy.
  case savingBusy = "savingBusy"
  /// The message saveError.
  case saveError = "saveError"
  /// The message closedNote.
  case closedNote = "closedNote"
  /// The message uncertainNote.
  case uncertainNote = "uncertainNote"
  /// The message reminderNote.
  case reminderNote = "reminderNote"
  /// The action closeDetail.
  case closeDetail = "closeDetail"
}

/// What the state holder of LoanDetail gives its view and its tests.
@MainActor
public protocol LoanDetailModeling: AnyObject {
  /// The state the screen is in.
  var phase: LoanDetailPhase { get }
  /// The loan as last saved.
  var current: LendDomain.Loan { get }
  /// The error of the last action, if any.
  var failure: String { get }
  /// Whether `node` is shown.
  func isVisible(_ node: LoanDetailNode) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: LoanDetailNode) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: LoanDetailEvent) async
}

extension LoanDetailModeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func testObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in LoanDetailNode.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
      "fields": .object([
        "current": Wire.json(current),
        "failure": Wire.json(failure),
      ]),
      "derived": .object([:]),
      "visible": .object(visible),
    ]
  }
}

// MARK: - AddLoan

/// The states of the screen AddLoan.
public enum AddLoanPhase: String, Codable, CaseIterable, Sendable {
  /// The friends are being read.
  case loading = "loading"
  /// The user fills the form.
  case editing = "editing"
  /// The loan is being stored.
  case saving = "saving"
  /// The save ended in a way the user must read before closing.
  case settled = "settled"
  /// The form is closed.
  case closed = "closed"
}

/// The events of the screen AddLoan.
public enum AddLoanEvent: Sendable, Equatable {
  /// The friends were read.
  case friendsLoaded(result: [LendDomain.Friend])
  /// The friends could not be read.
  case friendsFailed(error: String)
  /// The user types what is lent.
  case thingChanged(value: String)
  /// The user picks a friend.
  case friendPicked(picked: LendDomain.Friend)
  /// The due date moves a week earlier.
  case soonerTapped
  /// The due date moves a week later.
  case laterTapped
  /// The user saves the loan.
  case saveTapped
  /// The loan was stored.
  case saved(result: LendDomain.Loan)
  /// The save ended with an error.
  case saveFailed(error: String)
  /// The user closes the form.
  case closeTapped

  /// The event a scenario names, with its arguments decoded; nil for a name the screen does not have.
  public static func decoded(_ name: String, _ with: JSONValue) -> Self? {
    switch name {
    case "friendsLoaded":
      guard let result = try? Wire.decode([LendDomain.Friend].self, from: with["result"]) else { return nil }
      return .friendsLoaded(result: result)
    case "friendsFailed":
      guard let error = try? Wire.decode(String.self, from: with["error"]) else { return nil }
      return .friendsFailed(error: error)
    case "thingChanged":
      guard let value = try? Wire.decode(String.self, from: with["value"]) else { return nil }
      return .thingChanged(value: value)
    case "friendPicked":
      guard let picked = try? Wire.decode(LendDomain.Friend.self, from: with["picked"]) else { return nil }
      return .friendPicked(picked: picked)
    case "soonerTapped":
      return .soonerTapped
    case "laterTapped":
      return .laterTapped
    case "saveTapped":
      return .saveTapped
    case "saved":
      guard let result = try? Wire.decode(LendDomain.Loan.self, from: with["result"]) else { return nil }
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

/// The nodes of the view of AddLoan, in document order. The raw value is the accessibility identifier.
public enum AddLoanNode: String, CaseIterable, Sendable {
  /// The progress friendsBusy.
  case friendsBusy = "friendsBusy"
  /// The message addFriendFirst.
  case addFriendFirst = "addFriendFirst"
  /// The input thingInput.
  case thingInput = "thingInput"
  /// The list friendRows.
  case friendRows = "friendRows"
  /// The action pickFriend.
  case pickFriend = "pickFriend"
  /// The text chosenText.
  case chosenText = "chosenText"
  /// The text dueText.
  case dueText = "dueText"
  /// The action soonerButton.
  case soonerButton = "soonerButton"
  /// The action laterButton.
  case laterButton = "laterButton"
  /// The action saveLoan.
  case saveLoan = "saveLoan"
  /// The progress savingBusy.
  case savingBusy = "savingBusy"
  /// The message saveError.
  case saveError = "saveError"
  /// The message uncertainNote.
  case uncertainNote = "uncertainNote"
  /// The message reminderNote.
  case reminderNote = "reminderNote"
  /// The message friendsError.
  case friendsError = "friendsError"
  /// The action closeForm.
  case closeForm = "closeForm"
}

/// What the state holder of AddLoan gives its view and its tests.
@MainActor
public protocol AddLoanModeling: AnyObject {
  /// The state the screen is in.
  var phase: AddLoanPhase { get }
  /// The saved friends to choose from.
  var friends: [LendDomain.Friend] { get }
  /// What is lent, as typed.
  var thing: String { get }
  /// The friend chosen; empty ID until one is chosen.
  var friend: LendDomain.Friend { get }
  /// Two weeks unless changed.
  var dueDays: Int { get }
  /// The error of the last save, if any.
  var failure: String { get }
  /// A thing is named and a friend chosen.
  var canSave: Bool { get }
  /// Whether `node` is shown.
  func isVisible(_ node: AddLoanNode) -> Bool
  /// Whether `node` can be used.
  func isEnabled(_ node: AddLoanNode) -> Bool
  /// Enters the initial state and runs what it runs on entry, to the end.
  func start() async
  /// Handles one event to the end: assignments, use cases and their result events, navigation.
  func send(_ event: AddLoanEvent) async
}

extension AddLoanModeling {
  /// What a test observes of the screen, in the vectors' terms.
  public func testObserved() -> [String: JSONValue] {
    var visible: [String: JSONValue] = [:]
    for node in AddLoanNode.allCases where isVisible(node) {
      visible[node.rawValue] = .bool(isEnabled(node))
    }
    return [
      "state": .string(phase.rawValue),
      "fields": .object([
        "friends": Wire.json(friends),
        "thing": Wire.json(thing),
        "friend": Wire.json(friend),
        "dueDays": Wire.json(dueDays),
        "failure": Wire.json(failure),
      ]),
      "derived": .object([
        "canSave": Wire.json(canSave),
      ]),
      "visible": .object(visible),
    ]
  }
}
