// Generated lend.loans/screenView/LoanDetail from lend.loans@0.1.0 key d3759fa1a5bd by ios@1.0.0. Do not edit.
import SwiftUI
import AppRuntime

/// The view of LoanDetail. Each node carries its ID as accessibility identifier: 14 top-level nodes.
public struct LoanDetailView: View {
  @Bindable var model: LoanDetailModel

  public init(model: LoanDetailModel) {
    self.model = model
  }

  public var body: some View {
    Form {
      Section {
        if model.isVisible(.thingText) {
          Text(verbatim: model.current.thing)
            .font(.headline)
            .accessibilityIdentifier(LoanDetailNode.thingText.rawValue)
        }
        if model.isVisible(.friendText) {
          Text(verbatim: model.current.friend.name)
            .accessibilityIdentifier(LoanDetailNode.friendText.rawValue)
        }
        if model.isVisible(.lentText) {
          Text(LendLoansStrings.lentOn(date: Wire.text(of: model.current.lentOn)))
            .accessibilityIdentifier(LoanDetailNode.lentText.rawValue)
        }
        if model.isVisible(.dueText) {
          Text(LendLoansStrings.dueOn(date: Wire.text(of: model.current.dueOn)))
            .accessibilityIdentifier(LoanDetailNode.dueText.rawValue)
        }
        if model.isVisible(.statusText) {
          Text(LendLoansStrings.status(status: model.current.status.rawValue))
            .accessibilityIdentifier(LoanDetailNode.statusText.rawValue)
        }
        if model.isVisible(.noteText) {
          Text(verbatim: model.current.note ?? "")
            .foregroundStyle(.secondary)
            .accessibilityIdentifier(LoanDetailNode.noteText.rawValue)
        }
      }
      Section {
        if model.isVisible(.returnButton) {
          Button(LendLoansStrings.markReturned) {
            Task { await model.send(.returnTapped) }
          }
          .disabled(!model.isEnabled(.returnButton))
          .accessibilityIdentifier(LoanDetailNode.returnButton.rawValue)
        }
        if model.isVisible(.lostButton) {
          Button(LendLoansStrings.markLost, role: .destructive) {
            Task { await model.send(.lostTapped) }
          }
          .disabled(!model.isEnabled(.lostButton))
          .accessibilityIdentifier(LoanDetailNode.lostButton.rawValue)
        }
        if model.isVisible(.savingBusy) {
          ProgressView()
            .accessibilityLabel(LendLoansStrings.saving)
            .accessibilityIdentifier(LoanDetailNode.savingBusy.rawValue)
        }
        if model.isVisible(.saveError) {
          Text(LendLoansStrings.saveFailed)
            .foregroundStyle(.red)
            .accessibilityIdentifier(LoanDetailNode.saveError.rawValue)
            .onAppear {
              AccessibilityNotification.Announcement(LendLoansStrings.saveFailed).post()
            }
        }
        if model.isVisible(.closedNote) {
          Text(LendLoansStrings.alreadyClosed)
            .accessibilityIdentifier(LoanDetailNode.closedNote.rawValue)
        }
        if model.isVisible(.uncertainNote) {
          Text(LendLoansStrings.saveUncertain)
            .accessibilityIdentifier(LoanDetailNode.uncertainNote.rawValue)
        }
        if model.isVisible(.reminderNote) {
          Text(LendLoansStrings.reminderFailed)
            .accessibilityIdentifier(LoanDetailNode.reminderNote.rawValue)
        }
      }
    }
    .navigationTitle(LendLoansStrings.loanTitle)
    .toolbar {
      if model.isVisible(.closeDetail) {
        ToolbarItem(placement: .cancellationAction) {
          Button(LendLoansStrings.close) {
            Task { await model.send(.closeTapped) }
          }
          .disabled(!model.isEnabled(.closeDetail))
          .accessibilityIdentifier(LoanDetailNode.closeDetail.rawValue)
        }
      }
    }
  }
}
