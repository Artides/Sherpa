import SwiftUI
import AppRuntime

/// The view of FriendList. Each node carries its ID as accessibility identifier: 4 top-level nodes.
public struct FriendListView: View {
  @Bindable var model: FriendListModel

  public init(model: FriendListModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("not implemented: generated stub")
    return EmptyView()
  }
}
