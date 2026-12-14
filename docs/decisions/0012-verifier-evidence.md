# 0012 A reviewer's finding blocks only with evidence a program can check again

2026-12-10 · accepted (repository owner, in session)

A finding of a model reviewer has an ID, an element, and evidence. With no evidence it is discarded. It is blocking only when the engine re-checks the evidence itself: the quote is found in the text the reviewer was given (white space normalised) and the element it names exists. Otherwise it is advisory and goes to the approver's packet. This deviates from the brief, where any verifier finding can fail G1 to G3.

The author accepts a finding (the gate stays closed until the artifact no longer produces it) or rejects it with evidence (the reviewer runs again). After `limits.findingRounds` rejections of a finding that comes back, it is escalated; a person upholds or dismisses it and the decision is appended to the decision log. Answers hold only while the artifact's hash is unchanged.
