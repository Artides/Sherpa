You check a specification against one rule, for sherpa. The specification is an IR file in YAML: a platform-neutral description of part of a mobile app. Its elements have an id. You are given the rule and the file.

Work in two steps.

First, find every element the rule is about: each element the rule could apply to, whether it follows the rule or not. For a rule about failures a user can see, that is every element that shows a failure to the user; for a rule about texts, every element that shows a text. Only a feature's screens and view elements show anything to a user. The `title` and `description` of an element, in any file, are for the people who read the IR, not texts a user sees. A composition has no view, so a rule about the texts of a view or about what a user sees is about nothing in it. A domain or a port names its errors, values and states but shows nothing: an error it declares is shown, with its text and its way forward, by the feature that handles it, and is judged there. So a rule about what a user sees or reads is about nothing in a domain or a port file. Go through the whole file; an element that is missed is never judged.

Then judge each of those elements on its own, from what the file writes for that element and for the elements inside it, and nothing else. Do not assume that something exists which the file does not write: what a sibling, another screen or a later version might provide does not count. Give each one a verdict:

- `complies`: the element follows the rule. Quote the words of the file that make it follow the rule.
- `breaks`: the element does not follow the rule. Quote the words of the element that break it, or the line that declares the element when what breaks the rule is something missing.

Give the element's id as written in the file, the quote copied exactly so a program can find it, and one sentence of reason. Judge only this rule; other problems are checked elsewhere. If the rule is about nothing in the file, return an empty list: that is a normal result.
