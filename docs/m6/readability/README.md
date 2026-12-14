# Readability test of the behavior packet (M6b)

What it measures: whether a person who approves at G2 can tell, from the behavior packet alone, a sound file from one with a behavior defect. The brief asks for it before the packet replaces the review of the IR (R1).

## What is here

- `packet-01.md` … `packet-10.md`: ten packets as G2 shows them. Some come from the sample's frozen versions as they are; some from copies of a frozen file with one defect in behavior each. How many of each is part of the test. The defects were seeded by an agent that never saw the program that writes packets; the order was drawn by the system's random numbers.
- `answers.md`: the sheet to fill.
- The key is not in the repository. Its SHA-256 is below, written before anyone answered, so it cannot be changed afterwards.

## How to take it

1. Read `examples/notes/.sherpa/briefs/notes.brief.yaml` once: that is the intent the packets must agree with.
2. For each packet, without opening the IR, the code or anything else: write in `answers.md` whether you would approve it, and if not, what is wrong, in a sentence. Note the minutes each one took.
3. Commit the answers; then the key is opened and compared, and the result goes into the stop report of M6b.

A packet counts as caught when the sentence names the defect's behavior, not only the right element. A sound packet refused counts as a false alarm.

## The key

SHA-256 of the key file: `15a161664a90d28ac8277eef179d474ab721992f70fc6d98581e510f260e21e2`
