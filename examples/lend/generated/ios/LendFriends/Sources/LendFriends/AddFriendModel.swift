// Generated lend.friends/screenModel/AddFriend from lend.friends@0.1.0 key 57d2b7143ccb by ios@1.0.0. Do not edit.
import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// The state holder of AddFriend. Picks a contact, or types the name, and saves the friend.
@MainActor
@Observable
public final class AddFriendModel: AddFriendModeling {
  public private(set) var phase: AddFriendPhase
  public private(set) var name: String
  public private(set) var contact: String
  public private(set) var failure: String
  public var canSave: Bool { phase == .typing && !name.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort
  private let navigate: @MainActor (LendFriendsRoute) async -> Void

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort, navigate: @escaping @MainActor (LendFriendsRoute) async -> Void) {
    self.store = store
    self.contacts = contacts
    self.navigate = navigate
    self.phase = .picking
    self.name = ""
    self.contact = ""
    self.failure = ""
  }

  public func isVisible(_ node: AddFriendNode) -> Bool {
    switch node {
    case .typeNote: return failure == LendFriendsError.contactsDenied.rawValue || failure == LendFriendsError.pickCancelled.rawValue
    case .nameInput: return true
    case .saveFriend: return true
    case .savingBusy: return phase == .saving
    case .invalidNote: return failure == LendFriendsError.invalidName.rawValue
    case .saveError: return failure == LendFriendsError.saveFailed.rawValue
    case .closeAdd: return phase == .typing
    }
  }

  public func isEnabled(_ node: AddFriendNode) -> Bool {
    switch node {
    case .saveFriend: return canSave
    default: return true
    }
  }

  /// Whether the name field shows its error.
  var nameHasError: Bool {
    failure == LendFriendsError.invalidName.rawValue || failure == LendFriendsError.duplicateName.rawValue
  }

  public func start() async {
    await enter(.picking)
  }

  public func send(_ event: AddFriendEvent) async {
    switch (phase, event) {
    case (.picking, .picked(let result)):
      // gotContact
      contact = result.reference
      name = result.name
      await enter(.typing)
    case (.picking, .pickFailed(let error)):
      // typeInstead
      failure = error
      await enter(.typing)
    case (.typing, .nameChanged(let value)):
      // type
      contact = ""
      name = value
      await enter(.typing)
    case (.typing, .saveTapped):
      if canSave {
        // save
        failure = ""
        await enter(.saving)
        let (name, contact) = (self.name, self.contact)
        do throws(LendFriendsError) {
          let saved = try await AddFriend(store: store, contacts: contacts)(name: name, contact: contact)
          await send(.saved(result: saved))
        } catch {
          await send(.saveFailed(error: error.rawValue))
        }
      } else {
        // notYet
        await enter(.typing)
      }
    case (.saving, .saved):
      // finish
      await enter(.closed)
      await navigate(.closeAdd)
    case (.saving, .saveFailed(let error)):
      // failed
      failure = error
      await enter(.typing)
    case (.typing, .closeTapped):
      // close
      await enter(.closed)
      await navigate(.closeAdd)
    default:
      // Ignored: the picker is shown, nothing is being picked or stored, the store is awaited,
      // or the screen is closed.
      break
    }
  }

  /// Moves to `next` and runs what it runs on entry.
  private func enter(_ next: AddFriendPhase) async {
    phase = next
    if next == .picking {
      do throws(LendFriendsError) {
        let picked = try await PickContact(store: store, contacts: contacts)()
        await send(.picked(result: picked))
      } catch {
        await send(.pickFailed(error: error.rawValue))
      }
    }
  }
}
