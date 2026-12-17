import Foundation
import Observation
import AppRuntime
import LendDomain
import LendLoanStore
import LendContacts

/// The state holder of FriendList. The saved friends in alphabetical order.
@MainActor
@Observable
public final class FriendListModel: FriendListModeling {
  public private(set) var phase: FriendListPhase
  public private(set) var friends: [LendDomain.Friend]

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort, navigate: @escaping @MainActor (LendFriendsRoute) async -> Void) {
    fatalError("not implemented: generated stub")
  }

  public func isVisible(_ node: FriendListNode) -> Bool { fatalError("not implemented: generated stub") }

  public func isEnabled(_ node: FriendListNode) -> Bool { fatalError("not implemented: generated stub") }

  public func start() async { fatalError("not implemented: generated stub") }

  public func send(_ event: FriendListEvent) async { fatalError("not implemented: generated stub") }
}
