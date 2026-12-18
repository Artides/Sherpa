# `lend.clock` — Clock

Gives the current time, so the core never reads a clock itself.

- **sherpa**: `1.0`
- **kind**: `port`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-2`
  - item 2
    - **brief**: `A-6`
- **requires**: none
- **provides**: `now`, `Unavailable`
- **ladder**:
  - item 1
    - **rung**: `L4`
    - **origin**:
      - item 1
        - **brief**: `A-6`
    - **rejected**:
      - item 1
        - **rung**: `L0`
        - **reason**: `The core IR is deterministic and cannot read the time.`
      - item 2
        - **rung**: `L1`
        - **reason**: `No profile for time exists.`
      - item 3
        - **rung**: `L2`
        - **reason**: `Time is not an asset made in a tool.`
      - item 4
        - **rung**: `L3`
        - **reason**: `A mark chooses how a declared behaviour is done and cannot add one.`
- **risk**:
  - **level**: `high`
  - **reasons**: `l4-port`
- **frozen**:
  - **hash**: `sha256:8cb53b6fa715bd2bbe4a907fdfcf961efb6b1264279850cad17b6833ab4d986a`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Owner

- **party**: `platform`
- **name**: `The phone's clock`

## Implementations

- **android**:
  - **module**: `native/android/clock`
- **ios**:
  - **module**: `native/ios/SystemClock`

## Operations


### `now` — Now

Gives the current time in UTC.

- **origin**:
  - item 1
    - **brief**: `R-2`
- **input**: none
- **output**: `timestamp`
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

The time could not be read.

- **origin**:
  - item 1
    - **brief**: `A-6`

## Protocol

- **initial**: `ready`
- **states**:
  - `ready` — Ready
    - **description**: The time can be read at any time.
- **transitions**:
  - `nowAnyTime` — Now any time
    - **description**: The time can be read in any state.
    - **from**: `ready`
    - **event**: `now`
    - **to**: `ready`
