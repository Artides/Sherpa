// sherpa: generated lend.reminders/contract from lend.reminders@0.1.0 key 95ce37e5e3c5 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import SherpaTesting
import LendReminders
import LendDomain

/// The contract kit of lend.reminders: runs each case of the IR's contract against an
/// implementation and prints one `SHERPA-CONTRACT` line per call, for the engine to compare.
public enum LendRemindersContract {
  /// Runs every case on the port `make` gives, a new one per case.
  public static func run(_ make: () -> any LendRemindersPort) async throws {
    let url = try requireCases()
    let all = try Wire.decoder().decode(JSONValue.self, from: Data(contentsOf: url))
    for c in all["cases"].items {
      let port = make()
      let id = c["id"].string ?? ""
      for (index, call) in c["calls"].items.enumerated() {
        await perform(port, case: id, call: index, operation: call["operation"].string ?? "", with: call["with"])
      }
    }
  }

  private static func requireCases() throws -> URL {
    guard let url = Bundle.module.url(forResource: "cases", withExtension: "json") else {
      throw CocoaError(.fileNoSuchFile)
    }
    return url
  }

  private static func line(_ id: String, _ index: Int, _ operation: String, _ args: JSONValue, _ outcome: (String, JSONValue)) {
    Observe.print("SHERPA-CONTRACT", .object([
      "case": .string(id), "call": .number(Double(index)), "operation": .string(operation),
      "args": args, outcome.0: outcome.1,
    ]))
  }

  private static func perform(_ port: any LendRemindersPort, case id: String, call index: Int, operation: String, with args: JSONValue) async {
    switch operation {
    case "schedule":
      do {
        let result = try await port.schedule(loan: Script.value(args["loan"], as: LendDomain.Loan.self))
        line(id, index, operation, args, ("result", Wire.json(result)))
      } catch {
        line(id, index, operation, args, ("error", .string(error.rawValue)))
      }
    case "cancel":
      do {
        let result: Void = try await port.cancel(loanId: Script.value(args["loanId"], as: String.self))
        line(id, index, operation, args, ("result", .null))
      } catch {
        line(id, index, operation, args, ("error", .string(error.rawValue)))
      }
    default:
      line(id, index, operation, args, ("error", .string("unknown operation")))
    }
  }
}
