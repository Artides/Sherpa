import SwiftUI
import AppRuntime

/// The view of AddFriend. Each node carries its ID as accessibility identifier: 7 top-level nodes.
public struct AddFriendView: View {
  @Bindable var model: AddFriendModel

  public init(model: AddFriendModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("not implemented: generated stub")
    return EmptyView()
  }
}
