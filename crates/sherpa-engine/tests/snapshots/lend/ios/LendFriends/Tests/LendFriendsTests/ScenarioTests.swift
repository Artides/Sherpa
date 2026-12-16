// sherpa: generated lend.friends/scenarioTests from lend.friends@0.1.0 key 9000a766d3f0 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
import SherpaTesting
@testable import LendFriends
import LendDomain
import LendLoanStore
import LendContacts
import LendLoanStoreTesting
import LendContactsTesting

/// The scenarios of lend.friends, replayed step by step from the vectors. Each step prints one
/// `SHERPA-OBSERVED` line; the engine compares them with what the interpreter recorded.
@MainActor
final class ScenarioTests: XCTestCase {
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
    let vectors = try Vectors("vectors", in: .module)
    let script = Script()
    let flow = LendFriendsFlow(store: FakeLendLoanStorePort(script: script, alias: "store"), contacts: FakeLendContactsPort(script: script, alias: "contacts"))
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
        "suite": .string("lend.friends"), "scenario": .string(id), "step": .number(Double(step)),
        "observed": .object(observed),
      ]))
    }
  }
}
