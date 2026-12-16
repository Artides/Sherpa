// sherpa: generated lend.loans/strings from lend.loans@0.1.0 key c93588b4cce3 by ios@1.0.0. Do not edit.
import Foundation

/// The texts of lend.loans, by key. The words are in the string table of each language.
public enum LendLoansStrings {
  /// Shown on the lend form when no friend is saved.
  public static var addFriendFirst: String { String(localized: "addFriendFirst", bundle: .module) }
  /// Shown when a loan was already returned or lost.
  public static var alreadyClosed: String { String(localized: "alreadyClosed", bundle: .module) }
  /// Closes a screen.
  public static var close: String { String(localized: "close", bundle: .module) }
  /// Marks a loan that is due.
  public static var dueBadge: String { String(localized: "dueBadge", bundle: .module) }
  /// How many days until the thing is due.
  public static func dueIn(days: String) -> String {
    String(format: String(localized: "dueIn", bundle: .module), days)
  }
  /// The due date of a loan.
  public static func dueOn(date: String) -> String {
    String(format: String(localized: "dueOn", bundle: .module), date)
  }
  /// Opens the friends.
  public static var friends: String { String(localized: "friends", bundle: .module) }
  /// Moves the due date a week later.
  public static var later: String { String(localized: "later", bundle: .module) }
  /// The date a loan was made.
  public static func lentOn(date: String) -> String {
    String(format: String(localized: "lentOn", bundle: .module), date)
  }
  /// Shown when the store could not be read.
  public static var loadFailed: String { String(localized: "loadFailed", bundle: .module) }
  /// Read aloud while something loads.
  public static var loading: String { String(localized: "loading", bundle: .module) }
  /// One loan in the list.
  public static func loanRow(thing: String, friend: String) -> String {
    String(format: String(localized: "loanRow", bundle: .module), thing, friend)
  }
  /// Title of the loan list.
  public static var loansTitle: String { String(localized: "loansTitle", bundle: .module) }
  /// Title of a loan's detail.
  public static var loanTitle: String { String(localized: "loanTitle", bundle: .module) }
  /// Marks a loan lost.
  public static var markLost: String { String(localized: "markLost", bundle: .module) }
  /// Marks a loan returned.
  public static var markReturned: String { String(localized: "markReturned", bundle: .module) }
  /// Starts a new loan.
  public static var newLoan: String { String(localized: "newLoan", bundle: .module) }
  /// Title of the lend form.
  public static var newLoanTitle: String { String(localized: "newLoanTitle", bundle: .module) }
  /// Shown when nothing is lent.
  public static var noLoans: String { String(localized: "noLoans", bundle: .module) }
  /// Opens a loan.
  public static var `open`: String { String(localized: "open", bundle: .module) }
  /// Chooses a friend on the lend form.
  public static var pickFriend: String { String(localized: "pickFriend", bundle: .module) }
  /// Read aloud for a friend on the lend form.
  public static func pickFriendLabel(name: String) -> String {
    String(format: String(localized: "pickFriendLabel", bundle: .module), name)
  }
  /// Shown when the reminder could not be changed.
  public static var reminderFailed: String { String(localized: "reminderFailed", bundle: .module) }
  /// Tries again.
  public static var retry: String { String(localized: "retry", bundle: .module) }
  /// Saves the loan.
  public static var save: String { String(localized: "save", bundle: .module) }
  /// Shown when a save failed and nothing changed.
  public static var saveFailed: String { String(localized: "saveFailed", bundle: .module) }
  /// Shown when the store did not say whether the loan was saved.
  public static var saveUncertain: String { String(localized: "saveUncertain", bundle: .module) }
  /// Read aloud while a loan is stored.
  public static var saving: String { String(localized: "saving", bundle: .module) }
  /// Moves the due date a week earlier.
  public static var sooner: String { String(localized: "sooner", bundle: .module) }
  /// The status of a loan.
  public static func status(status: String) -> String {
    String(format: String(localized: "status", bundle: .module), status)
  }
  /// Label of the field for what is lent.
  public static var thingLabel: String { String(localized: "thingLabel", bundle: .module) }
  /// Shown when what is lent has no name.
  public static var thingMissing: String { String(localized: "thingMissing", bundle: .module) }
}
