# 0011 A team rule declares its side

2026-12-10 · accepted (repository owner, in session)

A rule in `.sherpa/rules` has `side: spec` or `side: code`. The spec author and G2 get the spec-side rules; the implementer and G3 will get the code-side ones. The IR stays free of code conventions. This deviates from the brief, which gives every rule to both.

Conflicts: a mandatory rule is never overridden; otherwise the rule with the narrower scope wins; two mandatory rules on one topic and scope refuse every run (`rules/mandatory-conflict`) until a person edits the rules. G0, the gate that should own rule changes, is not built: today the edit is a commit.
