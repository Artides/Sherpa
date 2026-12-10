# 0015 What an approval is bound to

2026-12-10 · proposed at M1

An approval file records the gate, the artifact, its content hash, who approved, when, and the hash of the packet the person saw. For G2 the packet is: the diff since the last frozen version, the assumptions (stated ones and facts the verifier downgraded), the open findings, the ladder with its justifications, the port's owner and the risk note. Never the whole IR. A change to the artifact or to anything in the packet voids the approval.

The decision log is append-only: an approval also stores the log's length and hash at that time, outside the packet, and `decisions/rewritten` fails G2 layer 1 when an entry an approval saw has changed. Appending does not void anything.
