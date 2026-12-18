// Generated lend.loans/screenView/AddLoan from lend.loans@0.1.0 key b013f3e47ab2 by ios@1.0.0. Do not edit.
import SwiftUI
import AppRuntime

/// The view of AddLoan. Each node carries its ID as accessibility identifier: 15 top-level nodes.
public struct AddLoanView: View {
  @Bindable var model: AddLoanModel

  public init(model: AddLoanModel) {
    self.model = model
  }

  public var body: some View {
    Form {
      if model.isVisible(.friendsBusy) {
        ProgressView()
          .accessibilityLabel(LendLoansStrings.loading)
          .accessibilityIdentifier(AddLoanNode.friendsBusy.rawValue)
      }
      if model.isVisible(.addFriendFirst) {
        Text(LendLoansStrings.addFriendFirst)
          .foregroundStyle(.secondary)
          .accessibilityIdentifier(AddLoanNode.addFriendFirst.rawValue)
      }
      if model.isVisible(.thingInput) {
        Section {
          TextField(
            LendLoansStrings.thingLabel,
            text: Binding(
              get: { model.thing },
              set: { value in Task { await model.send(.thingChanged(value: value)) } }
            )
          )
          .disabled(!model.isEnabled(.thingInput))
          .accessibilityIdentifier(AddLoanNode.thingInput.rawValue)
          if model.thingHasError {
            Text(LendLoansStrings.thingMissing)
              .font(.footnote)
              .foregroundStyle(.red)
          }
        }
      }
      if model.isVisible(.friendRows) {
        Section {
          ForEach(model.friends, id: \.id) { one in
            Button {
              Task { await model.send(.friendPicked(picked: one)) }
            } label: {
              HStack {
                Text(verbatim: one.name)
                Spacer()
                Text(LendLoansStrings.pickFriend)
                  .font(.caption)
                  .foregroundStyle(.secondary)
              }
            }
            .disabled(!model.isEnabled(.pickFriend))
            .accessibilityLabel(LendLoansStrings.pickFriendLabel(name: one.name))
            .accessibilityIdentifier(AddLoanNode.pickFriend.rawValue)
          }
        }
        .accessibilityIdentifier(AddLoanNode.friendRows.rawValue)
      }
      if model.isVisible(.chosenText) {
        Text(verbatim: model.friend.name)
          .font(.headline)
          .accessibilityIdentifier(AddLoanNode.chosenText.rawValue)
      }
      Section {
        if model.isVisible(.dueText) {
          Text(LendLoansStrings.dueIn(days: String(model.dueDays)))
            .accessibilityIdentifier(AddLoanNode.dueText.rawValue)
        }
        HStack {
          if model.isVisible(.soonerButton) {
            Button(LendLoansStrings.sooner) {
              Task { await model.send(.soonerTapped) }
            }
            .buttonStyle(.bordered)
            .disabled(!model.isEnabled(.soonerButton))
            .accessibilityIdentifier(AddLoanNode.soonerButton.rawValue)
          }
          if model.isVisible(.laterButton) {
            Button(LendLoansStrings.later) {
              Task { await model.send(.laterTapped) }
            }
            .buttonStyle(.bordered)
            .disabled(!model.isEnabled(.laterButton))
            .accessibilityIdentifier(AddLoanNode.laterButton.rawValue)
          }
        }
      }
      Section {
        if model.isVisible(.saveLoan) {
          Button(LendLoansStrings.save) {
            Task { await model.send(.saveTapped) }
          }
          .disabled(!model.isEnabled(.saveLoan))
          .accessibilityIdentifier(AddLoanNode.saveLoan.rawValue)
        }
        if model.isVisible(.savingBusy) {
          ProgressView()
            .accessibilityLabel(LendLoansStrings.saving)
            .accessibilityIdentifier(AddLoanNode.savingBusy.rawValue)
        }
        if model.isVisible(.saveError) {
          Text(LendLoansStrings.saveFailed)
            .foregroundStyle(.red)
            .accessibilityIdentifier(AddLoanNode.saveError.rawValue)
            .onAppear {
              AccessibilityNotification.Announcement(LendLoansStrings.saveFailed).post()
            }
        }
        if model.isVisible(.uncertainNote) {
          Text(LendLoansStrings.saveUncertain)
            .accessibilityIdentifier(AddLoanNode.uncertainNote.rawValue)
        }
        if model.isVisible(.reminderNote) {
          Text(LendLoansStrings.reminderFailed)
            .accessibilityIdentifier(AddLoanNode.reminderNote.rawValue)
        }
        if model.isVisible(.friendsError) {
          Text(LendLoansStrings.loadFailed)
            .foregroundStyle(.red)
            .accessibilityIdentifier(AddLoanNode.friendsError.rawValue)
        }
      }
    }
    .navigationTitle(LendLoansStrings.newLoanTitle)
    .toolbar {
      if model.isVisible(.closeForm) {
        ToolbarItem(placement: .cancellationAction) {
          Button(LendLoansStrings.close) {
            Task { await model.send(.closeTapped) }
          }
          .disabled(!model.isEnabled(.closeForm))
          .accessibilityIdentifier(AddLoanNode.closeForm.rawValue)
        }
      }
    }
  }
}
