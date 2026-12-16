// sherpa: generated lend.friends/featureErrors from lend.friends@0.1.0 key cb19adeb496a by ios@1.0.0. Do not edit.
import Foundation

/// The errors of lend.friends, as its use cases give them. The raw value is the error's ID in the IR.
public enum LendFriendsError: String, Error, CaseIterable, Sendable {
  /// The store could not be read.
  case loadFailed = "LoadFailed"
  /// The user refused access to contacts; the name is typed instead.
  case contactsDenied = "ContactsDenied"
  /// The user closed the picker; the name can be typed instead.
  case pickCancelled = "PickCancelled"
  /// The name is blank or longer than 60 characters.
  case invalidName = "InvalidName"
  /// Another friend has the same name, ignoring case.
  case duplicateName = "DuplicateName"
  /// The store refused the save; nothing changed.
  case saveFailed = "SaveFailed"

  /// How the person deals with it: `retry`, `correct` or `acknowledge`.
  public var handling: String {
    switch self {
    case .loadFailed: return "retry"
    case .contactsDenied: return "correct"
    case .pickCancelled: return "correct"
    case .invalidName: return "correct"
    case .duplicateName: return "correct"
    case .saveFailed: return "retry"
    }
  }

  /// Where it is shown: `blocking`, `notice` or `field`.
  public var surface: String {
    switch self {
    case .loadFailed: return "blocking"
    case .contactsDenied: return "notice"
    case .pickCancelled: return "notice"
    case .invalidName: return "field"
    case .duplicateName: return "field"
    case .saveFailed: return "notice"
    }
  }

  /// The key of the text the person reads.
  public var message: String {
    switch self {
    case .loadFailed: return "loadFailed"
    case .contactsDenied: return "typeInstead"
    case .pickCancelled: return "typeInstead"
    case .invalidName: return "nameInvalid"
    case .duplicateName: return "nameTaken"
    case .saveFailed: return "saveFailed"
    }
  }
}
