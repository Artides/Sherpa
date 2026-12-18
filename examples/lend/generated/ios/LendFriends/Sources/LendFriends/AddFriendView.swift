// Generated lend.friends/screenView/AddFriend from lend.friends@0.1.0 key 1a4f7ef72a40 by ios@1.0.0. Do not edit.
import SwiftUI
import AppRuntime

/// The view of AddFriend. Each node carries its ID as accessibility identifier: 7 top-level nodes.
public struct AddFriendView: View {
  @Bindable var model: AddFriendModel

  public init(model: AddFriendModel) {
    self.model = model
  }

  public var body: some View {
    Form {
      if model.isVisible(.typeNote) {
        Text(LendFriendsStrings.typeInstead)
          .foregroundStyle(.secondary)
          .accessibilityIdentifier(AddFriendNode.typeNote.rawValue)
      }
      if model.isVisible(.nameInput) {
        VStack(alignment: .leading, spacing: 4) {
          TextField(
            LendFriendsStrings.nameLabel,
            text: Binding(
              get: { model.name },
              set: { value in Task { await model.send(.nameChanged(value: value)) } }
            )
          )
          .textInputAutocapitalization(.words)
          .disabled(!model.isEnabled(.nameInput))
          .accessibilityIdentifier(AddFriendNode.nameInput.rawValue)
          if model.nameHasError {
            Text(LendFriendsStrings.nameTaken)
              .font(.footnote)
              .foregroundStyle(.red)
          }
        }
      }
      if model.isVisible(.saveFriend) {
        Button(LendFriendsStrings.save) {
          Task { await model.send(.saveTapped) }
        }
        .disabled(!model.isEnabled(.saveFriend))
        .accessibilityIdentifier(AddFriendNode.saveFriend.rawValue)
      }
      if model.isVisible(.savingBusy) {
        ProgressView()
          .accessibilityLabel(LendFriendsStrings.saving)
          .accessibilityIdentifier(AddFriendNode.savingBusy.rawValue)
      }
      if model.isVisible(.invalidNote) {
        Text(LendFriendsStrings.nameInvalid)
          .foregroundStyle(.red)
          .accessibilityIdentifier(AddFriendNode.invalidNote.rawValue)
      }
      if model.isVisible(.saveError) {
        Text(LendFriendsStrings.saveFailed)
          .foregroundStyle(.red)
          .accessibilityAddTraits(.updatesFrequently)
          .accessibilityIdentifier(AddFriendNode.saveError.rawValue)
          .onAppear {
            AccessibilityNotification.Announcement(LendFriendsStrings.saveFailed).post()
          }
      }
    }
    .navigationTitle(LendFriendsStrings.addFriendTitle)
    .toolbar {
      if model.isVisible(.closeAdd) {
        ToolbarItem(placement: .cancellationAction) {
          Button(LendFriendsStrings.close) {
            Task { await model.send(.closeTapped) }
          }
          .disabled(!model.isEnabled(.closeAdd))
          .accessibilityIdentifier(AddFriendNode.closeAdd.rawValue)
        }
      }
    }
  }
}
