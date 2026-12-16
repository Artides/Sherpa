{{header}}
import SwiftUI
{{#each requires}}
import {{Module}}
{{/each}}

/// The view of the screen {{id}}. {{description}}
public struct {{Id}}View: View {
  private let model: {{Id}}Model

  public init(model: {{Id}}Model) {
    self.model = model
  }

  public var body: some View {
    Text(verbatim: "sherpa: not generated")
  }
}
