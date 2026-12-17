// sherpa: generated lend.domain/domainTests from lend.domain@0.1.0 key f6af9effe9a7 by ios@1.0.0. Do not edit.
import XCTest
import SherpaRuntime
@testable import LendDomain

/// The vectors of lend.domain: each pair of state and event of each lifecycle, and values on both
/// sides of each invariant.
final class DomainTests: XCTestCase {
  private func vectors() throws -> JSONValue {
    let url = try XCTUnwrap(Bundle.module.url(forResource: "vectors", withExtension: "json"))
    return try Wire.decoder().decode(JSONValue.self, from: Data(contentsOf: url))
  }

  /// The transitions of LoanLifecycle.
  func test_lifecycle_LoanLifecycle() throws {
    let all = try vectors()
    var sample = try XCTUnwrap(all["samples"].items.first { $0["type"].string == "Loan" }?["value"].members)
    for pair in all["machines"].items where pair["machine"].string == "LoanLifecycle" {
      let outcomes = pair["outcomes"].items
      guard outcomes.count <= 1, let state = pair["state"].string, let name = pair["event"].string else { continue }
      sample["status"] = .string(state)
      let subject = try Wire.decode(LendDomain.Loan.self, from: .object(sample))
      let event = try XCTUnwrap(LoanLifecycle.Event(rawValue: name))
      let after = LoanLifecycle.apply(event, to: subject)
      let to = outcomes.first?["to"].string
      XCTAssertEqual(after?.status.rawValue, to, "LoanLifecycle: \(name) in \(state)")
    }
  }

  /// The invariants of Loan.
  func test_invariants_Loan() throws {
    for item in try vectors()["invariants"].items where item["type"].string == "Loan" {
      let subject = try Wire.decode(Loan.self, from: item["value"])
      XCTAssertEqual(subject.brokenInvariant(), item["breaks"].string, "Loan \(Wire.line(item["value"]))")
    }
  }

  /// The invariants of Friend.
  func test_invariants_Friend() throws {
    for item in try vectors()["invariants"].items where item["type"].string == "Friend" {
      let subject = try Wire.decode(Friend.self, from: item["value"])
      XCTAssertEqual(subject.brokenInvariant(), item["breaks"].string, "Friend \(Wire.line(item["value"]))")
    }
  }
}
