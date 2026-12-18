# `lend.loan-store` — Loan store

Keeps the loans and the friends on this device.

- **sherpa**: `1.0`
- **kind**: `port`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `A-1`
- **requires**:
  - item 1
    - **ir**: `lend.domain`
    - **as**: `domain`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:bfd0de886226e69800cb85ef0ae72bbbaa66b32ac491fa36e8cb48574e1f287e`
- **provides**: `listLoans`, `saveLoan`, `listFriends`, `saveFriend`, `Unavailable`, `TimedOut`
- **ladder**:
  - item 1
    - **rung**: `L4`
    - **origin**:
      - item 1
        - **brief**: `A-6`
    - **rejected**:
      - item 1
        - **rung**: `L0`
        - **reason**: `The core IR describes behaviour and performs no input or output.`
      - item 2
        - **rung**: `L1`
        - **reason**: `No profile for local storage exists.`
      - item 3
        - **rung**: `L2`
        - **reason**: `Storage is not an asset made in a tool.`
      - item 4
        - **rung**: `L3`
        - **reason**: `A mark chooses how a declared behaviour is done and cannot add one.`
- **risk**:
  - **level**: `high`
  - **reasons**: `l4-port`, `personal-data`
- **frozen**:
  - **hash**: `sha256:078e56c622cf3c0b7287127efa502502a8f9c9edb717fe5ab4013ff007f0a7d0`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Owner

- **party**: `us`
- **name**: `Lend team`

## Implementations

- **android**:
  - **module**: `native/android/loanstore`
- **ios**:
  - **module**: `native/ios/LoanStore`

## Operations


### `listLoans` — List loans

Gives every stored loan.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **input**: none
- **output**: `list<domain.Loan>`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
- **timing**:
  - **mode**: `suspending`
  - **timeoutMs**: `5000`
  - **onTimeout**: `Unavailable`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`

### `saveLoan` — Save a loan

Stores a loan; a loan with an empty ID is new and gets one.

- **origin**:
  - item 1
    - **brief**: `R-2`
  - item 2
    - **brief**: `R-11`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loan` | `domain.Loan` | Loan | The loan to store. |

- **output**: `domain.Loan`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
  - item 2
    - **error**: `TimedOut`
    - **effect**: `unknown`
- **postconditions**:
  - `hasId` — Has an ID
    - **description**: A stored loan has an ID.
    - **expr**: `result.id != ""`
  - `keepsId` — Keeps its ID
    - **description**: A loan that had an ID keeps it.
    - **expr**: `loan.id == "" || result.id == loan.id`
- **timing**:
  - **mode**: `suspending`
  - **timeoutMs**: `5000`
  - **onTimeout**: `TimedOut`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`

### `listFriends` — List friends

Gives every stored friend.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **input**: none
- **output**: `list<domain.Friend>`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
- **timing**:
  - **mode**: `suspending`
  - **timeoutMs**: `5000`
  - **onTimeout**: `Unavailable`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`

### `saveFriend` — Save a friend

Stores a friend; a friend with an empty ID is new and gets one.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `friend` | `domain.Friend` | Friend | The friend to store. |

- **output**: `domain.Friend`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
- **postconditions**:
  - `friendHasId` — Has an ID
    - **description**: A stored friend has an ID.
    - **expr**: `result.id != ""`
- **timing**:
  - **mode**: `suspending`
  - **timeoutMs**: `5000`
  - **onTimeout**: `Unavailable`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`

## Errors


### `Unavailable` — Unavailable

The store could not be read or written; nothing changed.

- **origin**:
  - item 1
    - **brief**: `R-10`

### `TimedOut` — Timed out

The store did not answer in time; the loan may or may not be stored.

- **origin**:
  - item 1
    - **brief**: `R-11`

## Protocol

- **initial**: `ready`
- **states**:
  - `ready` — Ready
    - **description**: The store takes any call at any time.
- **transitions**:
  - `listLoansAnyTime` — List loans any time
    - **description**: Loans can be listed in any state.
    - **from**: `ready`
    - **event**: `listLoans`
    - **to**: `ready`
  - `saveLoanAnyTime` — Save a loan any time
    - **description**: A loan can be saved in any state.
    - **from**: `ready`
    - **event**: `saveLoan`
    - **to**: `ready`
  - `listFriendsAnyTime` — List friends any time
    - **description**: Friends can be listed in any state.
    - **from**: `ready`
    - **event**: `listFriends`
    - **to**: `ready`
  - `saveFriendAnyTime` — Save a friend any time
    - **description**: A friend can be saved in any state.
    - **from**: `ready`
    - **event**: `saveFriend`
    - **to**: `ready`

## Data

- **data**:
  - item 1
    - **kind**: `user-content`
    - **leaves**: `false`
    - **linked**: `false`
    - **tracking**: `false`
  - item 2
    - **kind**: `name`
    - **leaves**: `false`
    - **linked**: `false`
    - **tracking**: `false`
