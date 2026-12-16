// sherpa: generated lend.app/endToEndTests/loansFeature from lend.app@0.1.0 key 1bc404ea6039 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import SherpaTesting
@testable import LendApp
import LendLoans
import LendFriends
import LendLoanStore
import LendReminders
import LendContacts
import LendClock
import LendLoanStoreTesting
import LendRemindersTesting
import LendContactsTesting
import LendClockTesting

/// The scenarios of lend.loans replayed through the app's root, with every port scripted under the
/// alias lend.loans gives it. Each step prints one `SHERPA-OBSERVED` line in the suite
/// `e2e:loans`.
@MainActor
final class LoansEndToEndTests: XCTestCase {
  func test_lendOne() async throws { try await replay("lendOne") }

  func test_saveTimesOut() async throws { try await replay("saveTimesOut") }

  func test_saveFails() async throws { try await replay("saveFails") }

  func test_thingTooLong() async throws { try await replay("thingTooLong") }

  func test_noFriendYet() async throws { try await replay("noFriendYet") }

  func test_loansNotRead() async throws { try await replay("loansNotRead") }

  func test_returnOne() async throws { try await replay("returnOne") }

  func test_loseOne() async throws { try await replay("loseOne") }

  func test_closedTwice() async throws { try await replay("closedTwice") }

  func test_reminderNotCancelled() async throws { try await replay("reminderNotCancelled") }

  func test_retryLoans() async throws { try await replay("retryLoans") }

  func test_friendsNotReadInForm() async throws { try await replay("friendsNotReadInForm") }

  func test_dueSooner() async throws { try await replay("dueSooner") }

  func test_dueAtEarliest() async throws { try await replay("dueAtEarliest") }

  func test_dueLater() async throws { try await replay("dueLater") }

  func test_dueAtLatest() async throws { try await replay("dueAtLatest") }

  func test_saveNeedsFriend() async throws { try await replay("saveNeedsFriend") }

  func test_clockUnavailable() async throws { try await replay("clockUnavailable") }

  func test_reminderNotScheduled() async throws { try await replay("reminderNotScheduled") }

  func test_returnNotSaved() async throws { try await replay("returnNotSaved") }

  func test_loseNotLent() async throws { try await replay("loseNotLent") }

  func test_lostTimesOut() async throws { try await replay("lostTimesOut") }

  func test_lostNotSaved() async throws { try await replay("lostNotSaved") }

  func test_lostReminderStays() async throws { try await replay("lostReminderStays") }

  func test_friendsFromList() async throws { try await replay("friendsFromList") }

  private func replay(_ id: String) async throws {
    let vectors = try Vectors("loans.vectors", in: .module)
    let script = Script()
    let root = LendAppRoot(clock: FakeLendClockPort(script: script, alias: "clock"), contacts: { FakeLendContactsPort(script: script, alias: "contacts") }, reminders: FakeLendRemindersPort(script: script, alias: "reminders"), store: FakeLendLoanStorePort(script: script, alias: "store"))
    let flow = root.attachLoans()
    for (step, record) in vectors.records(of: id).enumerated() {
      await script.expect(record["calls"].items)
      let action = record["action"]
      if case .object(let start) = action["start"] {
        let opened = await flow.sherpaStart(start["screen"]?.string ?? "", start["with"] ?? .null)
        XCTAssertTrue(opened, "\(id) step \(step): no screen \(Wire.line(action))")
      } else if case .object(let send) = action["send"] {
        let sent = await flow.sherpaSend(send["event"]?.string ?? "", send["with"] ?? .null)
        XCTAssertTrue(sent, "\(id) step \(step): the screen on top has no event \(Wire.line(action))")
      }
      var observed = flow.sherpaObserved()
      observed["calls"] = .array(await script.calls())
      Observe.print("SHERPA-OBSERVED", .object([
        "suite": .string("e2e:loans"), "scenario": .string(id), "step": .number(Double(step)),
        "observed": .object(observed),
      ]))
    }
  }
}
