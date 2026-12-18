# `lend.domain` — Loans and friends

What a loan is, who has it, and the life of a loan.

- **sherpa**: `1.0`
- **kind**: `domain`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-1`
- **requires**: none
- **provides**: `Loan`, `Friend`, `LoanStatus`, `LoanLifecycle`, `InvalidLoan`
- **risk**:
  - **level**: `low`
  - **reasons**: `domain-only`
- **frozen**:
  - **hash**: `sha256:9c7553963b2bf3e317bd5e0b0b28f1f2ddabd69a8582e85350162619eef8b84e`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Types

- **types**:
  - item 1
    - **entity**:
      - **id**: `Loan`
      - **title**: Loan
      - **description**: A thing lent to a friend.
      - **origin**:
        - item 1
          - **brief**: `R-2`
      - **identity**: `id`
      - **fields**:
        - `id` — Loan ID
          - **description**: How the store finds the loan again; empty for a loan not yet saved.
          - **type**: `string`
        - `thing` — Thing
          - **description**: What was lent, in the user's words.
          - **type**: `string`
        - `friend` — Friend
          - **description**: Who has the thing.
          - **type**: `Friend`
        - `lentOn` — Lent on
          - **description**: When the thing was lent.
          - **type**: `timestamp`
        - `dueOn` — Due on
          - **description**: When the thing is due back.
          - **type**: `timestamp`
        - `status` — Status
          - **description**: Where the loan is in its life.
          - **type**: `LoanStatus`
        - `note` — Note
          - **description**: Anything the user adds about the loan.
          - **type**: `optional<string>`
      - **invariants**:
        - `thingNamed` — The thing has a name
          - **description**: What was lent is not blank and at most 80 characters (G-1).
          - **origin**:
            - item 1
              - **brief**: `G-1`
          - **expr**: `loan.thing.trim() != "" && size(loan.thing) <= 80`
        - `noteShort` — A note is short
          - **description**: A note has at most 280 characters (G-3).
          - **origin**:
            - item 1
              - **brief**: `G-3`
          - **expr**: `size(loan.note.orValue("")) <= 280`
        - `dueAfterLent` — Due within a year of lending
          - **description**: The due date is not before the lent date and at most 365 days after it (G-4).
          - **origin**:
            - item 1
              - **brief**: `G-4`
          - **expr**: `loan.dueOn >= loan.lentOn && loan.dueOn - loan.lentOn <= duration("8760h")`
  - item 2
    - **entity**:
      - **id**: `Friend`
      - **title**: Friend
      - **description**: Someone things are lent to.
      - **origin**:
        - item 1
          - **brief**: `R-8`
      - **identity**: `id`
      - **fields**:
        - `id` — Friend ID
          - **description**: How the store finds the friend again; empty for a friend not yet saved.
          - **type**: `string`
        - `name` — Name
          - **description**: The friend's name, as picked from contacts or typed.
          - **type**: `string`
        - `contact` — Contact
          - **description**: An opaque reference to the contact the name was picked from.
          - **type**: `optional<string>`
      - **invariants**:
        - `nameShort` — A name is short
          - **description**: A friend's name is not blank and at most 60 characters (G-2).
          - **origin**:
            - item 1
              - **brief**: `G-2`
          - **expr**: `friend.name.trim() != "" && size(friend.name) <= 60`
  - item 3
    - **enum**:
      - **id**: `LoanStatus`
      - **title**: Loan status
      - **description**: Where a loan is in its life.
      - **origin**:
        - item 1
          - **brief**: `R-3`
      - **values**:
        - `lent` — Lent
          - **description**: The thing is out and not yet due.
        - `due` — Due
          - **description**: The due date has come.
        - `returned` — Returned
          - **description**: The thing came back.
        - `lost` — Lost
          - **description**: The thing is not coming back.

## Lifecycles


### `LoanLifecycle` — Life of a loan

Lent, then due, then returned or lost; a due date can be pushed later.

- **origin**:
  - item 1
    - **brief**: `R-3`
  - item 2
    - **brief**: `R-5`
- **subject**:
  - **type**: `Loan`
  - **field**: `status`
- **initial**: `lent`
- **states**:
  - `lent` — Lent
    - **description**: The thing is out and not yet due.
  - `due` — Due
    - **description**: The due date has come.
  - `returned` — Returned
    - **description**: The thing came back.
    - **terminal**: `true`
  - `lost` — Lost
    - **description**: The thing is not coming back.
    - **terminal**: `true`
- **events**:
  - `reachDue` — Due date reached
    - **description**: The due date has come.
  - `markReturned` — Marked returned
    - **description**: The user says the thing came back.
  - `markLost` — Marked lost
    - **description**: The user says the thing is not coming back.
  - `extend` — Due date pushed
    - **description**: The user gives the friend more time.
- **transitions**:
  - `fallsDue` — Falls due
    - **description**: A lent loan becomes due.
    - **from**: `lent`
    - **event**: `reachDue`
    - **to**: `due`
  - `comesBack` — Comes back
    - **description**: A lent or due loan is returned.
    - **from**: `lent`, `due`
    - **event**: `markReturned`
    - **to**: `returned`
  - `isLost` — Is lost
    - **description**: A lent or due loan is lost.
    - **from**: `lent`, `due`
    - **event**: `markLost`
    - **to**: `lost`
  - `extended` — Extended
    - **description**: A pushed due date makes the loan lent again.
    - **origin**:
      - item 1
        - **brief**: `R-15`
    - **from**: `lent`, `due`
    - **event**: `extend`
    - **to**: `lent`
- **ignored**:
  - item 1
    - **rationale**: A due loan stays due.
    - **states**: `due`
    - **events**: `reachDue`

## Errors


### `InvalidLoan` — Invalid loan

A loan that breaks one of its rules.

- **origin**:
  - item 1
    - **brief**: `R-2`
- **fields**:

| ID | Type | Title | Description |
|---|---|---|---|
| `invariant` | `string` | Rule broken | The ID of the invariant that does not hold. |

