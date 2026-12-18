# `lend.app` — Lend

The Lend app.

- **sherpa**: `1.0`
- **kind**: `composition`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-1`
  - item 2
    - **brief**: `A-7`
- **requires**:
  - item 1
    - **ir**: `lend.loans`
    - **as**: `loans`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:0c2afa2e2a13cd244999e6c67e86fff8f59d7a5251bf88888b111fbf849f3c5b`
  - item 2
    - **ir**: `lend.friends`
    - **as**: `friends`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:8fac14c2b7ab98a973977e61b1b3eb29682455163b5a3d4870158d48817d86d4`
  - item 3
    - **ir**: `lend.loan-store`
    - **as**: `store`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:44b7609ed29406652b99093b69d674631d5e1d104c32c56a04c1b04658c51c90`
  - item 4
    - **ir**: `lend.reminders`
    - **as**: `reminders`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:aa65e683ac9035b2a31c3e9dabd15d3878c7a83f4caa678eb0bdedbab2a01c39`
  - item 5
    - **ir**: `lend.contacts`
    - **as**: `contacts`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:aa65e683ac9035b2a31c3e9dabd15d3878c7a83f4caa678eb0bdedbab2a01c39`
  - item 6
    - **ir**: `lend.clock`
    - **as**: `clock`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:aa65e683ac9035b2a31c3e9dabd15d3878c7a83f4caa678eb0bdedbab2a01c39`
- **provides**: none
- **risk**:
  - **level**: `medium`
  - **reasons**: `personal-data`
- **frozen**:
  - **hash**: `sha256:c3e923f0b48818dbf193e9b58b8f55ab81fc3fc34702b658434d90c1171d2ffc`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## App

- **name**: `Lend`
- **targets**: `ios`, `android`

## Features


### `loansFeature` — Loans

The loans feature.

- **origin**:
  - item 1
    - **brief**: `A-7`
- **feature**: `loans`

### `friendsFeature` — Friends

The friends feature.

- **origin**:
  - item 1
    - **brief**: `A-7`
- **feature**: `friends`

## Entry

### `start` — Start

The app opens straight to the loans.

- **origin**:
  - item 1
    - **brief**: `A-3`
- **to**: `loans.main`

## Wiring


### `oneStore` — One store

One loan store for the life of the app, shared by both features.

- **origin**:
  - item 1
    - **brief**: `A-7`
- **port**: `store`
- **consumers**: `loans`, `friends`
- **scope**: `app`

### `reminderService` — Reminders

The reminders, for the loans.

- **origin**:
  - item 1
    - **brief**: `A-6`
- **port**: `reminders`
- **consumers**: `loans`
- **scope**: `app`

### `clockService` — Clock

The clock, for the loans.

- **origin**:
  - item 1
    - **brief**: `A-6`
- **port**: `clock`
- **consumers**: `loans`
- **scope**: `app`

### `contactPicker` — Contact picker

The contact picker, for the friends.

- **origin**:
  - item 1
    - **brief**: `A-2`
- **port**: `contacts`
- **consumers**: `friends`
- **scope**: `feature`

## Navigation


### `toFriends` — To friends

The loans open the friends.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **from**: `loans.openFriends`
- **to**: `friends.main`

## Scenarios


### `friendsAndBack` — The friends open over the loans and close back to them

The user taps Friends on the loan list, sees the friends, and goes back to the loans.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **covers**: `toFriends`
- **start**:
  - **entry**: `start`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `loans.LoanList`
      - **state**: `ready`
      - **visible**: `friendsButton`
  - item 2
    - **send**:
      - **event**: `friendsTapped`
  - item 3
    - **expect**:
      - **screen**: `friends.FriendList`
      - **state**: `ready`
  - item 4
    - **back**: none
  - item 5
    - **expect**:
      - **screen**: `loans.LoanList`
      - **state**: `ready`
