// sherpa: generated workspace/runtimeTesting from project key 6afe60ce94af by ios@1.0.0. Do not edit.
import Foundation
import SherpaRuntime

/// What a scripted port answers: a value, or one of its errors by ID.
public enum Answer: Sendable, Equatable {
  case returns(JSONValue)
  case fails(String)
}

/// The calls a step of a scenario expects of the ports, and the calls the code made. A fake port
/// answers each call with the first expected call of the same operation; a call the step does not
/// expect stops the test, since nothing in the vectors says what it answers.
public actor Script {
  private var expected: [(operation: String, answer: Answer)] = []
  private var made: [JSONValue] = []

  public init() {}

  /// Sets the calls of the next step from its record's `calls`.
  public func expect(_ calls: [JSONValue]) {
    expected = calls.compactMap { call in
      guard let operation = call["operation"].string else { return nil }
      if let error = call["fails"].string { return (operation, .fails(error)) }
      return (operation, .returns(call["returns"]))
    }
    made = []
  }

  /// The answer to a call of `operation` with `arguments`, recorded as made.
  public func answer(_ operation: String, with arguments: [String: JSONValue]) -> Answer {
    guard let index = expected.firstIndex(where: { $0.operation == operation }) else {
      fatalError("sherpa: the scenario does not expect a call of \(operation) with \(Wire.line(.object(arguments)))")
    }
    let answer = expected.remove(at: index).answer
    var call: [String: JSONValue] = ["operation": .string(operation), "with": .object(arguments)]
    switch answer {
    case .returns(let value): call["returns"] = value
    case .fails(let error): call["fails"] = .string(error)
    }
    made.append(.object(call))
    return answer
  }

  /// The calls made since the step began, in order.
  public func calls() -> [JSONValue] { made }

  /// `value` decoded as a `T`; a value the engine wrote always decodes, so a failure stops the test.
  public nonisolated static func value<T: Decodable>(_ value: JSONValue, as type: T.Type) -> T {
    do {
      return try Wire.decode(T.self, from: value)
    } catch {
      fatalError("sherpa: \(value) is not a \(T.self): \(error)")
    }
  }
}

/// The lines a test prints for the engine to read.
public enum Observe {
  /// Prints `value` after `prefix` on one line.
  public static func print(_ prefix: String, _ value: JSONValue) {
    Swift.print("\(prefix) \(Wire.line(value))")
  }
}

/// The scenarios of a vectors file, by ID.
public struct Vectors: Sendable {
  public let all: JSONValue

  /// Reads `name`.json from `bundle`.
  public init(_ name: String, in bundle: Bundle) throws {
    guard let url = bundle.url(forResource: name, withExtension: "json") else {
      throw CocoaError(.fileNoSuchFile)
    }
    all = try Wire.decoder().decode(JSONValue.self, from: Data(contentsOf: url))
  }

  /// The records of the scenario `id`.
  public func records(of id: String) -> [JSONValue] {
    all["scenarios"].items.first { $0["id"].string == id }?["records"].items ?? []
  }
}
