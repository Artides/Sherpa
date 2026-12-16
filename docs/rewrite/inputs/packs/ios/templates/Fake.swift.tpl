{{header}}
import Foundation
{{#each requires}}
import {{Module}}
{{/each}}

/// A {{ir.Port}} for tests. It answers what the test scripted, in order, and records every call.
public actor Fake{{ir.Port}}: {{ir.Port}} {
  public struct Answer: Sendable {
    public let operation: String
    /// The value to return, as JSON; nil when the call fails.
    public let returns: Data?
    /// The ID of the port error to throw; nil when the call returns.
    public let fails: String?

    public init(operation: String, returns: Data?, fails: String?) {
      self.operation = operation
      self.returns = returns
      self.fails = fails
    }
  }

  public struct Call: Sendable {
    public let operation: String
    /// The arguments, as a JSON object.
    public let args: Data
  }

  private var answers: [Answer] = []
  private var made: [Call] = []

  public init() {}

  public func script(_ answer: Answer) { answers.append(answer) }

  /// The calls made since the last time this was asked.
  public func takeCalls() -> [Call] {
    defer { made = [] }
    return made
  }

  /// The scripted answers nobody asked for.
  public var unanswered: Int { answers.count }

  /// What went wrong with the fake itself: a call nobody scripted, or an answer that is no value of the type. A test fails on any.
  public private(set) var misuse: [String] = []

  private func next(_ operation: String, _ args: [String: Data]) throws({{ir.Port}}Error) -> Data {
    let parts = args.keys.sorted().map { key in "\"\(key)\":\(String(decoding: args[key] ?? Data(), as: UTF8.self))" }
    made.append(Call(operation: operation, args: Data("{\(parts.joined(separator: ","))}".utf8)))
    guard !answers.isEmpty else { return try refuse("\(operation) was called and no answer is scripted") }
    let answer = answers.removeFirst()
    guard answer.operation == operation else { return try refuse("\(operation) was called and the next scripted answer is for \(answer.operation)") }
    if let fails = answer.fails, let error = {{ir.Port}}Error(rawValue: fails) { throw error }
    return answer.returns ?? Data("null".utf8)
  }

  /// A fake cannot answer what was not scripted. It records the misuse and fails the call.
  private func refuse(_ what: String) throws({{ir.Port}}Error) -> Data {
    misuse.append(what)
    guard let error = {{ir.Port}}Error.allCases.first else { preconditionFailure(what) }
    throw error
  }

  private func encoded<T: Encodable>(_ value: T) -> Data {
    (try? JSONEncoder().encode(value)) ?? Data("null".utf8)
  }
{{#each operations}}

  public func {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}) async throws({{ir.Port}}Error) -> {{outputNative}} {
{{#if input}}
    let args: [String: Data] = [{{#each input sep=", "}}"{{id}}": encoded({{name}}){{/each}}]
{{else}}
    let args: [String: Data] = [:]
{{/if}}
{{#if returnsValue}}
    let answer = try next("{{id}}", args)
    guard let value = try? JSONDecoder().decode({{outputNative}}.self, from: answer) else {
      _ = try refuse("the answer scripted for {{id}} is not a value of its type")
      preconditionFailure("the answer scripted for {{id}} is not a value of its type")
    }
    return value
{{else}}
    _ = try next("{{id}}", args)
{{/if}}
  }
{{/each}}
}
