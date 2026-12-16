// sherpa: generated lend.contacts/fake from lend.contacts@0.1.0 key ad5867fad141 by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime
import SherpaTesting
import LendContacts

/// lend.contacts answered by a scenario's script: each call takes the answer the vectors recorded
/// for it, under the alias the feature gives the port.
public struct FakeLendContactsPort: LendContactsPort {
  private let script: Script
  private let alias: String

  public init(script: Script, alias: String) {
    self.script = script
    self.alias = alias
  }

  public func pick() async throws(LendContactsError) -> LendContacts.Picked {
    let answer = await script.answer(alias + ".pick", with: [:])
    switch answer {
    case .returns(let value):
      return Script.value(value, as: LendContacts.Picked.self)
    case .fails(let id):
      guard let error = LendContactsError(rawValue: id) else { fatalError("sherpa: pick does not raise \(id)") }
      throw error
    }
  }
}
