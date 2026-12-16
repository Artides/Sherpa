import SwiftUI
import SherpaRuntime

/// The view of LoanList. Each node carries its ID as accessibility identifier: 6 top-level nodes.
public struct LoanListView: View {
  @Bindable var model: LoanListModel

  public init(model: LoanListModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("sherpa: not generated")
    return EmptyView()
  }
}
