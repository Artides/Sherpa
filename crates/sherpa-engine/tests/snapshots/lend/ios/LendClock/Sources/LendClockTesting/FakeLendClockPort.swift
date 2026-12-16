// sherpa: generated lend.clock/fake from lend.clock@0.1.0 key 544a08375908 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import SherpaTesting
import LendClock

/// lend.clock answered by a scenario's script: each call takes the answer the vectors recorded
/// for it, under the alias the feature gives the port.
public struct FakeLendClockPort: LendClockPort {
  private let script: Script
  private let alias: String

  public init(script: Script, alias: String) {
    self.script = script
    self.alias = alias
  }

  public func now() async throws(LendClockError) -> Date {
    let answer = await script.answer(alias + ".now", with: [:])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: Date.self)
    case .fails(let id):
      guard let error = LendClockError(rawValue: id) else { fatalError("sherpa: now does not raise \(id)") }
      throw error
    }
  }
}
