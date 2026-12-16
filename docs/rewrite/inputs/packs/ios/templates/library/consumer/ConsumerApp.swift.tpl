{{header}}
import ConsumerKit
import {{library.name}}
import SwiftUI

@main
struct ConsumerMain: App {
  private let root = makeConsumerRoot(files: URL.applicationSupportDirectory)

  var body: some Scene {
    WindowGroup {
      ConsumerRootView(root: root)
    }
  }
}
