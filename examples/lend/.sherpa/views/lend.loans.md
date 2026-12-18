# `lend.loans` — Loans

Lists the loans, records a new one and marks one returned or lost.

- **sherpa**: `1.0`
- **kind**: `feature`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-1`
  - item 2
    - **brief**: `R-2`
- **requires**:
  - item 1
    - **ir**: `lend.domain`
    - **as**: `domain`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:6bd121e99a961a75643d09be234e7a90cd7309add8ee7f9cbd8fdf759fcf9417`
  - item 2
    - **ir**: `lend.loan-store`
    - **as**: `store`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:24ad628cc298cb50bb54961462d5c4fbf228ad351ab93f46edbb64d4acef3b4e`
  - item 3
    - **ir**: `lend.reminders`
    - **as**: `reminders`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:48483a4294d0a4d8c457a489654931429c3da25530f35b9e14d9ac89e3c2d13f`
  - item 4
    - **ir**: `lend.clock`
    - **as**: `clock`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:f51eee1accc5a9ea6f3101e2aece2b0403a69afcbd7a958d9471b1629b8e9d10`
- **provides**: `main`, `openFriends`
- **profiles**:
  - `motion`
    - **version**: `^1.0.0`
- **assets**:
  - `loansText` — Loan texts
    - **description**: The words of the loans feature, in English and Italian.
    - **path**: `strings/loans.csv`
    - **format**: `strings`
    - **formatVersion**: `1`
    - **hash**: `sha256:444301285fd8a9fe0b273509849313a3d099dfb635b3e3089db961be1861d915`
  - `motionTokens` — Motion tokens
    - **description**: The durations, easings and transitions of the app's moves.
    - **path**: `tokens/motion.tokens.json`
    - **format**: `dtcg`
    - **formatVersion**: `2025.10`
    - **hash**: `sha256:82297a13cdaad81c568543482a01b11d6a679c490f33b93f07e85814c32d1a44`
- **ladder**:
  - item 1
    - **element**: `openLoan`
    - **rung**: `L1`
    - **origin**:
      - item 1
        - **brief**: `R-4`
    - **rejected**:
      - item 1
        - **rung**: `L0`
        - **reason**: `The core IR says that a screen opens, not how the change looks.`
- **risk**:
  - **level**: `medium`
  - **reasons**: `personal-data`
- **frozen**:
  - **hash**: `sha256:15eed2b728325af27bf90d11425205d6de9fd440cd32d113eaf27a1b8b2f41f1`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Use cases


### `loadLoans` — Load the open loans

Gives the loans that are lent or due.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **input**: none
- **output**: `list<domain.Loan>`
- **errors**: `LoadFailed`
- **steps**:
  - item 1
    - **call**:
      - **id**: `readLoans`
      - **title**: Read the loans
      - **description**: Reads every stored loan.
      - **operation**: `store.listLoans`
      - **with**: none
      - **as**: `all`
      - **errors**:
        - **Unavailable**: `LoadFailed`
  - item 2
    - **return**:
      - **id**: `giveOpen`
      - **title**: Give the open ones
      - **description**: Keeps the loans that are lent or due.
      - **value**: `all.filter(l, l.status == "lent" || l.status == "due")`

### `loadFriends` — Load the friends

Gives every saved friend, to lend to one of them.

- **origin**:
  - item 1
    - **brief**: `R-2`
  - item 2
    - **brief**: `R-13`
- **input**: none
- **output**: `list<domain.Friend>`
- **errors**: `LoadFailed`
- **steps**:
  - item 1
    - **call**:
      - **id**: `readFriends`
      - **title**: Read the friends
      - **description**: Reads every stored friend.
      - **operation**: `store.listFriends`
      - **with**: none
      - **as**: `friends`
      - **errors**:
        - **Unavailable**: `LoadFailed`
  - item 2
    - **return**:
      - **id**: `giveFriends`
      - **title**: Give the friends
      - **description**: Gives the friends read.
      - **value**: `friends`

### `lendThing` — Lend a thing

Records that a thing was lent to a friend and asks for its reminder.

- **origin**:
  - item 1
    - **brief**: `R-2`
  - item 2
    - **brief**: `R-6`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `thing` | `string` | Thing | What was lent. |
| `friend` | `domain.Friend` | Friend | Who has it. |
| `dueDays` | `int` | Days until due | How many days from today the thing is due back. |

- **output**: `domain.Loan`
- **errors**: `InvalidLoan`, `SaveFailed`, `SaveUncertain`, `ReminderFailed`
- **steps**:
  - item 1
    - **call**:
      - **id**: `readClock`
      - **title**: Read the time
      - **description**: Takes the current time as the lent date.
      - **operation**: `clock.now`
      - **with**: none
      - **as**: `now`
      - **errors**:
        - **Unavailable**: `SaveFailed`
  - item 2
    - **let**:
      - **id**: `makeDraft`
      - **title**: Make the loan
      - **description**: The new loan, lent now and due after the days chosen.
      - **name**: `draft`
      - **type**: `domain.Loan`
      - **value**: `domain.Loan{id: "", thing: thing, friend: friend, lentOn: now, dueOn: now + duration(string(dueDays * 24) + "h"), status: "lent"}`
  - item 3
    - **check**:
      - **id**: `validDraft`
      - **title**: The loan keeps its rules
      - **description**: The thing is named and the due date is within a year.
      - **value**: `draft`
      - **type**: `domain.Loan`
      - **else**: `InvalidLoan`
  - item 4
    - **call**:
      - **id**: `storeIt`
      - **title**: Store the loan
      - **description**: Saves the new loan.
      - **operation**: `store.saveLoan`
      - **with**:
        - **loan**: `draft`
      - **as**: `saved`
      - **errors**:
        - **TimedOut**: `SaveUncertain`
        - **Unavailable**: `SaveFailed`
  - item 5
    - **call**:
      - **id**: `remind`
      - **title**: Ask for the reminder
      - **description**: Schedules the reminder for the due date.
      - **operation**: `reminders.schedule`
      - **with**:
        - **loan**: `saved`
      - **as**: `scheduled`
      - **errors**:
        - **Unavailable**: `ReminderFailed`
  - item 6
    - **return**:
      - **id**: `giveSaved`
      - **title**: Give the stored loan
      - **description**: Gives the loan as stored.
      - **value**: `saved`

### `returnLoan` — Mark returned

Records that a lent thing came back and cancels its reminder.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loan` | `domain.Loan` | Loan | The loan that came back. |

- **output**: `domain.Loan`
- **errors**: `NotOnLoan`, `SaveFailed`, `SaveUncertain`, `ReminderFailed`
- **steps**:
  - item 1
    - **apply**:
      - **id**: `giveBack`
      - **title**: Give it back
      - **description**: The loan becomes returned.
      - **machine**: `domain.LoanLifecycle`
      - **event**: `markReturned`
      - **to**: `loan`
      - **as**: `returned`
      - **else**: `NotOnLoan`
  - item 2
    - **call**:
      - **id**: `storeReturned`
      - **title**: Store the returned loan
      - **description**: Saves the loan as returned.
      - **operation**: `store.saveLoan`
      - **with**:
        - **loan**: `returned`
      - **as**: `saved`
      - **errors**:
        - **TimedOut**: `SaveUncertain`
        - **Unavailable**: `SaveFailed`
  - item 3
    - **call**:
      - **id**: `cancelReturned`
      - **title**: Cancel the reminder
      - **description**: No reminder for a returned loan.
      - **operation**: `reminders.cancel`
      - **with**:
        - **loanId**: `saved.id`
      - **errors**:
        - **Unavailable**: `ReminderFailed`
  - item 4
    - **return**:
      - **id**: `giveReturned`
      - **title**: Give the returned loan
      - **description**: Gives the loan as stored.
      - **value**: `saved`

### `loseLoan` — Mark lost

Records that a lent thing is not coming back and cancels its reminder.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loan` | `domain.Loan` | Loan | The loan that is lost. |

- **output**: `domain.Loan`
- **errors**: `NotOnLoan`, `SaveFailed`, `SaveUncertain`, `ReminderFailed`
- **steps**:
  - item 1
    - **apply**:
      - **id**: `giveUp`
      - **title**: Give it up
      - **description**: The loan becomes lost.
      - **machine**: `domain.LoanLifecycle`
      - **event**: `markLost`
      - **to**: `loan`
      - **as**: `lost`
      - **else**: `NotOnLoan`
  - item 2
    - **call**:
      - **id**: `storeLost`
      - **title**: Store the lost loan
      - **description**: Saves the loan as lost.
      - **operation**: `store.saveLoan`
      - **with**:
        - **loan**: `lost`
      - **as**: `saved`
      - **errors**:
        - **TimedOut**: `SaveUncertain`
        - **Unavailable**: `SaveFailed`
  - item 3
    - **call**:
      - **id**: `cancelLost`
      - **title**: Cancel the reminder
      - **description**: No reminder for a lost loan.
      - **operation**: `reminders.cancel`
      - **with**:
        - **loanId**: `saved.id`
      - **errors**:
        - **Unavailable**: `ReminderFailed`
  - item 4
    - **return**:
      - **id**: `giveLost`
      - **title**: Give the lost loan
      - **description**: Gives the loan as stored.
      - **value**: `saved`

## Errors


### `LoadFailed` — Could not load

The store could not be read.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **handling**: `retry`
- **outcome**:
  - **surface**: `blocking`
  - **message**: `loadFailed`

### `InvalidLoan` — Invalid loan

The thing has no name or the due date is out of range.

- **origin**:
  - item 1
    - **brief**: `R-2`
- **handling**: `correct`
- **outcome**:
  - **surface**: `field`
  - **message**: `thingMissing`

### `SaveFailed` — Not saved

The store refused the save; nothing changed.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **handling**: `retry`
- **outcome**:
  - **surface**: `notice`
  - **message**: `saveFailed`

### `SaveUncertain` — Maybe not saved

The store did not answer in time; the loan may or may not be stored.

- **origin**:
  - item 1
    - **brief**: `R-11`
- **handling**: `acknowledge`
- **outcome**:
  - **surface**: `blocking`
  - **message**: `saveUncertain`

### `NotOnLoan` — Already closed

The loan was already returned or lost.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **handling**: `acknowledge`
- **outcome**:
  - **surface**: `notice`
  - **message**: `alreadyClosed`

### `ReminderFailed` — Reminder not changed

The loan was saved but its reminder could not be changed.

- **origin**:
  - item 1
    - **brief**: `R-6`
- **handling**: `acknowledge`
- **outcome**:
  - **surface**: `notice`
  - **message**: `reminderFailed`

## Screens


### `LoanList` — Loan list

The loans that are lent or due, due ones first.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **fields**:
  - `loans` — Loans
    - **description**: The open loans shown.
    - **type**: `list<domain.Loan>`
    - **initial**: `[]`
  - `failure` — Failure
    - **description**: The error of the last load, if any.
    - **type**: `string`
    - **initial**: `""`
- **machine**:
  - **initial**: `loading`
  - **states**:
    - `loading` — Loading
      - **description**: The loans are being read.
      - **entry**:
        - item 1
          - **run**:
            - **useCase**: `loadLoans`
            - **onSuccess**: `loaded`
            - **onFailure**: `loadFailed`
    - `ready` — Ready
      - **description**: The loans are shown.
    - `failed` — Failed
      - **description**: The loans could not be read.
  - **events**:
    - `loaded` — Loaded
      - **description**: The loans were read.
      - **params**:
        - `result` — Result
          - **description**: The open loans.
          - **type**: `list<domain.Loan>`
    - `loadFailed` — Load failed
      - **description**: The loans could not be read.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `refreshed` — Refreshed
      - **description**: The list is shown again after another screen closed.
    - `openTapped` — Open tapped
      - **description**: The user opens a loan.
      - **params**:
        - `loan` — Loan
          - **description**: The loan opened.
          - **type**: `domain.Loan`
    - `newTapped` — New tapped
      - **description**: The user starts a new loan.
    - `retryTapped` — Retry tapped
      - **description**: The user tries the load again.
    - `friendsTapped` — Friends tapped
      - **description**: The user opens the friends.
  - **transitions**:
    - `gotLoans` — Got the loans
      - **description**: Shows the loans read.
      - **from**: `loading`
      - **event**: `loaded`
      - **to**: `ready`
      - **assign**:
        - **loans**: `result`
    - `noLoans` — No loans read
      - **description**: Shows that the loans could not be read.
      - **from**: `loading`
      - **event**: `loadFailed`
      - **to**: `failed`
      - **assign**:
        - **failure**: `error`
    - `openOne` — Open one
      - **description**: Shows the loan's detail.
      - **from**: `ready`
      - **event**: `openTapped`
      - **to**: `ready`
      - **effects**:
        - item 1
          - **navigate**: `openLoan`
    - `newOne` — New one
      - **description**: Shows the lend form.
      - **from**: `ready`
      - **event**: `newTapped`
      - **to**: `ready`
      - **effects**:
        - item 1
          - **navigate**: `openNew`
    - `reload` — Reload
      - **description**: Reads the loans again when the list shows again.
      - **from**: `ready`, `failed`
      - **event**: `refreshed`
      - **to**: `loading`
    - `retry` — Retry
      - **description**: Reads the loans again.
      - **from**: `failed`
      - **event**: `retryTapped`
      - **to**: `loading`
    - `toFriends` — To friends
      - **description**: The friends open over the list.
      - **from**: `ready`
      - **event**: `friendsTapped`
      - **to**: `ready`
      - **effects**:
        - item 1
          - **exit**:
            - **id**: `openFriends`
  - **ignored**:
    - item 1
      - **rationale**: The list waits for the store.
      - **states**: `loading`
      - **events**: `refreshed`, `openTapped`, `newTapped`, `retryTapped`, `friendsTapped`
    - item 2
      - **rationale**: Nothing is being read.
      - **states**: `ready`
      - **events**: `loaded`, `loadFailed`, `retryTapped`
    - item 3
      - **rationale**: Only a retry is offered.
      - **states**: `failed`
      - **events**: `loaded`, `loadFailed`, `openTapped`, `newTapped`, `friendsTapped`
- **view**:
  - **title**: loansTitle
  - **nodes**:
    - item 1
      - **progress**:
        - **id**: `busy`
        - **title**: Busy
        - **description**: Shown while the loans are read.
        - **visibleWhen**: `state == "loading"`
        - **accessibility**:
          - **label**: `loading`
    - item 2
      - **message**:
        - **id**: `loadError`
        - **title**: Load error
        - **description**: Says the loans could not be read.
        - **text**: `loadFailed`
        - **severity**: `error`
        - **children**:
          - item 1
            - **action**:
              - **id**: `retryButton`
              - **title**: Retry
              - **description**: Reads the loans again.
              - **text**: `retry`
              - **role**: `primary`
              - **send**:
                - **event**: `retryTapped`
        - **visibleWhen**: `state == "failed"`
    - item 3
      - **message**:
        - **id**: `noLoans`
        - **title**: No loans
        - **description**: Says nothing is lent.
        - **text**: `noLoans`
        - **severity**: `info`
        - **visibleWhen**: `state == "ready" && size(loans) == 0`
    - item 4
      - **list**:
        - **id**: `loanRows`
        - **title**: Loan rows
        - **description**: One row per open loan.
        - **items**:
          - **in**: `loans`
          - **as**: `loan`
          - **key**: `loan.id`
        - **children**:
          - item 1
            - **text**:
              - **id**: `loanRow`
              - **title**: Loan row
              - **description**: The thing and who has it.
              - **text**: `loanRow`
              - **args**:
                - **friend**: `loan.friend.name`
                - **thing**: `loan.thing`
          - item 2
            - **text**:
              - **id**: `dueBadge`
              - **title**: Due badge
              - **description**: Marks a loan that is due.
              - **text**: `dueBadge`
              - **visibleWhen**: `loan.status == "due"`
          - item 3
            - **action**:
              - **id**: `openLoanButton`
              - **title**: Open loan
              - **description**: Opens the loan's detail.
              - **text**: `open`
              - **role**: `navigation`
              - **send**:
                - **event**: `openTapped`
                - **with**:
                  - **loan**: `loan`
    - item 5
      - **action**:
        - **id**: `newLoanButton`
        - **title**: New loan
        - **description**: Starts a new loan.
        - **text**: `newLoan`
        - **role**: `primary`
        - **send**:
          - **event**: `newTapped`
        - **visibleWhen**: `state == "ready"`
    - item 6
      - **action**:
        - **id**: `friendsButton`
        - **title**: Friends
        - **description**: Opens the friends.
        - **text**: `friends`
        - **role**: `navigation`
        - **send**:
          - **event**: `friendsTapped`
        - **visibleWhen**: `state == "ready"`

### `LoanDetail` — Loan detail

One loan, with actions to mark it returned or lost.

- **origin**:
  - item 1
    - **brief**: `R-4`
  - item 2
    - **brief**: `R-5`
- **params**:

| ID | Type | Title | Description |
|---|---|---|---|
| `loan` | `domain.Loan` | Loan | The loan shown. |

- **fields**:
  - `current` — Current
    - **description**: The loan as last saved.
    - **type**: `domain.Loan`
    - **initial**: `loan`
  - `failure` — Failure
    - **description**: The error of the last action, if any.
    - **type**: `string`
    - **initial**: `""`
- **machine**:
  - **initial**: `viewing`
  - **states**:
    - `viewing` — Viewing
      - **description**: The loan is shown.
    - `saving` — Saving
      - **description**: The change is being stored; while it's saving, both buttons are off.
    - `settled` — Settled
      - **description**: The change ended in a way the user must read before closing.
    - `closed` — Closed
      - **description**: The screen is closed.
      - **terminal**: `true`
  - **events**:
    - `returnTapped` — Return tapped
      - **description**: The user marks the loan returned.
    - `lostTapped` — Lost tapped
      - **description**: The user marks the loan lost.
    - `done` — Done
      - **description**: The change was stored.
      - **params**:
        - `result` — Result
          - **description**: The loan as stored.
          - **type**: `domain.Loan`
    - `changeFailed` — Change failed
      - **description**: The change ended with an error.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `closeTapped` — Close tapped
      - **description**: The user closes the screen.
  - **transitions**:
    - `markReturned` — Mark returned
      - **description**: Stores the loan as returned.
      - **from**: `viewing`
      - **event**: `returnTapped`
      - **to**: `saving`
      - **assign**:
        - **failure**: `""`
      - **effects**:
        - item 1
          - **run**:
            - **useCase**: `returnLoan`
            - **with**:
              - **loan**: `current`
            - **onSuccess**: `done`
            - **onFailure**: `changeFailed`
    - `markLost` — Mark lost
      - **description**: Stores the loan as lost.
      - **from**: `viewing`
      - **event**: `lostTapped`
      - **to**: `saving`
      - **assign**:
        - **failure**: `""`
      - **effects**:
        - item 1
          - **run**:
            - **useCase**: `loseLoan`
            - **with**:
              - **loan**: `current`
            - **onSuccess**: `done`
            - **onFailure**: `changeFailed`
    - `finished` — Finished
      - **description**: Goes back to the list, which reloads.
      - **from**: `saving`
      - **event**: `done`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `backToList`
    - `canRetry` — Can retry
      - **description**: Shows the error; the user may try again.
      - **from**: `saving`
      - **event**: `changeFailed`
      - **to**: `viewing`
      - **guard**: `error == "SaveFailed" || error == "NotOnLoan"`
      - **assign**:
        - **failure**: `error`
    - `mustRead` — Must read
      - **description**: Shows what happened; only closing is left.
      - **from**: `saving`
      - **event**: `changeFailed`
      - **to**: `settled`
      - **assign**:
        - **failure**: `error`
    - `close` — Close
      - **description**: Goes back to the list, which reloads.
      - **from**: `viewing`, `settled`
      - **event**: `closeTapped`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `backToList`
  - **ignored**:
    - item 1
      - **rationale**: Nothing is being stored.
      - **states**: `viewing`
      - **events**: `done`, `changeFailed`
    - item 2
      - **rationale**: The screen waits for the store.
      - **states**: `saving`
      - **events**: `returnTapped`, `lostTapped`, `closeTapped`
    - item 3
      - **rationale**: Only closing is left.
      - **states**: `settled`
      - **events**: `returnTapped`, `lostTapped`, `done`, `changeFailed`
- **view**:
  - **title**: loanTitle
  - **nodes**:
    - item 1
      - **text**:
        - **id**: `thingText`
        - **title**: Thing
        - **description**: What was lent.
        - **value**: `current.thing`
    - item 2
      - **text**:
        - **id**: `friendText`
        - **title**: Friend
        - **description**: Who has it.
        - **value**: `current.friend.name`
    - item 3
      - **text**:
        - **id**: `lentText`
        - **title**: Lent on
        - **description**: When it was lent.
        - **text**: `lentOn`
        - **args**:
          - **date**: `string(current.lentOn)`
    - item 4
      - **text**:
        - **id**: `dueText`
        - **title**: Due on
        - **description**: When it is due back.
        - **text**: `dueOn`
        - **args**:
          - **date**: `string(current.dueOn)`
    - item 5
      - **text**:
        - **id**: `statusText`
        - **title**: Status
        - **description**: Lent, due, returned or lost.
        - **text**: `status`
        - **args**:
          - **status**: `current.status`
    - item 6
      - **text**:
        - **id**: `noteText`
        - **title**: Note
        - **description**: The user's note, if any.
        - **value**: `current.note.orValue("")`
        - **visibleWhen**: `current.note.hasValue()`
    - item 7
      - **action**:
        - **id**: `returnButton`
        - **title**: Mark returned
        - **description**: Marks the loan returned.
        - **text**: `markReturned`
        - **role**: `primary`
        - **send**:
          - **event**: `returnTapped`
        - **visibleWhen**: `state == "viewing"`
    - item 8
      - **action**:
        - **id**: `lostButton`
        - **title**: Mark lost
        - **description**: Marks the loan lost.
        - **text**: `markLost`
        - **role**: `destructive`
        - **send**:
          - **event**: `lostTapped`
        - **visibleWhen**: `state == "viewing"`
    - item 9
      - **progress**:
        - **id**: `savingBusy`
        - **title**: Saving
        - **description**: Shown while the change is stored.
        - **visibleWhen**: `state == "saving"`
        - **accessibility**:
          - **label**: `saving`
    - item 10
      - **message**:
        - **id**: `saveError`
        - **title**: Save error
        - **description**: Says the change was not saved.
        - **text**: `saveFailed`
        - **severity**: `error`
        - **visibleWhen**: `failure == "SaveFailed"`
        - **accessibility**:
          - **announce**: `true`
    - item 11
      - **message**:
        - **id**: `closedNote`
        - **title**: Already closed
        - **description**: Says the loan was already returned or lost.
        - **text**: `alreadyClosed`
        - **severity**: `info`
        - **visibleWhen**: `failure == "NotOnLoan"`
    - item 12
      - **message**:
        - **id**: `uncertainNote`
        - **title**: Maybe not saved
        - **description**: Says the change may not have been saved.
        - **text**: `saveUncertain`
        - **severity**: `info`
        - **visibleWhen**: `failure == "SaveUncertain"`
    - item 13
      - **message**:
        - **id**: `reminderNote`
        - **title**: Reminder not changed
        - **description**: Says the reminder could not be changed.
        - **text**: `reminderFailed`
        - **severity**: `info`
        - **visibleWhen**: `failure == "ReminderFailed"`
    - item 14
      - **action**:
        - **id**: `closeDetail`
        - **title**: Close
        - **description**: Goes back to the list.
        - **text**: `close`
        - **role**: `navigation`
        - **send**:
          - **event**: `closeTapped`
        - **visibleWhen**: `state != "saving"`

### `AddLoan` — Lend form

Records a thing lent to one saved friend.

- **origin**:
  - item 1
    - **brief**: `R-2`
  - item 2
    - **brief**: `R-13`
- **fields**:
  - `friends` — Friends
    - **description**: The saved friends to choose from.
    - **type**: `list<domain.Friend>`
    - **initial**: `[]`
  - `thing` — Thing
    - **description**: What is lent, as typed.
    - **type**: `string`
    - **initial**: `""`
  - `friend` — Friend
    - **description**: The friend chosen; empty ID until one is chosen.
    - **type**: `domain.Friend`
    - **initial**: `domain.Friend{id: "", name: ""}`
  - `dueDays` — Days until due
    - **description**: Two weeks unless changed.
    - **type**: `int`
    - **initial**: `14`
  - `failure` — Failure
    - **description**: The error of the last save, if any.
    - **type**: `string`
    - **initial**: `""`
- **derived**:
  - `canSave` — Can save
    - **description**: A thing is named and a friend chosen.
    - **type**: `bool`
    - **expr**: `state == "editing" && thing.trim() != "" && friend.id != ""`
- **machine**:
  - **initial**: `loading`
  - **states**:
    - `loading` — Loading
      - **description**: The friends are being read.
      - **entry**:
        - item 1
          - **run**:
            - **useCase**: `loadFriends`
            - **onSuccess**: `friendsLoaded`
            - **onFailure**: `friendsFailed`
    - `editing` — Editing
      - **description**: The user fills the form.
    - `saving` — Saving
      - **description**: The loan is being stored.
    - `settled` — Settled
      - **description**: The save ended in a way the user must read before closing.
    - `closed` — Closed
      - **description**: The form is closed.
      - **terminal**: `true`
  - **events**:
    - `friendsLoaded` — Friends loaded
      - **description**: The friends were read.
      - **params**:
        - `result` — Result
          - **description**: The friends.
          - **type**: `list<domain.Friend>`
    - `friendsFailed` — Friends failed
      - **description**: The friends could not be read.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `thingChanged` — Thing changed
      - **description**: The user types what is lent.
      - **params**:
        - `value` — Value
          - **description**: The text typed.
          - **type**: `string`
    - `friendPicked` — Friend picked
      - **description**: The user picks a friend.
      - **params**:
        - `picked` — Picked
          - **description**: The friend picked.
          - **type**: `domain.Friend`
    - `soonerTapped` — Sooner tapped
      - **description**: The due date moves a week earlier.
    - `laterTapped` — Later tapped
      - **description**: The due date moves a week later.
    - `saveTapped` — Save tapped
      - **description**: The user saves the loan.
    - `saved` — Saved
      - **description**: The loan was stored.
      - **params**:
        - `result` — Result
          - **description**: The loan as stored.
          - **type**: `domain.Loan`
    - `saveFailed` — Save failed
      - **description**: The save ended with an error.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `closeTapped` — Close tapped
      - **description**: The user closes the form.
  - **transitions**:
    - `gotFriends` — Got the friends
      - **description**: Shows the form.
      - **from**: `loading`
      - **event**: `friendsLoaded`
      - **to**: `editing`
      - **assign**:
        - **friends**: `result`
    - `noFriends` — No friends read
      - **description**: Shows what happened; only closing is left.
      - **from**: `loading`
      - **event**: `friendsFailed`
      - **to**: `settled`
      - **assign**:
        - **failure**: `error`
    - `edit` — Edit
      - **description**: Keeps what is typed.
      - **from**: `editing`
      - **event**: `thingChanged`
      - **to**: `editing`
      - **assign**:
        - **thing**: `value`
    - `pick` — Pick
      - **description**: Keeps the friend picked.
      - **from**: `editing`
      - **event**: `friendPicked`
      - **to**: `editing`
      - **assign**:
        - **friend**: `picked`
    - `sooner` — Sooner
      - **description**: Moves the due date a week earlier, not before tomorrow.
      - **from**: `editing`
      - **event**: `soonerTapped`
      - **to**: `editing`
      - **guard**: `dueDays > 7`
      - **assign**:
        - **dueDays**: `dueDays - 7`
    - `notSooner` — Not sooner
      - **description**: The due date is already within a week.
      - **from**: `editing`
      - **event**: `soonerTapped`
      - **to**: `editing`
    - `later` — Later
      - **description**: Moves the due date a week later, within a year.
      - **from**: `editing`
      - **event**: `laterTapped`
      - **to**: `editing`
      - **guard**: `dueDays <= 358`
      - **assign**:
        - **dueDays**: `dueDays + 7`
    - `notLater` — Not later
      - **description**: The due date is already near the year's limit.
      - **from**: `editing`
      - **event**: `laterTapped`
      - **to**: `editing`
    - `save` — Save
      - **description**: Stores the loan when the form is complete.
      - **from**: `editing`
      - **event**: `saveTapped`
      - **to**: `saving`
      - **guard**: `canSave`
      - **assign**:
        - **failure**: `""`
      - **effects**:
        - item 1
          - **run**:
            - **useCase**: `lendThing`
            - **with**:
              - **dueDays**: `dueDays`
              - **friend**: `friend`
              - **thing**: `thing`
            - **onSuccess**: `saved`
            - **onFailure**: `saveFailed`
    - `notYet` — Not yet
      - **description**: The form is not complete.
      - **from**: `editing`
      - **event**: `saveTapped`
      - **to**: `editing`
    - `finish` — Finish
      - **description**: Goes back to the list, which reloads.
      - **from**: `saving`
      - **event**: `saved`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `closeNew`
    - `retryable` — Retryable
      - **description**: Shows the error; the user may correct or try again.
      - **from**: `saving`
      - **event**: `saveFailed`
      - **to**: `editing`
      - **guard**: `error == "SaveFailed" || error == "InvalidLoan"`
      - **assign**:
        - **failure**: `error`
    - `unsure` — Unsure
      - **description**: Shows what happened; only closing is left.
      - **from**: `saving`
      - **event**: `saveFailed`
      - **to**: `settled`
      - **assign**:
        - **failure**: `error`
    - `close` — Close
      - **description**: Goes back to the list, which reloads.
      - **from**: `editing`, `settled`
      - **event**: `closeTapped`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `closeNew`
  - **ignored**:
    - item 1
      - **rationale**: The form waits for the friends.
      - **states**: `loading`
      - **events**: `thingChanged`, `friendPicked`, `soonerTapped`, `laterTapped`, `saveTapped`, `saved`, `saveFailed`, `closeTapped`
    - item 2
      - **rationale**: Nothing is being read or stored.
      - **states**: `editing`
      - **events**: `friendsLoaded`, `friendsFailed`, `saved`, `saveFailed`
    - item 3
      - **rationale**: The form waits for the store.
      - **states**: `saving`
      - **events**: `friendsLoaded`, `friendsFailed`, `thingChanged`, `friendPicked`, `soonerTapped`, `laterTapped`, `saveTapped`, `closeTapped`
    - item 4
      - **rationale**: Only closing is left.
      - **states**: `settled`
      - **events**: `friendsLoaded`, `friendsFailed`, `thingChanged`, `friendPicked`, `soonerTapped`, `laterTapped`, `saveTapped`, `saved`, `saveFailed`
- **view**:
  - **title**: newLoanTitle
  - **nodes**:
    - item 1
      - **progress**:
        - **id**: `friendsBusy`
        - **title**: Loading friends
        - **description**: Shown while the friends are read.
        - **visibleWhen**: `state == "loading"`
        - **accessibility**:
          - **label**: `loading`
    - item 2
      - **message**:
        - **id**: `addFriendFirst`
        - **title**: Add a friend first
        - **description**: Says a loan needs a saved friend.
        - **text**: `addFriendFirst`
        - **severity**: `info`
        - **visibleWhen**: `state == "editing" && size(friends) == 0`
    - item 3
      - **input**:
        - **id**: `thingInput`
        - **title**: Thing
        - **description**: What is lent.
        - **text**: `thingLabel`
        - **value**: `thing`
        - **lines**: `single`
        - **send**:
          - **event**: `thingChanged`
        - **error**:
          - **when**: `failure == "InvalidLoan"`
          - **text**: `thingMissing`
    - item 4
      - **list**:
        - **id**: `friendRows`
        - **title**: Friends
        - **description**: One choice per saved friend.
        - **items**:
          - **in**: `friends`
          - **as**: `one`
          - **key**: `one.id`
        - **children**:
          - item 1
            - **action**:
              - **id**: `pickFriend`
              - **title**: Pick friend
              - **description**: Lends to this friend.
              - **text**: `pickFriend`
              - **role**: `secondary`
              - **send**:
                - **event**: `friendPicked`
                - **with**:
                  - **picked**: `one`
              - **accessibility**:
                - **label**: `pickFriendLabel`
                - **labelArgs**:
                  - **name**: `one.name`
    - item 5
      - **text**:
        - **id**: `chosenText`
        - **title**: Chosen friend
        - **description**: The friend chosen.
        - **value**: `friend.name`
        - **visibleWhen**: `friend.id != ""`
    - item 6
      - **text**:
        - **id**: `dueText`
        - **title**: Due in
        - **description**: How many days until the thing is due.
        - **text**: `dueIn`
        - **args**:
          - **days**: `string(dueDays)`
    - item 7
      - **action**:
        - **id**: `soonerButton`
        - **title**: Sooner
        - **description**: Moves the due date a week earlier.
        - **text**: `sooner`
        - **role**: `secondary`
        - **send**:
          - **event**: `soonerTapped`
    - item 8
      - **action**:
        - **id**: `laterButton`
        - **title**: Later
        - **description**: Moves the due date a week later.
        - **text**: `later`
        - **role**: `secondary`
        - **send**:
          - **event**: `laterTapped`
    - item 9
      - **action**:
        - **id**: `saveLoan`
        - **title**: Save
        - **description**: Stores the loan.
        - **text**: `save`
        - **role**: `primary`
        - **send**:
          - **event**: `saveTapped`
        - **enabledWhen**: `canSave`
    - item 10
      - **progress**:
        - **id**: `savingBusy`
        - **title**: Saving
        - **description**: Shown while the loan is stored.
        - **visibleWhen**: `state == "saving"`
        - **accessibility**:
          - **label**: `saving`
    - item 11
      - **message**:
        - **id**: `saveError`
        - **title**: Save error
        - **description**: Says the loan was not saved.
        - **text**: `saveFailed`
        - **severity**: `error`
        - **visibleWhen**: `failure == "SaveFailed"`
        - **accessibility**:
          - **announce**: `true`
    - item 12
      - **message**:
        - **id**: `uncertainNote`
        - **title**: Maybe not saved
        - **description**: Says the loan may not have been saved.
        - **text**: `saveUncertain`
        - **severity**: `info`
        - **visibleWhen**: `failure == "SaveUncertain"`
    - item 13
      - **message**:
        - **id**: `reminderNote`
        - **title**: Reminder not set
        - **description**: Says the loan was saved without a reminder.
        - **text**: `reminderFailed`
        - **severity**: `info`
        - **visibleWhen**: `failure == "ReminderFailed"`
    - item 14
      - **message**:
        - **id**: `friendsError`
        - **title**: Friends not read
        - **description**: Says the friends could not be read.
        - **text**: `loadFailed`
        - **severity**: `error`
        - **visibleWhen**: `failure == "LoadFailed"`
    - item 15
      - **action**:
        - **id**: `closeForm`
        - **title**: Close
        - **description**: Goes back to the list.
        - **text**: `close`
        - **role**: `navigation`
        - **send**:
          - **event**: `closeTapped`
        - **visibleWhen**: `state == "editing" || state == "settled"`

## Navigation

- **entries**:
  - `main` — Loans
    - **description**: Opens the loan list.
    - **origin**:
      - item 1
        - **brief**: `R-1`
    - **screen**: `LoanList`
    - **params**: none
- **routes**:
  - `openLoan` — Open a loan
    - **description**: Pushes the loan's detail over the list.
    - **origin**:
      - item 1
        - **brief**: `R-4`
    - **annotations**:
      - **profiles**:
        - **motion**:
          - **transition**: `motion.transition.listToDetail`
    - **from**: `LoanList`
    - **to**: `LoanDetail`
    - **kind**: `push`
    - **params**:
      - **loan**: `loan`
  - `openNew` — Open the lend form
    - **description**: Presents the lend form over the list.
    - **origin**:
      - item 1
        - **brief**: `R-2`
    - **from**: `LoanList`
    - **to**: `AddLoan`
    - **kind**: `modal`
  - `backToList` — Back to the list
    - **description**: Closes the detail; the list reloads.
    - **origin**:
      - item 1
        - **brief**: `R-5`
    - **from**: `LoanDetail`
    - **to**: `LoanList`
    - **kind**: `back`
    - **onArrive**:
      - **event**: `refreshed`
  - `closeNew` — Close the lend form
    - **description**: Closes the form; the list reloads.
    - **origin**:
      - item 1
        - **brief**: `R-2`
      - item 2
        - **brief**: `R-11`
    - **from**: `AddLoan`
    - **to**: `LoanList`
    - **kind**: `back`
    - **onArrive**:
      - **event**: `refreshed`
- **exits**:
  - `openFriends` — Open friends
    - **description**: Hands over to the friends feature.
    - **origin**:
      - item 1
        - **brief**: `R-7`
    - **from**: `LoanList`
    - **params**: none

## Strings

- **language**: `en`
- **catalog**: `loansText`
- **keys**:
  - `addFriendFirst`
    - **description**: Shown on the lend form when no friend is saved.
  - `alreadyClosed`
    - **description**: Shown when a loan was already returned or lost.
  - `close`
    - **description**: Closes a screen.
  - `dueBadge`
    - **description**: Marks a loan that is due.
  - `dueIn`
    - **description**: How many days until the thing is due.
    - **args**: `days`
  - `dueOn`
    - **description**: The due date of a loan.
    - **args**: `date`
  - `friends`
    - **description**: Opens the friends.
  - `later`
    - **description**: Moves the due date a week later.
  - `lentOn`
    - **description**: The date a loan was made.
    - **args**: `date`
  - `loadFailed`
    - **description**: Shown when the store could not be read.
  - `loading`
    - **description**: Read aloud while something loads.
  - `loanRow`
    - **description**: One loan in the list.
    - **args**: `thing`, `friend`
  - `loansTitle`
    - **description**: Title of the loan list.
  - `loanTitle`
    - **description**: Title of a loan's detail.
  - `markLost`
    - **description**: Marks a loan lost.
  - `markReturned`
    - **description**: Marks a loan returned.
  - `newLoan`
    - **description**: Starts a new loan.
  - `newLoanTitle`
    - **description**: Title of the lend form.
  - `noLoans`
    - **description**: Shown when nothing is lent.
  - `open`
    - **description**: Opens a loan.
  - `pickFriend`
    - **description**: Chooses a friend on the lend form.
  - `pickFriendLabel`
    - **description**: Read aloud for a friend on the lend form.
    - **args**: `name`
  - `reminderFailed`
    - **description**: Shown when the reminder could not be changed.
  - `retry`
    - **description**: Tries again.
  - `save`
    - **description**: Saves the loan.
  - `saveFailed`
    - **description**: Shown when a save failed and nothing changed.
  - `saveUncertain`
    - **description**: Shown when the store did not say whether the loan was saved.
  - `saving`
    - **description**: Read aloud while a loan is stored.
  - `sooner`
    - **description**: Moves the due date a week earlier.
  - `status`
    - **description**: The status of a loan.
    - **args**: `status`
  - `thingLabel`
    - **description**: Label of the field for what is lent.
  - `thingMissing`
    - **description**: Shown when what is lent has no name.

## Scenarios


### `lendOne` — Lending a thing adds it to the list

The user lends a ladder to Ada; the form closes and the list reloads.

- **origin**:
  - item 1
    - **brief**: `R-2`
- **covers**: `lendThing`, `loadFriends`, `loadLoans`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada"}]`
  - item 3
    - **operation**: `clock.now`
    - **answer**:
      - **returns**: `timestamp("2027-01-04T10:00:00Z")`
  - item 4
    - **operation**: `store.saveLoan`
    - **expect**: `loan.thing == "Ladder"`, `loan.dueOn == timestamp("2027-01-18T10:00:00Z")`
    - **answer**:
      - **returns**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}`
  - item 5
    - **operation**: `reminders.schedule`
    - **answer**:
      - **returns**: `true`
  - item 6
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`
      - **visible**: `noLoans`
  - item 2
    - **send**:
      - **event**: `newTapped`
  - item 3
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **hidden**: `addFriendFirst`
  - item 4
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Ladder"`
  - item 5
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "f1", name: "Ada"}`
  - item 6
    - **send**:
      - **event**: `saveTapped`
  - item 7
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`
      - **where**: `size(loans) == 1`

### `saveTimesOut` — A save that times out leaves the user unsure

The store does not answer; the form says the loan may not be saved and the list reloads on close.

- **origin**:
  - item 1
    - **brief**: `R-11`
- **covers**: `lendThing`, `SaveUncertain`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada"}]`
  - item 2
    - **operation**: `clock.now`
    - **answer**:
      - **returns**: `timestamp("2027-01-04T10:00:00Z")`
  - item 3
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `TimedOut`
- **steps**:
  - item 1
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Ladder"`
  - item 2
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "f1", name: "Ada"}`
  - item 3
    - **send**:
      - **event**: `saveTapped`
  - item 4
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `settled`
      - **visible**: `uncertainNote`, `closeForm`
      - **hidden**: `savingBusy`, `saveError`

### `saveFails` — A failed save keeps what was typed

The store refuses; the form shows the error and keeps the thing typed.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **covers**: `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada"}]`
  - item 2
    - **operation**: `clock.now`
    - **answer**:
      - **returns**: `timestamp("2027-01-04T10:00:00Z")`
  - item 3
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Ladder"`
  - item 2
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "f1", name: "Ada"}`
  - item 3
    - **send**:
      - **event**: `saveTapped`
  - item 4
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `thing == "Ladder"`
      - **visible**: `saveError`

### `thingTooLong` — A loan's thing has at most 80 characters

A thing of 81 characters passes the form but breaks the loan's rule.

- **origin**:
  - item 1
    - **brief**: `R-2`
- **covers**: `InvalidLoan`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada"}]`
  - item 2
    - **operation**: `clock.now`
    - **answer**:
      - **returns**: `timestamp("2027-01-04T10:00:00Z")`
- **steps**:
  - item 1
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Extending ladder with two hooks and a tray that folds, aluminium, three metres ta"`
  - item 2
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "f1", name: "Ada"}`
  - item 3
    - **send**:
      - **event**: `saveTapped`
  - item 4
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `failure == "InvalidLoan"`

### `noFriendYet` — The lend form asks for a friend first

With no saved friend, the form says to add one.

- **origin**:
  - item 1
    - **brief**: `R-13`
- **covers**: `loadFriends`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **visible**: `addFriendFirst`

### `loansNotRead` — The list says when the loans cannot be read

The store fails; the list offers a retry.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **covers**: `loadLoans`, `LoadFailed`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `failed`
      - **visible**: `loadError`, `retryButton`

### `returnOne` — Returning a loan takes it off the list

The user marks a loan returned; the detail closes and the list reloads without it.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **covers**: `returnLoan`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}]`
  - item 2
    - **operation**: `store.saveLoan`
    - **expect**: `loan.status == "returned"`
    - **answer**:
      - **returns**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "returned"}`
  - item 3
    - **operation**: `reminders.cancel`
    - **expect**: `loanId == "l1"`
    - **answer**:
      - **returns**: `null`
  - item 4
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `openTapped`
      - **with**:
        - **loan**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}`
  - item 2
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 3
    - **send**:
      - **event**: `returnTapped`
  - item 4
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`
      - **where**: `size(loans) == 0`

### `loseOne` — Losing a loan takes it off the list

The user marks a loan lost; the detail closes and the list reloads without it.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **covers**: `loseLoan`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "due"}]`
  - item 2
    - **operation**: `store.saveLoan`
    - **expect**: `loan.status == "lost"`
    - **answer**:
      - **returns**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lost"}`
  - item 3
    - **operation**: `reminders.cancel`
    - **answer**:
      - **returns**: `null`
  - item 4
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `openTapped`
      - **with**:
        - **loan**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "due"}`
  - item 2
    - **send**:
      - **event**: `lostTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`
      - **where**: `size(loans) == 0`

### `closedTwice` — A loan closed elsewhere says so

Marking returned a loan already lost is refused.

- **origin**:
  - item 1
    - **brief**: `R-5`
- **covers**: `NotOnLoan`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lost"}`
- **steps**:
  - item 1
    - **send**:
      - **event**: `returnTapped`
  - item 2
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
      - **visible**: `closedNote`

### `reminderNotCancelled` — A reminder that cannot be cancelled is said

The loan is returned but its reminder could not be cancelled.

- **origin**:
  - item 1
    - **brief**: `R-6`
- **covers**: `ReminderFailed`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "lent"}`
- **ports**:
  - item 1
    - **operation**: `store.saveLoan`
    - **answer**:
      - **returns**: `domain.Loan{id: "l1", thing: "Ladder", friend: domain.Friend{id: "f1", name: "Ada"}, lentOn: timestamp("2027-01-04T10:00:00Z"), dueOn: timestamp("2027-01-18T10:00:00Z"), status: "returned"}`
  - item 2
    - **operation**: `reminders.cancel`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **send**:
      - **event**: `returnTapped`
  - item 2
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `settled`
      - **visible**: `reminderNote`

### `retryLoans` — Retrying after a failed load

The list fails to load, the person taps retry and it fails again.

- **origin**:
  - item 1
    - **inference**: `retry`
- **covers**: `loadLoans`, `LoadFailed`
- **start**:
  - **screen**:
    - **id**: `LoanList`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **fails**: `Unavailable`
  - item 2
    - **operation**: `store.listLoans`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `failed`
  - item 2
    - **send**:
      - **event**: `retryTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `failed`

### `friendsNotReadInForm` — The form cannot read the friends

Opening the lend form when the friends cannot be read settles it with LoadFailed.

- **origin**:
  - item 1
    - **inference**: `noFriends`
- **covers**: `loadFriends`, `LoadFailed`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `settled`

### `dueSooner` — Moving the due date sooner

One tap on sooner moves the due date from two weeks to one.

- **origin**:
  - item 1
    - **inference**: `sooner`
- **covers**: `loadFriends`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "Sample", name: "Sample"}]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
  - item 2
    - **send**:
      - **event**: `soonerTapped`
  - item 3
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `dueDays == 7`

### `dueAtEarliest` — The due date stops at one week

Sooner at one week changes nothing; the date never goes below a week.

- **origin**:
  - item 1
    - **inference**: `sooner`, `notSooner`
- **covers**: `loadFriends`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
  - item 2
    - **send**:
      - **event**: `soonerTapped`
  - item 3
    - **send**:
      - **event**: `soonerTapped`
  - item 4
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `dueDays == 7`

### `dueLater` — Moving the due date later

One tap on later moves the due date from two weeks to three.

- **origin**:
  - item 1
    - **inference**: `later`
- **covers**: `loadFriends`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "Sample", name: "Sample"}]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
  - item 2
    - **send**:
      - **event**: `laterTapped`
  - item 3
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `dueDays == 21`

### `dueAtLatest` — The due date stops at one year

Later is tapped until the due date reaches its last allowed week; one more tap changes nothing.

- **origin**:
  - item 1
    - **inference**: `close`, `later`, `notLater`, `storeReturned`
- **covers**: `loadLoans`, `LoadFailed`, `loadFriends`, `returnLoan`, `SaveUncertain`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **fails**: `Unavailable`
  - item 2
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
  - item 3
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
  - item 4
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lost"}]`
  - item 5
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `TimedOut`
  - item 6
    - **operation**: `store.listLoans`
    - **answer**:
      - **fails**: `Unavailable`
  - item 7
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent", note: optional.of("Sample")}]`
  - item 8
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `failed`
  - item 2
    - **send**:
      - **event**: `retryTapped`
  - item 3
    - **send**:
      - **event**: `newTapped`
  - item 4
    - **send**:
      - **event**: `closeTapped`
  - item 5
    - **send**:
      - **event**: `openTapped`
      - **with**:
        - **loan**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}`
  - item 6
    - **send**:
      - **event**: `returnTapped`
  - item 7
    - **send**:
      - **event**: `closeTapped`
  - item 8
    - **send**:
      - **event**: `retryTapped`
  - item 9
    - **send**:
      - **event**: `newTapped`
  - item 10
    - **send**:
      - **event**: `laterTapped`
  - item 11
    - **send**:
      - **event**: `laterTapped`
  - item 12
    - **send**:
      - **event**: `laterTapped`
  - item 13
    - **send**:
      - **event**: `laterTapped`
  - item 14
    - **send**:
      - **event**: `laterTapped`
  - item 15
    - **send**:
      - **event**: `laterTapped`
  - item 16
    - **send**:
      - **event**: `laterTapped`
  - item 17
    - **send**:
      - **event**: `laterTapped`
  - item 18
    - **send**:
      - **event**: `laterTapped`
  - item 19
    - **send**:
      - **event**: `laterTapped`
  - item 20
    - **send**:
      - **event**: `laterTapped`
  - item 21
    - **send**:
      - **event**: `laterTapped`
  - item 22
    - **send**:
      - **event**: `laterTapped`
  - item 23
    - **send**:
      - **event**: `laterTapped`
  - item 24
    - **send**:
      - **event**: `laterTapped`
  - item 25
    - **send**:
      - **event**: `laterTapped`
  - item 26
    - **send**:
      - **event**: `laterTapped`
  - item 27
    - **send**:
      - **event**: `laterTapped`
  - item 28
    - **send**:
      - **event**: `laterTapped`
  - item 29
    - **send**:
      - **event**: `laterTapped`
  - item 30
    - **send**:
      - **event**: `laterTapped`
  - item 31
    - **send**:
      - **event**: `laterTapped`
  - item 32
    - **send**:
      - **event**: `laterTapped`
  - item 33
    - **send**:
      - **event**: `laterTapped`
  - item 34
    - **send**:
      - **event**: `laterTapped`
  - item 35
    - **send**:
      - **event**: `laterTapped`
  - item 36
    - **send**:
      - **event**: `laterTapped`
  - item 37
    - **send**:
      - **event**: `laterTapped`
  - item 38
    - **send**:
      - **event**: `laterTapped`
  - item 39
    - **send**:
      - **event**: `laterTapped`
  - item 40
    - **send**:
      - **event**: `laterTapped`
  - item 41
    - **send**:
      - **event**: `laterTapped`
  - item 42
    - **send**:
      - **event**: `laterTapped`
  - item 43
    - **send**:
      - **event**: `laterTapped`
  - item 44
    - **send**:
      - **event**: `laterTapped`
  - item 45
    - **send**:
      - **event**: `laterTapped`
  - item 46
    - **send**:
      - **event**: `laterTapped`
  - item 47
    - **send**:
      - **event**: `laterTapped`
  - item 48
    - **send**:
      - **event**: `laterTapped`
  - item 49
    - **send**:
      - **event**: `laterTapped`
  - item 50
    - **send**:
      - **event**: `laterTapped`
  - item 51
    - **send**:
      - **event**: `laterTapped`
  - item 52
    - **send**:
      - **event**: `laterTapped`
  - item 53
    - **send**:
      - **event**: `laterTapped`
  - item 54
    - **send**:
      - **event**: `laterTapped`
  - item 55
    - **send**:
      - **event**: `laterTapped`
  - item 56
    - **send**:
      - **event**: `laterTapped`
  - item 57
    - **send**:
      - **event**: `laterTapped`
  - item 58
    - **send**:
      - **event**: `laterTapped`
  - item 59
    - **send**:
      - **event**: `laterTapped`
  - item 60
    - **send**:
      - **event**: `laterTapped`
  - item 61
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `dueDays == 364`

### `saveNeedsFriend` — Saving needs a friend

Tapping save before choosing a friend leaves the form as it is.

- **origin**:
  - item 1
    - **inference**: `save`, `notYet`
- **covers**: `loadFriends`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: " ", name: "Sample"}]`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`

### `clockUnavailable` — The clock is unavailable when lending

The clock cannot be read while saving a loan, so the save fails with SaveFailed.

- **origin**:
  - item 1
    - **inference**: `readClock`
- **covers**: `loadFriends`, `lendThing`, `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `AddLoan`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "Sample", name: "Sample", contact: optional.of("Sample")}]`
  - item 2
    - **operation**: `clock.now`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
  - item 2
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Sample"`
  - item 3
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "Sample", name: "Sample"}`
  - item 4
    - **send**:
      - **event**: `saveTapped`
  - item 5
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `editing`
      - **where**: `failure == "SaveFailed"`
      - **visible**: `saveError`

### `reminderNotScheduled` — The reminder cannot be scheduled

The loan is saved but its reminder cannot be scheduled: ReminderFailed.

- **origin**:
  - item 1
    - **inference**: `remind`
- **covers**: `loadLoans`, `loadFriends`, `lendThing`, `ReminderFailed`
- **start**:
  - **screen**:
    - **id**: `LoanList`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[domain.Loan{id: " ", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}]`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", name: "Sample"}]`
  - item 3
    - **operation**: `clock.now`
    - **answer**:
      - **returns**: `timestamp("2026-01-02T03:04:05Z")`
  - item 4
    - **operation**: `store.saveLoan`
    - **answer**:
      - **returns**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}`
  - item 5
    - **operation**: `reminders.schedule`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`
  - item 2
    - **send**:
      - **event**: `newTapped`
  - item 3
    - **send**:
      - **event**: `thingChanged`
      - **with**:
        - **value**: `"Sample"`
  - item 4
    - **send**:
      - **event**: `friendPicked`
      - **with**:
        - **picked**: `domain.Friend{id: "Sample", name: "Sample"}`
  - item 5
    - **send**:
      - **event**: `saveTapped`
  - item 6
    - **expect**:
      - **screen**: `AddLoan`
      - **state**: `settled`
      - **where**: `failure == "ReminderFailed" && canSave == false`
      - **visible**: `reminderNote`

### `returnNotSaved` — Marking returned cannot be saved

The store is unavailable when a loan is marked returned: SaveFailed.

- **origin**:
  - item 1
    - **inference**: `storeReturned`
- **covers**: `returnLoan`, `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent", note: optional.of("Sample")}`
- **ports**:
  - item 1
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 2
    - **send**:
      - **event**: `returnTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
      - **where**: `failure == "SaveFailed"`
      - **visible**: `saveError`
      - **hidden**: `closedNote`

### `loseNotLent` — Losing a loan that is not lent

Marking lost a loan that is already lost ends with NotOnLoan.

- **origin**:
  - item 1
    - **inference**: `giveUp`
- **covers**: `loseLoan`, `NotOnLoan`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lost"}`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 2
    - **send**:
      - **event**: `lostTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
      - **where**: `failure == "NotOnLoan"`
      - **visible**: `closedNote`
      - **hidden**: `saveError`

### `lostTimesOut` — Marking lost times out

The store times out when a loan is marked lost: SaveUncertain.

- **origin**:
  - item 1
    - **inference**: `storeLost`
- **covers**: `loseLoan`, `SaveUncertain`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}`
- **ports**:
  - item 1
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `TimedOut`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 2
    - **send**:
      - **event**: `lostTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `settled`
      - **where**: `failure == "SaveUncertain"`
      - **visible**: `uncertainNote`
      - **hidden**: `closedNote`, `lostButton`, `returnButton`

### `lostNotSaved` — Marking lost cannot be saved

The store is unavailable when a loan is marked lost: SaveFailed.

- **origin**:
  - item 1
    - **inference**: `storeLost`
- **covers**: `loseLoan`, `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}`
- **ports**:
  - item 1
    - **operation**: `store.saveLoan`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 2
    - **send**:
      - **event**: `lostTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
      - **where**: `failure == "SaveFailed"`
      - **visible**: `saveError`
      - **hidden**: `closedNote`

### `lostReminderStays` — The reminder of a lost loan stays

The loan is marked lost but its reminder cannot be cancelled: ReminderFailed.

- **origin**:
  - item 1
    - **inference**: `cancelLost`
- **covers**: `loseLoan`, `ReminderFailed`
- **start**:
  - **screen**:
    - **id**: `LoanDetail`
    - **with**:
      - **loan**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05.250Z"), status: "lent"}`
- **ports**:
  - item 1
    - **operation**: `store.saveLoan`
    - **answer**:
      - **returns**: `domain.Loan{id: "Sample", thing: "Sample", friend: domain.Friend{id: "Sample", name: "Sample"}, lentOn: timestamp("2026-01-02T03:04:05Z"), dueOn: timestamp("2026-01-02T03:04:05Z"), status: "lent"}`
  - item 2
    - **operation**: `reminders.cancel`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `viewing`
  - item 2
    - **send**:
      - **event**: `lostTapped`
  - item 3
    - **expect**:
      - **screen**: `LoanDetail`
      - **state**: `settled`
      - **where**: `failure == "ReminderFailed"`
      - **visible**: `reminderNote`
      - **hidden**: `closedNote`, `lostButton`, `returnButton`

### `friendsFromList` — The friends open from the list

The user taps Friends on the loan list; the feature hands over through its exit and the list stays below.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **covers**: `loadLoans`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listLoans`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `friendsTapped`
  - item 2
    - **expect**:
      - **screen**: `LoanList`
      - **state**: `ready`

## Non functional


### `listFast` — The list shows fast

The loan list is shown within 300 ms of its data.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **criterion**:
  - **metric**: `list-shown`
  - **operator**: `<=`
  - **value**: `300`
  - **unit**: `ms`
  - **appliesTo**: `LoanList`

## Discretion


### `screenLayout` — Screen layout

Each platform lays out the loan screens in its own way.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **scope**: `LoanList`, `LoanDetail`, `AddLoan`
- **bounds**: `pack rules`

## Hooks


### `dueBadgeStyle` — Due badge style

The due badge is drawn in each platform's own style.

- **origin**:
  - item 1
    - **brief**: `R-1`
- **at**:
  - **node**:
    - **screen**: `LoanList`
    - **node**: `dueBadge`
- **purpose**: `visual`
- **reason**: `each platform draws the due badge in its own style`
