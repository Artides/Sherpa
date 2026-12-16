{{header}}
package generated.{{ir.package}}

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.tween

/** The motion tokens of the project as animation specs. */
public object MotionTokens {
{{#each motion.transitions}}
    /** {{description}} Token `{{token}}`. */
    public val {{id}}: FiniteAnimationSpec<Float> =
        tween(durationMillis = {{durationMs}}, delayMillis = {{delayMs}}, easing = CubicBezierEasing({{x1}}f, {{y1}}f, {{x2}}f, {{y2}}f))
{{/each}}
}
