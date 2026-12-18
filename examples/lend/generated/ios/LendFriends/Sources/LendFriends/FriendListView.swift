// Generated lend.friends/screenView/FriendList from lend.friends@0.1.0 key 2a1674217ac1 by ios@1.0.0. Do not edit.
import SwiftUI
import AppRuntime

/// The view of FriendList. Each node carries its ID as accessibility identifier: 4 top-level nodes.
public struct FriendListView: View {
  @Bindable var model: FriendListModel

  public init(model: FriendListModel) {
    self.model = model
  }

  public var body: some View {
    VStack(spacing: 16) {
      if model.isVisible(.busy) {
        ProgressView()
          .accessibilityLabel(LendFriendsStrings.loading)
          .accessibilityIdentifier(FriendListNode.busy.rawValue)
      }
      if model.isVisible(.loadError) {
        VStack(spacing: 8) {
          Text(LendFriendsStrings.loadFailed)
            .foregroundStyle(.red)
          if model.isVisible(.retryButton) {
            Button(LendFriendsStrings.retry) {
              Task { await model.send(.retryTapped) }
            }
            .buttonStyle(.borderedProminent)
            .disabled(!model.isEnabled(.retryButton))
            .accessibilityIdentifier(FriendListNode.retryButton.rawValue)
          }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(FriendListNode.loadError.rawValue)
      }
      if model.isVisible(.friendRows) {
        List(model.friends, id: \.id) { friend in
          Text(verbatim: friend.name)
            .accessibilityIdentifier(FriendListNode.friendName.rawValue)
        }
        .accessibilityIdentifier(FriendListNode.friendRows.rawValue)
      }
      if model.isVisible(.addFriendButton) {
        Button(LendFriendsStrings.addFriend) {
          Task { await model.send(.addTapped) }
        }
        .buttonStyle(.borderedProminent)
        .disabled(!model.isEnabled(.addFriendButton))
        .accessibilityIdentifier(FriendListNode.addFriendButton.rawValue)
      }
    }
    .padding(.vertical)
    .navigationTitle(LendFriendsStrings.friendsTitle)
  }
}
