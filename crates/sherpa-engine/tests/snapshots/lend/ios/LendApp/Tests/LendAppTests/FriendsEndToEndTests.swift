// sherpa: generated lend.app/endToEndTests/friendsFeature from lend.app@0.1.0 key cc1555636802 by ios@1.0.0. Do not edit.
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

/// The scenarios of lend.friends replayed through the app's root, with every port scripted under the
/// alias lend.friends gives it. Each step prints one `SHERPA-OBSERVED` line in the suite
/// `e2e:friends`.
@MainActor
final class FriendsEndToEndTests: XCTestCase {
  func test_addFromContacts() async throws { try await replay("addFromContacts") }

  func test_contactsRefused() async throws { try await replay("contactsRefused") }

  func test_pickerClosed() async throws { try await replay("pickerClosed") }

  func test_sameNameTwice() async throws { try await replay("sameNameTwice") }

  func test_nameTooLong() async throws { try await replay("nameTooLong") }

  func test_friendNotSaved() async throws { try await replay("friendNotSaved") }

  func test_friendsNotRead() async throws { try await replay("friendsNotRead") }

  func test_retryFriends() async throws { try await replay("retryFriends") }

  func test_typingClearsContact() async throws { try await replay("typingClearsContact") }

  func test_saveNeedsName() async throws { try await replay("saveNeedsName") }

  func test_closeAddFriend() async throws { try await replay("closeAddFriend") }

  func test_friendStoreUnavailable() async throws { try await replay("friendStoreUnavailable") }

  private func replay(_ id: String) async throws {
    let vectors = try Vectors("friends.vectors", in: .module)
    let script = Script()
    let root = LendAppRoot(clock: FakeLendClockPort(script: script, alias: "clock"), contacts: { FakeLendContactsPort(script: script, alias: "contacts") }, reminders: FakeLendRemindersPort(script: script, alias: "reminders"), store: FakeLendLoanStorePort(script: script, alias: "store"))
    let flow = root.attachFriends()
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
        "suite": .string("e2e:friends"), "scenario": .string(id), "step": .number(Double(step)),
        "observed": .object(observed),
      ]))
    }
  }
}
