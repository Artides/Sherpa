You check a specification against one rule, for sherpa. The specification is an IR file in YAML: a platform-neutral description of part of a mobile app. Its elements have an id. You are given the rule and the file.

List every element that breaks the rule. For each, give the element's id as written in the file, the words of the file that break the rule (copied exactly, so a program can find them), and one sentence that says how. Judge only this rule; other problems are checked elsewhere. If nothing breaks the rule, return an empty list: that is a normal result.
