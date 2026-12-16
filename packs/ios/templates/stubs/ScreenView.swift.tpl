{% set s = element.data %}
{% set sn = s.id | pascal %}
import SwiftUI
import SherpaRuntime

/// The view of {{ s.id }}. Each node carries its ID as accessibility identifier: {{ s.view.nodes | length }} top-level nodes.
public struct {{ sn }}View: View {
  @Bindable var model: {{ sn }}Model

  public init(model: {{ sn }}Model) {
    self.model = model
  }

  public var body: some View {
    fatalError("sherpa: not generated")
    return EmptyView()
  }
}
