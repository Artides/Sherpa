// Generated lend.friends/screenModel/FriendList from lend.friends@0.1.0 key d1f13594621b by ios@1.0.0. Do not edit.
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

  private let store: any LendLoanStorePort
  private let contacts: any LendContactsPort
  private let navigate: @MainActor (LendFriendsRoute) async -> Void

  public init(store: any LendLoanStorePort, contacts: any LendContactsPort, navigate: @escaping @MainActor (LendFriendsRoute) async -> Void) {
    self.store = store
    self.contacts = contacts
    self.navigate = navigate
    self.phase = .loading
    self.friends = []
  }

  public func isVisible(_ node: FriendListNode) -> Bool {
    switch node {
    case .busy: return phase == .loading
    case .loadError: return phase == .failed
    case .retryButton: return phase == .failed
    case .friendRows: return true
    case .friendName: return !friends.isEmpty
    case .addFriendButton: return phase == .ready
    }
  }

  public func isEnabled(_ node: FriendListNode) -> Bool {
    true
  }

  public func start() async {
    await enter(.loading)
  }

  public func send(_ event: FriendListEvent) async {
    switch (phase, event) {
    case (.loading, .loaded(let result)):
      // gotFriends
      friends = result
      await enter(.ready)
    case (.loading, .loadFailed):
      // noFriends
      await enter(.failed)
    case (.ready, .addTapped):
      // addOne
      await enter(.ready)
      await navigate(.openAdd)
    case (.ready, .refreshed), (.failed, .refreshed):
      // reload
      await enter(.loading)
    case (.failed, .retryTapped):
      // retry
      await enter(.loading)
    default:
      // Ignored: the list waits for the store, nothing is being read, or only a retry is offered.
      break
    }
  }

  /// Moves to `next` and runs what it runs on entry.
  private func enter(_ next: FriendListPhase) async {
    phase = next
    if next == .loading {
      do throws(LendFriendsError) {
        let result = try await LoadFriends(store: store, contacts: contacts)()
        await send(.loaded(result: result))
      } catch {
        await send(.loadFailed(error: error.rawValue))
      }
    }
  }
}
