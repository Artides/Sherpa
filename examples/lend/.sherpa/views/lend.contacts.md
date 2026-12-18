# `lend.contacts` — Contacts

Lets the user pick one contact and gives its name.

- **sherpa**: `1.0`
- **kind**: `port`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-8`
  - item 2
    - **brief**: `A-2`
- **requires**: none
- **provides**: `pick`, `Picked`, `Denied`, `Cancelled`
- **ladder**:
  - item 1
    - **rung**: `L4`
    - **origin**:
      - item 1
        - **brief**: `A-6`
    - **rejected**:
      - item 1
        - **rung**: `L0`
        - **reason**: `The core IR describes behaviour and cannot read the phone's contacts.`
      - item 2
        - **rung**: `L1`
        - **reason**: `No profile for contacts exists.`
      - item 3
        - **rung**: `L2`
        - **reason**: `Contacts are not an asset made in a tool.`
      - item 4
        - **rung**: `L3`
        - **reason**: `A mark chooses how a declared behaviour is done and cannot add one.`
- **risk**:
  - **level**: `high`
  - **reasons**: `l4-port`, `personal-data`
- **frozen**:
  - **hash**: `sha256:6ebf7def43983e1515cc8b1dff887431af8bb7980e62fa073a8fc73d6af1b0ab`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Owner

- **party**: `platform`
- **name**: `The phone's contact picker`

## Implementations

- **android**:
  - **module**: `native/android/contacts`
- **ios**:
  - **module**: `native/ios/DeviceContacts`

## Types

- **types**:
  - item 1
    - **value**:
      - **id**: `Picked`
      - **title**: Picked contact
      - **description**: The one contact the user picked.
      - **origin**:
        - item 1
          - **brief**: `A-2`
      - **fields**:
        - `name` — Name
          - **description**: The contact's display name.
          - **type**: `string`
        - `reference` — Reference
          - **description**: An opaque reference to the contact; it says nothing about the person.
          - **type**: `string`

## Operations


### `pick` — Pick a contact

Shows the phone's picker and gives the one contact chosen.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **input**: none
- **output**: `Picked`
- **raises**:
  - item 1
    - **error**: `Denied`
    - **effect**: `none`
  - item 2
    - **error**: `Cancelled`
    - **effect**: `none`
- **timing**:
  - **mode**: `suspending`
  - **timeoutMs**: `600000`
  - **onTimeout**: `Cancelled`
- **threading**:
  - **call**: `main`
  - **completion**: `main`

## Errors


### `Denied` — Access refused

The user refused access to contacts.

- **origin**:
  - item 1
    - **brief**: `R-9`

### `Cancelled` — Cancelled

The user closed the picker without choosing.

- **origin**:
  - item 1
    - **brief**: `R-8`

## Protocol

- **initial**: `idle`
- **states**:
  - `idle` — Idle
    - **description**: No picker is shown.
- **transitions**:
  - `pickWhenIdle` — Pick when idle
    - **description**: The picker can be shown when none is shown.
    - **from**: `idle`
    - **event**: `pick`
    - **to**: `idle`

## Capabilities

- **capabilities**:
  - item 1
    - **capability**: `contacts`
    - **purpose**:
      - **en**: `To add a friend from your contacts. Only the name is kept.`
      - **it**: `Per aggiungere un amico dai tuoi contatti. Viene tenuto solo il nome.`
    - **required**: `false`

## Data

- **data**:
  - item 1
    - **kind**: `name`
    - **leaves**: `false`
    - **linked**: `false`
    - **tracking**: `false`
