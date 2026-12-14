# 0161 Every guess of the probe goes to a person

2026-12-13 · stream `s/judges-calibration` · carries out the owner's answer to report-m9 §8.5 (0160): *whatever an implementer would have to guess goes up to a person; the engine never turns a guess into advice.*

**Before.** `probe()` merged its four calls (two targets × two readings) and marked a guess blocking when any call did. A guess blocked only when it named an element of the file under review; any other guess, and every guess no call marked blocking, went to the approver as advice. An unmeasured probe (0076) made every guess advice. A blocking guess then took the author–reviewer rounds (accept, reject with evidence) before a person saw it.

**Now.**
- **Every `g2.guess` is a question for a person.** The flag carries `question: {calls, raised, blocking}`: how many of the probe's calls were made, how many raised the guess, and how many of those marked it blocking. These counts are recorded for the person and the harness and never used to decide. `settle` keeps a question `blocking` whatever its flag, its element (the file, a file it requires, or none) or the G0 state of the probe; `mergeFindings` never makes it advisory.
- **It is escalated at once.** A new question has status `escalated`, with the round "a guess of the implementer goes to a person". There is no round between the author and the reviewer: `finding accept|reject` refuses a question, and the reviser, which answers only `open` findings, never sees one before a person has.
- **The person closes it, signed, in the decision log** (`finding uphold|dismiss`, as for any escalated finding):
  - **uphold = answered.** The reason is the answer. The finding is then `upheld` and waits for a revision: the reviser must patch it as the person says (0059 §16), and the gate fails until the IR changes.
  - **dismiss** needs a reason that starts with "answered by" (a rule of the IR's semantics, a line of the pack or its skill, a line of a file). The gate goes on.
- **Both are kept for calibration**, append-only, in `.sherpa/calibration/guesses.yaml` (`guessDecisions()`): the finding, the IR, the element, the question, the counts, answered or dismissed, the reason, the decision-log entry, who, the IR's hash, when. The findings file forgets a guess when the probe stops raising it; this file does not. The dismissals are what the probe's calibration learns from (0160).
- **A decision holds while its element does not change.** A dismissed or answered guess raised again on the same element keeps its status; once the element changes, the guess is asked again (escalated).
- **G2's status** is `needs-human` while a question is escalated, and `fail` while an answered one waits for its revision. The behavior packet lists the dismissed guesses with their reasons under what the reviewers noted.
- **Schema.** `finding.schema.json` gains the optional `question` object (additive).

**Not done.** The 2-of-4 aggregation of report-m9 §8.1.5: the owner rejected it (0160). Two readings that agree (report-m9 §4) are also not applied to guesses: a guess that one reading raises goes to a person.

**Tests first.** `test/guesses.test.ts`; `test/gates.test.ts` (the two layer 3 tests on guesses now expect a person).
