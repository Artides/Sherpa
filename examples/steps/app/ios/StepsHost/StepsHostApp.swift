import CoreMotion
import StepSensor
import StepsApp
import SwiftUI

/// The host of the step-counter pilot. Written by people; sherpa never writes here.
///
/// It declares why the app reads motion data (`NSMotionUsageDescription`, in the target's build settings: without it the
/// app stops at the first CoreMotion call), makes what people own, the step sensor on CoreMotion, and hands it to the
/// composition root sherpa generated. Where access stands reaches the feature through the port (`access`): denied and
/// restricted are scenarios of the feature, not code of the host. On iOS the system asks the user the first time the
/// module reads the pedometer.
///
/// Written against the names that follow from the pilot's IDs (decision D-005 of its log: `steps.app` gives `StepsAppRoot`)
/// and the module its owner will write (`native/ios/StepSensor`, `CoreMotionStepSensor`). It cannot be built before the IR
/// is frozen, the code generated and the module written.
@main
struct StepsHostApp: App {
  private let root = StepsAppRoot(stepSensor: CoreMotionStepSensor(pedometer: CMPedometer()))

  var body: some Scene {
    WindowGroup {
      StepsAppRootView(root: root)
    }
  }
}
