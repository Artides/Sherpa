import Foundation
import Observation
import SherpaRuntime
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
  public var canSave: Bool { fatalError("sherpa: not generated") }

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort, navigate: @escaping @MainActor (LendFriendsRoute) async -> Void) {
    fatalError("sherpa: not generated")
  }

  public func isVisible(_ node: AddFriendNode) -> Bool { fatalError("sherpa: not generated") }

  public func isEnabled(_ node: AddFriendNode) -> Bool { fatalError("sherpa: not generated") }

  public func start() async { fatalError("sherpa: not generated") }

  public func send(_ event: AddFriendEvent) async { fatalError("sherpa: not generated") }
}
