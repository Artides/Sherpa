# 0003 The view is a semantic tree in the IR

2026-12-10 · accepted (owner, in session)

Each screen declares `view`: a tree of nodes of seven kinds (`text`, `input`, `action`, `list`, `group`, `progress`, `message`). A node binds to the view-state with CEL (`value`, `visibleWhen`, `enabledWhen`, list `items`), refers to texts by ID, sends events to the screen's machine and carries accessibility labels. It has no layout, size, colour or platform component: those are the pack's and, inside the declared discretion zone, the implementer's.

Why: without it the implementer invents the content of each screen, the two targets diverge, and parity can be tested on state only. With it, scenarios can assert which nodes are visible, and both targets can be checked for the same nodes by ID.

Rejected: a view-state contract alone (the implementer guesses the interface); screen archetypes chosen from the pack (deterministic and too poor for real screens).
