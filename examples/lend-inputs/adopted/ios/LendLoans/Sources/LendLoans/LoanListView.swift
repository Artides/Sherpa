// Adopted by the developer in E09 (16-reference-app.md FS-APP-11, Q-APP-6): rung unit, reason
// platform-quirk. The due badge's text on iOS counts the days left in the phone's calendar.
import SwiftUI
import AppRuntime
import LendDomain

/// The view of LoanList. Each node carries its ID as accessibility identifier: 6 top-level nodes.
public struct LoanListView: View {
  @Bindable var model: LoanListModel

  public init(model: LoanListModel) {
    self.model = model
  }

  public var body: some View {
    VStack(spacing: 16) {
      if model.isVisible(.busy) {
        ProgressView()
          .accessibilityLabel(LendLoansStrings.loading)
          .accessibilityIdentifier(LoanListNode.busy.rawValue)
      }
      if model.isVisible(.loadError) {
        VStack(spacing: 8) {
          Text(LendLoansStrings.loadFailed)
            .foregroundStyle(.red)
          if model.isVisible(.retryButton) {
            Button(LendLoansStrings.retry) {
              Task { await model.send(.retryTapped) }
            }
            .buttonStyle(.borderedProminent)
            .disabled(!model.isEnabled(.retryButton))
            .accessibilityIdentifier(LoanListNode.retryButton.rawValue)
          }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(LoanListNode.loadError.rawValue)
      }
      if model.isVisible(.noLoans) {
        Text(LendLoansStrings.noLoans)
          .foregroundStyle(.secondary)
          .accessibilityIdentifier(LoanListNode.noLoans.rawValue)
      }
      if model.isVisible(.loanRows) {
        List(model.loans, id: \.id) { loan in
          HStack {
            Text(LendLoansStrings.loanRow(thing: loan.thing, friend: loan.friend.name))
              .accessibilityIdentifier(LoanListNode.loanRow.rawValue)
            Spacer()
            if let badge = Self.badge(of: loan) {
              Text(badge)
                .font(.caption.bold())
                .padding(.horizontal, 8)
                .padding(.vertical, 2)
                .background(Capsule().fill(Color.orange.opacity(0.2)))
                .accessibilityIdentifier(LoanListNode.dueBadge.rawValue)
                .hooked(
                  LendLoansHooks.dueBadgeStyle,
                  LendLoansHookContext(hook: "dueBadgeStyle", screen: "LoanList", node: LoanListNode.dueBadge.rawValue, moment: nil)
                )
            }
            Button(LendLoansStrings.open) {
              Task { await model.send(.openTapped(loan: loan)) }
            }
            .disabled(!model.isEnabled(.openLoanButton))
            .accessibilityIdentifier(LoanListNode.openLoanButton.rawValue)
          }
        }
        .accessibilityIdentifier(LoanListNode.loanRows.rawValue)
      }
      HStack {
        if model.isVisible(.newLoanButton) {
          Button(LendLoansStrings.newLoan) {
            Task { await model.send(.newTapped) }
          }
          .buttonStyle(.borderedProminent)
          .disabled(!model.isEnabled(.newLoanButton))
          .accessibilityIdentifier(LoanListNode.newLoanButton.rawValue)
        }
        if model.isVisible(.friendsButton) {
          Button(LendLoansStrings.friends) {
            Task { await model.send(.friendsTapped) }
          }
          .disabled(!model.isEnabled(.friendsButton))
          .accessibilityIdentifier(LoanListNode.friendsButton.rawValue)
        }
      }
    }
    .padding(.vertical)
    .navigationTitle(LendLoansStrings.loansTitle)
  }

  /// The badge's text: "due" on a due loan; on a lent loan due within a week, how many days are
  /// left, counted in the phone's calendar and time zone (iOS counts a day from midnight to
  /// midnight, so a loan due tomorrow morning is "due in 1 day" tonight).
  static func badge(of loan: LendDomain.Loan, now: Date = Date(), calendar: Calendar = .current) -> String? {
    switch loan.status {
    case .due:
      return LendLoansStrings.dueBadge
    case .lent:
      let today = calendar.startOfDay(for: now)
      let due = calendar.startOfDay(for: loan.dueOn)
      guard let days = calendar.dateComponents([.day], from: today, to: due).day, (1...7).contains(days) else {
        return nil
      }
      return LendLoansStrings.dueIn(days: days.formatted())
    default:
      return nil
    }
  }
}
