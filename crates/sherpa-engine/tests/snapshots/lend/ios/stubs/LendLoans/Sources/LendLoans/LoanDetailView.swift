import SwiftUI
import SherpaRuntime

/// The view of LoanDetail. Each node carries its ID as accessibility identifier: 14 top-level nodes.
public struct LoanDetailView: View {
  @Bindable var model: LoanDetailModel

  public init(model: LoanDetailModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("sherpa: not generated")
    return EmptyView()
  }
}
