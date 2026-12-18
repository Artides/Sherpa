# `lend.friends` — Friends

Lists the friends and adds one picked from contacts or typed.

- **sherpa**: `1.0`
- **kind**: `feature`
- **version**: `0.1.0`
- **status**: `frozen`
- **origin**:
  - item 1
    - **brief**: `R-7`
  - item 2
    - **brief**: `R-8`
- **requires**:
  - item 1
    - **ir**: `lend.domain`
    - **as**: `domain`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:f6f909ea4b9c0d35285e6ca76c5ae63f21c38164eed8a62f5018db577ed8ee8c`
  - item 2
    - **ir**: `lend.loan-store`
    - **as**: `store`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:f342abe2ad026e2730460e4638bcc58982f439a0af7ac5a3f4ae0a4cf5339fb7`
  - item 3
    - **ir**: `lend.contacts`
    - **as**: `contacts`
    - **version**: `^0.1.0`
    - **pinned**:
      - **version**: `0.1.0`
      - **interface**: `sha256:d088bf469f35dcd597a8e8b7bf85a4ac74df0a2483837adb98831cbafb854f0c`
- **provides**: `main`
- **assets**:
  - `friendsText` — Friend texts
    - **description**: The words of the friends feature, in English and Italian.
    - **path**: `strings/friends.csv`
    - **format**: `strings`
    - **formatVersion**: `1`
    - **hash**: `sha256:89d77b415a36244daf099e76b0a159f06c2aa577687d27832eef1c470e04e037`
- **risk**:
  - **level**: `medium`
  - **reasons**: `personal-data`
- **frozen**:
  - **hash**: `sha256:290783e3b0add0fbc163dbd9859cde0aa74b77c996b7d1c57c5ecf92e0bdce09`
  - **act**: `GL-01a2dfed-4a80-7000-8000-1170fae1aaa7`
  - **at**: `2027-01-04T09:00:00Z`

## Use cases


### `loadFriends` — Load the friends

Gives every saved friend.

- **origin**:
  - item 1
    - **brief**: `R-7`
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

### `pickContact` — Pick a contact

Lets the user pick one contact and gives its name and reference.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **input**: none
- **output**: `contacts.Picked`
- **errors**: `ContactsDenied`, `PickCancelled`
- **steps**:
  - item 1
    - **call**:
      - **id**: `showPicker`
      - **title**: Show the picker
      - **description**: Shows the phone's contact picker.
      - **operation**: `contacts.pick`
      - **with**: none
      - **as**: `picked`
      - **errors**:
        - **Cancelled**: `PickCancelled`
        - **Denied**: `ContactsDenied`
  - item 2
    - **return**:
      - **id**: `givePicked`
      - **title**: Give the contact
      - **description**: Gives the contact picked.
      - **value**: `picked`

### `addFriend` — Add a friend

Saves a friend whose name no other friend has, ignoring case.

- **origin**:
  - item 1
    - **brief**: `R-8`
  - item 2
    - **brief**: `R-14`
- **input**:

| ID | Type | Title | Description |
|---|---|---|---|
| `name` | `string` | Name | The friend's name. |
| `contact` | `string` | Contact | The contact's reference, or empty when the name was typed. |

- **output**: `domain.Friend`
- **errors**: `InvalidName`, `DuplicateName`, `SaveFailed`
- **steps**:
  - item 1
    - **call**:
      - **id**: `readExisting`
      - **title**: Read the friends
      - **description**: Reads the friends already saved.
      - **operation**: `store.listFriends`
      - **with**: none
      - **as**: `existing`
      - **errors**:
        - **Unavailable**: `SaveFailed`
  - item 2
    - **check**:
      - **id**: `nameIsNew`
      - **title**: The name is new
      - **description**: No saved friend has the same name, ignoring case.
      - **expr**: `!existing.exists(f, f.name.lowerAscii() == name.trim().lowerAscii())`
      - **else**: `DuplicateName`
  - item 3
    - **let**:
      - **id**: `makeFriend`
      - **title**: Make the friend
      - **description**: The new friend, with the contact reference when there is one.
      - **name**: `draft`
      - **type**: `domain.Friend`
      - **value**: `contact == "" ? domain.Friend{id: "", name: name.trim()} : domain.Friend{id: "", name: name.trim(), contact: optional.of(contact)}`
  - item 4
    - **check**:
      - **id**: `validFriend`
      - **title**: The friend keeps its rules
      - **description**: The name is not blank and at most 60 characters.
      - **value**: `draft`
      - **type**: `domain.Friend`
      - **else**: `InvalidName`
  - item 5
    - **call**:
      - **id**: `storeFriend`
      - **title**: Store the friend
      - **description**: Saves the new friend.
      - **operation**: `store.saveFriend`
      - **with**:
        - **friend**: `draft`
      - **as**: `saved`
      - **errors**:
        - **Unavailable**: `SaveFailed`
  - item 6
    - **return**:
      - **id**: `giveSaved`
      - **title**: Give the stored friend
      - **description**: Gives the friend as stored.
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

### `ContactsDenied` — Contacts refused

The user refused access to contacts; the name is typed instead.

- **origin**:
  - item 1
    - **brief**: `R-9`
- **handling**: `correct`
- **outcome**:
  - **surface**: `notice`
  - **message**: `typeInstead`

### `PickCancelled` — Pick cancelled

The user closed the picker; the name can be typed instead.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **handling**: `correct`
- **outcome**:
  - **surface**: `notice`
  - **message**: `typeInstead`

### `InvalidName` — Invalid name

The name is blank or longer than 60 characters.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **handling**: `correct`
- **outcome**:
  - **surface**: `field`
  - **message**: `nameInvalid`

### `DuplicateName` — Name taken

Another friend has the same name, ignoring case.

- **origin**:
  - item 1
    - **brief**: `R-14`
- **handling**: `correct`
- **outcome**:
  - **surface**: `field`
  - **message**: `nameTaken`

### `SaveFailed` — Not saved

The store refused the save; nothing changed.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **handling**: `retry`
- **outcome**:
  - **surface**: `notice`
  - **message**: `saveFailed`

## Screens


### `FriendList` — Friend list

The saved friends in alphabetical order.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **fields**:
  - `friends` — Friends
    - **description**: The friends shown.
    - **type**: `list<domain.Friend>`
    - **initial**: `[]`
- **machine**:
  - **initial**: `loading`
  - **states**:
    - `loading` — Loading
      - **description**: The friends are being read.
      - **entry**:
        - item 1
          - **run**:
            - **useCase**: `loadFriends`
            - **onSuccess**: `loaded`
            - **onFailure**: `loadFailed`
    - `ready` — Ready
      - **description**: The friends are shown.
    - `failed` — Failed
      - **description**: The friends could not be read.
  - **events**:
    - `loaded` — Loaded
      - **description**: The friends were read.
      - **params**:
        - `result` — Result
          - **description**: The friends.
          - **type**: `list<domain.Friend>`
    - `loadFailed` — Load failed
      - **description**: The friends could not be read.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `addTapped` — Add tapped
      - **description**: The user adds a friend.
    - `refreshed` — Refreshed
      - **description**: The list is shown again after the add screen closed.
    - `retryTapped` — Retry tapped
      - **description**: The user tries the load again.
  - **transitions**:
    - `gotFriends` — Got the friends
      - **description**: Shows the friends read.
      - **from**: `loading`
      - **event**: `loaded`
      - **to**: `ready`
      - **assign**:
        - **friends**: `result`
    - `noFriends` — No friends read
      - **description**: Shows that the friends could not be read.
      - **from**: `loading`
      - **event**: `loadFailed`
      - **to**: `failed`
    - `addOne` — Add one
      - **description**: Shows the add screen.
      - **from**: `ready`
      - **event**: `addTapped`
      - **to**: `ready`
      - **effects**:
        - item 1
          - **navigate**: `openAdd`
    - `reload` — Reload
      - **description**: Reads the friends again when the list shows again.
      - **from**: `ready`, `failed`
      - **event**: `refreshed`
      - **to**: `loading`
    - `retry` — Retry
      - **description**: Reads the friends again.
      - **from**: `failed`
      - **event**: `retryTapped`
      - **to**: `loading`
  - **ignored**:
    - item 1
      - **rationale**: The list waits for the store.
      - **states**: `loading`
      - **events**: `addTapped`, `refreshed`, `retryTapped`
    - item 2
      - **rationale**: Nothing is being read.
      - **states**: `ready`
      - **events**: `loaded`, `loadFailed`, `retryTapped`
    - item 3
      - **rationale**: Only a retry is offered.
      - **states**: `failed`
      - **events**: `loaded`, `loadFailed`, `addTapped`
- **view**:
  - **title**: friendsTitle
  - **nodes**:
    - item 1
      - **progress**:
        - **id**: `busy`
        - **title**: Busy
        - **description**: Shown while the friends are read.
        - **visibleWhen**: `state == "loading"`
        - **accessibility**:
          - **label**: `loading`
    - item 2
      - **message**:
        - **id**: `loadError`
        - **title**: Load error
        - **description**: Says the friends could not be read.
        - **text**: `loadFailed`
        - **severity**: `error`
        - **children**:
          - item 1
            - **action**:
              - **id**: `retryButton`
              - **title**: Retry
              - **description**: Reads the friends again.
              - **text**: `retry`
              - **role**: `primary`
              - **send**:
                - **event**: `retryTapped`
        - **visibleWhen**: `state == "failed"`
    - item 3
      - **list**:
        - **id**: `friendRows`
        - **title**: Friend rows
        - **description**: One row per friend.
        - **items**:
          - **in**: `friends`
          - **as**: `friend`
          - **key**: `friend.id`
        - **children**:
          - item 1
            - **text**:
              - **id**: `friendName`
              - **title**: Friend name
              - **description**: The friend's name.
              - **value**: `friend.name`
    - item 4
      - **action**:
        - **id**: `addFriendButton`
        - **title**: Add friend
        - **description**: Adds a friend.
        - **text**: `addFriend`
        - **role**: `primary`
        - **send**:
          - **event**: `addTapped`
        - **visibleWhen**: `state == "ready"`

### `AddFriend` — Add friend

Picks a contact, or types the name, and saves the friend.

- **origin**:
  - item 1
    - **brief**: `R-8`
  - item 2
    - **brief**: `R-9`
- **fields**:
  - `name` — Name
    - **description**: The name, picked or typed.
    - **type**: `string`
    - **initial**: `""`
  - `contact` — Contact
    - **description**: The contact's reference, or empty when typed.
    - **type**: `string`
    - **initial**: `""`
  - `failure` — Failure
    - **description**: The error of the last attempt, if any.
    - **type**: `string`
    - **initial**: `""`
- **derived**:
  - `canSave` — Can save
    - **description**: A name is given.
    - **type**: `bool`
    - **expr**: `state == "typing" && name.trim() != ""`
- **machine**:
  - **initial**: `picking`
  - **states**:
    - `picking` — Picking
      - **description**: The contact picker is shown.
      - **entry**:
        - item 1
          - **run**:
            - **useCase**: `pickContact`
            - **onSuccess**: `picked`
            - **onFailure**: `pickFailed`
    - `typing` — Typing
      - **description**: The user checks or types the name.
    - `saving` — Saving
      - **description**: The friend is being stored.
    - `closed` — Closed
      - **description**: The screen is closed.
      - **terminal**: `true`
  - **events**:
    - `picked` — Picked
      - **description**: A contact was picked.
      - **params**:
        - `result` — Result
          - **description**: The contact.
          - **type**: `contacts.Picked`
    - `pickFailed` — Pick failed
      - **description**: No contact was picked.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `nameChanged` — Name changed
      - **description**: The user types the name.
      - **params**:
        - `value` — Value
          - **description**: The text typed.
          - **type**: `string`
    - `saveTapped` — Save tapped
      - **description**: The user saves the friend.
    - `saved` — Saved
      - **description**: The friend was stored.
      - **params**:
        - `result` — Result
          - **description**: The friend as stored.
          - **type**: `domain.Friend`
    - `saveFailed` — Save failed
      - **description**: The save ended with an error.
      - **params**:
        - `error` — Error
          - **description**: The feature error.
          - **type**: `string`
    - `closeTapped` — Close tapped
      - **description**: The user closes the screen.
  - **transitions**:
    - `gotContact` — Got a contact
      - **description**: Keeps only the contact's name and reference.
      - **from**: `picking`
      - **event**: `picked`
      - **to**: `typing`
      - **assign**:
        - **contact**: `result.reference`
        - **name**: `result.name`
    - `typeInstead` — Type instead
      - **description**: No contact; the user types the name.
      - **from**: `picking`
      - **event**: `pickFailed`
      - **to**: `typing`
      - **assign**:
        - **failure**: `error`
    - `type` — Type
      - **description**: Keeps what is typed; a typed name has no contact.
      - **from**: `typing`
      - **event**: `nameChanged`
      - **to**: `typing`
      - **assign**:
        - **contact**: `""`
        - **name**: `value`
    - `save` — Save
      - **description**: Stores the friend when a name is given.
      - **from**: `typing`
      - **event**: `saveTapped`
      - **to**: `saving`
      - **guard**: `canSave`
      - **assign**:
        - **failure**: `""`
      - **effects**:
        - item 1
          - **run**:
            - **useCase**: `addFriend`
            - **with**:
              - **contact**: `contact`
              - **name**: `name`
            - **onSuccess**: `saved`
            - **onFailure**: `saveFailed`
    - `notYet` — Not yet
      - **description**: No name is given.
      - **from**: `typing`
      - **event**: `saveTapped`
      - **to**: `typing`
    - `finish` — Finish
      - **description**: Goes back to the list, which reloads.
      - **from**: `saving`
      - **event**: `saved`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `closeAdd`
    - `failed` — Failed
      - **description**: Shows the error; the user may correct or try again.
      - **from**: `saving`
      - **event**: `saveFailed`
      - **to**: `typing`
      - **assign**:
        - **failure**: `error`
    - `close` — Close
      - **description**: Goes back to the list.
      - **from**: `typing`
      - **event**: `closeTapped`
      - **to**: `closed`
      - **effects**:
        - item 1
          - **navigate**: `closeAdd`
  - **ignored**:
    - item 1
      - **rationale**: The picker is shown.
      - **states**: `picking`
      - **events**: `nameChanged`, `saveTapped`, `saved`, `saveFailed`, `closeTapped`
    - item 2
      - **rationale**: Nothing is being picked or stored.
      - **states**: `typing`
      - **events**: `picked`, `pickFailed`, `saved`, `saveFailed`
    - item 3
      - **rationale**: The screen waits for the store.
      - **states**: `saving`
      - **events**: `picked`, `pickFailed`, `nameChanged`, `saveTapped`, `closeTapped`
- **view**:
  - **title**: addFriendTitle
  - **nodes**:
    - item 1
      - **message**:
        - **id**: `typeNote`
        - **title**: Type instead
        - **description**: Says the name can be typed.
        - **text**: `typeInstead`
        - **severity**: `info`
        - **visibleWhen**: `failure == "ContactsDenied" || failure == "PickCancelled"`
    - item 2
      - **input**:
        - **id**: `nameInput`
        - **title**: Name
        - **description**: The friend's name.
        - **text**: `nameLabel`
        - **value**: `name`
        - **lines**: `single`
        - **send**:
          - **event**: `nameChanged`
        - **error**:
          - **when**: `failure == "InvalidName" || failure == "DuplicateName"`
          - **text**: `nameTaken`
    - item 3
      - **action**:
        - **id**: `saveFriend`
        - **title**: Save
        - **description**: Stores the friend.
        - **text**: `save`
        - **role**: `primary`
        - **send**:
          - **event**: `saveTapped`
        - **enabledWhen**: `canSave`
    - item 4
      - **progress**:
        - **id**: `savingBusy`
        - **title**: Saving
        - **description**: Shown while the friend is stored.
        - **visibleWhen**: `state == "saving"`
        - **accessibility**:
          - **label**: `saving`
    - item 5
      - **message**:
        - **id**: `invalidNote`
        - **title**: Invalid name
        - **description**: Says the name is blank or too long.
        - **text**: `nameInvalid`
        - **severity**: `error`
        - **visibleWhen**: `failure == "InvalidName"`
    - item 6
      - **message**:
        - **id**: `saveError`
        - **title**: Save error
        - **description**: Says the friend was not saved.
        - **text**: `saveFailed`
        - **severity**: `error`
        - **visibleWhen**: `failure == "SaveFailed"`
        - **accessibility**:
          - **announce**: `true`
    - item 7
      - **action**:
        - **id**: `closeAdd`
        - **title**: Close
        - **description**: Goes back to the list.
        - **text**: `close`
        - **role**: `navigation`
        - **send**:
          - **event**: `closeTapped`
        - **visibleWhen**: `state == "typing"`

## Navigation

- **entries**:
  - `main` — Friends
    - **description**: Opens the friend list.
    - **origin**:
      - item 1
        - **brief**: `R-7`
    - **screen**: `FriendList`
    - **params**: none
- **routes**:
  - `openAdd` — Open the add screen
    - **description**: Pushes the add screen over the list.
    - **origin**:
      - item 1
        - **brief**: `R-8`
    - **from**: `FriendList`
    - **to**: `AddFriend`
    - **kind**: `push`
  - `closeAdd` — Close the add screen
    - **description**: Closes the add screen; the list reloads.
    - **origin**:
      - item 1
        - **brief**: `R-8`
    - **from**: `AddFriend`
    - **to**: `FriendList`
    - **kind**: `back`
    - **onArrive**:
      - **event**: `refreshed`

## Strings

- **language**: `en`
- **catalog**: `friendsText`
- **keys**:
  - `addFriend`
    - **description**: Adds a friend.
  - `addFriendTitle`
    - **description**: Title of the add-friend screen.
  - `close`
    - **description**: Closes a screen.
  - `friendsTitle`
    - **description**: Title of the friend list.
  - `loadFailed`
    - **description**: Shown when the store could not be read.
  - `loading`
    - **description**: Read aloud while something loads.
  - `nameInvalid`
    - **description**: Shown when a name is blank or longer than 60 characters.
  - `nameLabel`
    - **description**: Label of the field for a friend's name.
  - `nameTaken`
    - **description**: Shown when another friend has the same name.
  - `retry`
    - **description**: Tries again.
  - `save`
    - **description**: Saves the friend.
  - `saveFailed`
    - **description**: Shown when a save failed and nothing changed.
  - `saving`
    - **description**: Read aloud while a friend is stored.
  - `typeInstead`
    - **description**: Shown when no contact was picked; the name can be typed.

## Scenarios


### `addFromContacts` — A friend added from contacts keeps only the name

The user picks Ada from contacts and saves; the list reloads with her.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **covers**: `loadFriends`, `pickContact`, `addFriend`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
  - item 2
    - **operation**: `contacts.pick`
    - **answer**:
      - **returns**: `contacts.Picked{name: "Ada", reference: "c1"}`
  - item 3
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
  - item 4
    - **operation**: `store.saveFriend`
    - **expect**: `friend.name == "Ada"`
    - **answer**:
      - **returns**: `domain.Friend{id: "f1", name: "Ada", contact: optional.of("c1")}`
  - item 5
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada", contact: optional.of("c1")}]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `addTapped`
  - item 2
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **where**: `name == "Ada"`
  - item 3
    - **send**:
      - **event**: `saveTapped`
  - item 4
    - **expect**:
      - **screen**: `FriendList`
      - **state**: `ready`
      - **where**: `size(friends) == 1`

### `contactsRefused` — With contacts refused the name is typed

The user refuses contacts access and types the name instead.

- **origin**:
  - item 1
    - **brief**: `R-9`
- **covers**: `ContactsDenied`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Denied`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **visible**: `typeNote`, `nameInput`

### `pickerClosed` — Closing the picker lets the name be typed

The user closes the picker without choosing.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **covers**: `PickCancelled`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Cancelled`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **visible**: `typeNote`

### `sameNameTwice` — Two friends cannot share a name

A name that differs only in case from a saved friend is refused.

- **origin**:
  - item 1
    - **brief**: `R-14`
- **covers**: `DuplicateName`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Cancelled`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[domain.Friend{id: "f1", name: "Ada"}]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `nameChanged`
      - **with**:
        - **value**: `"ada"`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **where**: `failure == "DuplicateName"`

### `nameTooLong` — A name has at most 60 characters

A typed name of 61 characters is refused.

- **origin**:
  - item 1
    - **brief**: `R-8`
- **covers**: `InvalidName`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Cancelled`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
- **steps**:
  - item 1
    - **send**:
      - **event**: `nameChanged`
      - **with**:
        - **value**: `"Alessandra Margherita Beatrice Costanza Lucrezia di Montefelt"`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **visible**: `invalidNote`

### `friendNotSaved` — A failed save keeps the name

The store refuses; the name stays to try again.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **covers**: `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Cancelled`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **send**:
      - **event**: `nameChanged`
      - **with**:
        - **value**: `"Bea"`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **where**: `name == "Bea"`
      - **visible**: `saveError`

### `friendsNotRead` — The list says when the friends cannot be read

The store fails; the list offers a retry.

- **origin**:
  - item 1
    - **brief**: `R-10`
- **covers**: `LoadFailed`
- **start**:
  - **entry**: `main`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `FriendList`
      - **state**: `failed`
      - **visible**: `retryButton`

### `retryFriends` — Retrying after a failed load

The friends fail to load, the person taps retry and it fails again.

- **origin**:
  - item 1
    - **inference**: `retry`
- **covers**: `loadFriends`, `LoadFailed`
- **start**:
  - **screen**:
    - **id**: `FriendList`
- **ports**:
  - item 1
    - **operation**: `store.listFriends`
    - **answer**:
      - **fails**: `Unavailable`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `FriendList`
      - **state**: `failed`
  - item 2
    - **send**:
      - **event**: `retryTapped`
  - item 3
    - **expect**:
      - **screen**: `FriendList`
      - **state**: `failed`

### `typingClearsContact` — Typing a name drops the picked contact

A contact is picked, then the name is edited by hand; the picked contact is dropped.

- **origin**:
  - item 1
    - **inference**: `type`
- **covers**: `pickContact`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **returns**: `contacts.Picked{name: "Sample", reference: "Sample"}`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
  - item 2
    - **send**:
      - **event**: `nameChanged`
      - **with**:
        - **value**: `""`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **where**: `contact == ""`

### `saveNeedsName` — Saving needs a name

The contacts are refused, so the name stays empty; tapping save leaves the form as it is.

- **origin**:
  - item 1
    - **inference**: `save`, `notYet`
- **covers**: `pickContact`, `ContactsDenied`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **fails**: `Denied`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`

### `closeAddFriend` — Closing the add form

Closing the add form goes back to the friends list.

- **origin**:
  - item 1
    - **inference**: `close`
- **covers**: `pickContact`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **returns**: `contacts.Picked{name: "Sample", reference: "Sample"}`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
  - item 2
    - **send**:
      - **event**: `closeTapped`

### `friendStoreUnavailable` — The store is unavailable when adding

Saving a new friend fails because the store is unavailable: SaveFailed.

- **origin**:
  - item 1
    - **inference**: `storeFriend`
- **covers**: `pickContact`, `addFriend`, `SaveFailed`
- **start**:
  - **screen**:
    - **id**: `AddFriend`
- **ports**:
  - item 1
    - **operation**: `contacts.pick`
    - **answer**:
      - **returns**: `contacts.Picked{name: "Sample", reference: "Sample"}`
  - item 2
    - **operation**: `store.listFriends`
    - **answer**:
      - **returns**: `[]`
  - item 3
    - **operation**: `store.saveFriend`
    - **answer**:
      - **fails**: `Unavailable`
- **steps**:
  - item 1
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
  - item 2
    - **send**:
      - **event**: `saveTapped`
  - item 3
    - **expect**:
      - **screen**: `AddFriend`
      - **state**: `typing`
      - **where**: `failure == "SaveFailed"`
      - **visible**: `saveError`
      - **hidden**: `invalidNote`

## Discretion


### `friendLayout` — Screen layout

Each platform lays out the friend screens in its own way.

- **origin**:
  - item 1
    - **brief**: `R-7`
- **scope**: `FriendList`, `AddFriend`
- **bounds**: `pack rules`
