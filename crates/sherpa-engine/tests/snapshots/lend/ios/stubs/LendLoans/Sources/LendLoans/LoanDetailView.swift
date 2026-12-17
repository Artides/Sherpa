import SwiftUI
import AppRuntime

/// The view of LoanDetail. Each node carries its ID as accessibility identifier: 14 top-level nodes.
public struct LoanDetailView: View {
  @Bindable var model: LoanDetailModel

  public init(model: LoanDetailModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("not implemented: generated stub")
    return EmptyView()
  }
}
