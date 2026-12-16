{{header}}
import SwiftUI

/// The motion tokens of the project as animations.
public enum MotionTokens {
{{#each motion.transitions}}
  /// {{description}} Token `{{token}}`.
  public static let {{id}} = Animation.timingCurve({{x1}}, {{y1}}, {{x2}}, {{y2}}, duration: {{durationSeconds}}).delay({{delaySeconds}})
{{/each}}
}
