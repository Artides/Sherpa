import Foundation
import Observation
import SherpaRuntime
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
    fatalError("sherpa: not generated")
  }

  public func isVisible(_ node: FriendListNode) -> Bool { fatalError("sherpa: not generated") }

  public func isEnabled(_ node: FriendListNode) -> Bool { fatalError("sherpa: not generated") }

  public func start() async { fatalError("sherpa: not generated") }

  public func send(_ event: FriendListEvent) async { fatalError("sherpa: not generated") }
}
