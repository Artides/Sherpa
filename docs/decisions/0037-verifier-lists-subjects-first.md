# 0037 The verifier lists what a rule is about before it judges, and the golden case seeds a defect that is one

2026-12-11 · closing pass · found by the real eval of M4, where the verifier found neither seeded defect

**Context.** The rule check asked the verifier for "every element that breaks the rule". In the eval of M4 it returned nothing on a file with two seeded defects. Two things were wrong, and only one was the verifier.

**What the readings showed.** With the answer reshaped to list every element the rule is about, each with a verdict, four readings out of four listed both seeded elements, and three of four judged them compliant, with a reason: the two notices of the editor had lost the action inside them, but the Save and Cancel actions of the same screen stay enabled beside them, so the failure still "offers a way forward", which is all the rule TR-2 asks. The labels of the golden case were wrong, not the verdicts. I had written that case from two findings an earlier run had raised and that I, as author, had accepted by adding the actions; accepting a finding does not make its opposite a defect.

**Decision.**

- The rule check works in two steps in one call: first every element the rule could apply to, then a verdict for each (`complies` or `breaks`) with words of the file. A missed element is now visible as a missing subject, and a wrong verdict comes with the words it rests on. Only `breaks` become findings; the evidence rule of 0012 is unchanged.
- An element named with its screen in front (`NoteList.loadError`) is taken as the element when the file has that ID.
- The golden case seeds one defect that is a defect by the words of the rule: the message that takes the place of the list after a failed load loses its retry action, and nothing else on that screen is shown in that state. The notices of the editor are labelled as not breaking the rule. The floor is recall 1.

**Measured.** Five readings out of five found the seeded defect and raised nothing else; the real eval of the case gives agreement 1, recall 1, no false alarm, for $0.031.

**Rejected.** Two readings per rule, merged: twice the cost for a problem that was not variance. A stronger model for mandatory rules: nothing measured says Haiku 5.5 misjudges a rule whose words settle the case. Rewording TR-2 so that the old seeds become defects: that changes a team rule to fit a test.

**Limits.** One golden case with one positive label is a thin measure of the verifier. Rules whose words leave room, like TR-2 on the editor, will be judged either way from one run to the next; that is a property of the rule, and the finding rounds and the person are what settle it.
