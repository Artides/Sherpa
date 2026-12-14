# 0163 The verifier: element titles are not texts a user reads

2026-12-13 · stream `s/judges-calibration` · report-m9 §8.3 (B11).

`prompts/verify-rule.md` said "Only a feature (its screens and view elements) and an app's composition show anything to a user". That sent the verifier looking for user texts in a composition, and it read the `title` of `notesFeature` and `start` as texts breaking TR-1 on 3 of 5 composition variants. The line is now: "Only a feature's screens and view elements show anything to a user. The `title` and `description` of an element, in any file, are for the people who read the IR, not texts a user sees. A composition has no view, so a rule about the texts of a view or about what a user sees is about nothing in it."

G0's `notes-verifier-labels` (`^g2\.rule:TR-1:` absent) still holds against the new text: the feature's view texts are catalog keys.
