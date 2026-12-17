import SwiftUI
import AppRuntime

/// The view of AddLoan. Each node carries its ID as accessibility identifier: 15 top-level nodes.
public struct AddLoanView: View {
  @Bindable var model: AddLoanModel

  public init(model: AddLoanModel) {
    self.model = model
  }

  public var body: some View {
    fatalError("not implemented: generated stub")
    return EmptyView()
  }
}
