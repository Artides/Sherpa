## Two more rules of how an IR is read

These two rules are part of "How an IR is read" above. They say what the reference interpreter of sherpa already does.

**An ignored pair of a domain machine.** A domain machine's `ignored` list only documents pairs that have no transition, with the reason: it does not make an `apply` do nothing. An `apply` of a pair listed under `ignored`, like an `apply` in a terminal state, ends the use case with its `else` error. "Then nothing happens" is the rule of a screen's machine, not of a domain's.

**What a port does not promise.** `threading` says from where an operation may be called and where it completes; it promises no order between overlapping calls, and none is to be asked of the port. A behavior the port does not promise, for an input the features that use it never send, is not a gap.
