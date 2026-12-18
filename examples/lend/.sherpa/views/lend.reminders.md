# `lend.reminders` — Reminders

Reminds the user on a loan's due date; may be off.

- **sherpa**: `1.0`
- **kind**: `port`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-6`
  - item 2
    - **brief**: `R-12`
- **requires**:
  - item 1
    - **ir**: `lend.domain`
    - **as**: `domain`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:bfc15305fcecd825d0b8bbabfe6b5620a7500752539313cff1d5f691b56d93fa`
- **provides**: `schedule`, `cancel`
- **ladder**:
  - item 1
    - **rung**: `L4`
    - **origin**:
      - item 1
        - **brief**: `A-6`
    - **rejected**:
      - item 1
        - **rung**: `L0`
        - **reason**: `The core IR describes behaviour and cannot ask the phone to remind.`
      - item 2
        - **rung**: `L1`
        - **reason**: `No profile for reminders exists.`
      - item 3
        - **rung**: `L2`
        - **reason**: `A reminder is not an asset made in a tool.`
      - item 4
        - **rung**: `L3`
        - **reason**: `A mark chooses how a declared behaviour is done and cannot add one.`
- **risk**:
  - **level**: `low`
  - **reasons**: `optional-port`
- **frozen**:
  - **hash**: `sha256:ac0afe5b11563a71a706d1073185157a8751cff2648cd1ef24852490e760a30a`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Owner

- **party**: `platform`
- **name**: `The phone's notification service`

## Optional

- **optional**: `true`

## Implementations

- **android**:
  - **module**: `native/android/reminders`
- **ios**:
  - **module**: `native/ios/Reminders`

## Operations


### `schedule` — Schedule a reminder

Asks for one reminder at 09:00 on the loan's due date; answers whether it was scheduled.

- **origin**:
  - item 1
    - **brief**: `R-6`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loan` | `domain.Loan` | Loan | The loan to remind about. |

- **output**: `bool`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
- **timing**:
  - **mode**: `immediate`
  - **timeoutMs**: `1000`
  - **onTimeout**: `Unavailable`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`
- **default**:
  - **returns**: `false`

### `cancel` — Cancel a reminder

Cancels the loan's reminder, if any.

- **origin**:
  - item 1
    - **brief**: `R-6`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loanId` | `string` | Loan ID | The ID of the loan whose reminder is cancelled. |

- **output**: `unit`
- **raises**:
  - item 1
    - **error**: `Unavailable`
    - **effect**: `none`
- **timing**:
  - **mode**: `immediate`
  - **timeoutMs**: `1000`
  - **onTimeout**: `Unavailable`
- **threading**:
  - **call**: `any`
  - **completion**: `caller`

## Errors


### `Unavailable` — Unavailable

The phone did not answer; no reminder was changed.

- **origin**:
  - item 1
    - **brief**: `R-12`

## Protocol

- **initial**: `ready`
- **states**:
  - `ready` — Ready
    - **description**: Reminders can be scheduled and cancelled at any time.
- **transitions**:
  - `scheduleAnyTime` — Schedule any time
    - **description**: A reminder can be scheduled in any state.
    - **from**: `ready`
    - **event**: `schedule`
    - **to**: `ready`
  - `cancelAnyTime` — Cancel any time
    - **description**: A reminder can be cancelled in any state.
    - **from**: `ready`
    - **event**: `cancel`
    - **to**: `ready`

## Capabilities

- **capabilities**:
  - item 1
    - **capability**: `notifications`
    - **purpose**:
      - **en**: `To remind you when a loan is due.`
      - **it**: `Per ricordarti quando un prestito scade.`
    - **required**: `false`
