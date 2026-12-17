// sherpa: generated workspace/runtimeWire from project key dd2237a43fc0 by ios@1.0.0. Do not edit.
import Foundation

/// A value as the engine writes it in JSON: the vectors, the scripted answers and the observation
/// lines all hold values of this form.
public enum JSONValue: Codable, Equatable, Hashable, Sendable {
  case null
  case bool(Bool)
  case number(Double)
  case string(String)
  case array([JSONValue])
  case object([String: JSONValue])

  public init(from decoder: any Decoder) throws {
    let c = try decoder.singleValueContainer()
    if c.decodeNil() {
      self = .null
    } else if let b = try? c.decode(Bool.self) {
      self = .bool(b)
    } else if let n = try? c.decode(Double.self) {
      self = .number(n)
    } else if let s = try? c.decode(String.self) {
      self = .string(s)
    } else if let a = try? c.decode([JSONValue].self) {
      self = .array(a)
    } else {
      self = .object(try c.decode([String: JSONValue].self))
    }
  }

  public func encode(to encoder: any Encoder) throws {
    var c = encoder.singleValueContainer()
    switch self {
    case .null: try c.encodeNil()
    case .bool(let b): try c.encode(b)
    case .number(let n):
      if n.rounded() == n, abs(n) < 9_007_199_254_740_992 { try c.encode(Int64(n)) } else { try c.encode(n) }
    case .string(let s): try c.encode(s)
    case .array(let a): try c.encode(a)
    case .object(let o): try c.encode(o)
    }
  }

  /// The member `key` of an object; `.null` otherwise.
  public subscript(key: String) -> JSONValue {
    if case .object(let o) = self { return o[key] ?? .null }
    return .null
  }

  /// The text of a string; nil otherwise.
  public var string: String? {
    if case .string(let s) = self { return s }
    return nil
  }

  /// The items of an array; empty otherwise.
  public var items: [JSONValue] {
    if case .array(let a) = self { return a }
    return []
  }

  /// The members of an object; empty otherwise.
  public var members: [String: JSONValue] {
    if case .object(let o) = self { return o }
    return [:]
  }
}

/// A span of time, written as the engine writes a duration: seconds with up to three decimals and
/// an `s`, such as `90s` or `-1.5s`.
public struct TimeSpan: Codable, Comparable, Hashable, Sendable {
  /// Its length in milliseconds.
  public var milliseconds: Int64

  public init(milliseconds: Int64) {
    self.milliseconds = milliseconds
  }

  public init(from decoder: any Decoder) throws {
    let c = try decoder.singleValueContainer()
    let text = try c.decode(String.self)
    guard let ms = Wire.milliseconds(of: text) else {
      throw DecodingError.dataCorruptedError(in: c, debugDescription: "not a duration: \(text)")
    }
    milliseconds = ms
  }

  public func encode(to encoder: any Encoder) throws {
    var c = encoder.singleValueContainer()
    try c.encode(Wire.text(ofMilliseconds: milliseconds))
  }

  public static func < (a: TimeSpan, b: TimeSpan) -> Bool { a.milliseconds < b.milliseconds }
}

/// The wire format of the IR's values: RFC 3339 instants in UTC to the millisecond, durations as
/// `TimeSpan`, bytes as base64, objects with sorted keys.
public enum Wire {
  /// A decoder for values the engine wrote.
  public static func decoder() -> JSONDecoder {
    let d = JSONDecoder()
    d.dateDecodingStrategy = .custom { decoder in
      let c = try decoder.singleValueContainer()
      let text = try c.decode(String.self)
      guard let date = instant(of: text) else {
        throw DecodingError.dataCorruptedError(in: c, debugDescription: "not an instant: \(text)")
      }
      return date
    }
    d.dataDecodingStrategy = .base64
    return d
  }

  /// An encoder that writes values as the engine does.
  public static func encoder() -> JSONEncoder {
    let e = JSONEncoder()
    e.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
    e.dateEncodingStrategy = .custom { date, encoder in
      var c = encoder.singleValueContainer()
      try c.encode(text(of: date))
    }
    e.dataEncodingStrategy = .base64
    return e
  }

  /// `value` decoded from its wire form.
  public static func decode<T: Decodable>(_ type: T.Type, from value: JSONValue) throws -> T {
    try decoder().decode(T.self, from: encoder().encode(value))
  }

  /// The constant the IR fixes, from its canonical JSON text; the engine checked it against its
  /// type, so a failure here is a fault of the generated code.
  public static func constant<T: Decodable>(_ json: String, as type: T.Type) -> T {
    do {
      let value = try decoder().decode(JSONValue.self, from: Data(json.utf8))
      return try decode(T.self, from: value)
    } catch {
      fatalError("sherpa: the constant \(json) is not a \(T.self): \(error)")
    }
  }

  /// `value` in its wire form.
  public static func json<T: Encodable>(_ value: T) -> JSONValue {
    guard let data = try? encoder().encode(value),
      let json = try? decoder().decode(JSONValue.self, from: data)
    else { return .null }
    return json
  }

  /// One line of canonical JSON: sorted keys, no spaces.
  public static func line(_ value: JSONValue) -> String {
    guard let data = try? encoder().encode(value) else { return "null" }
    return String(decoding: data, as: UTF8.self)
  }

  /// The instant an RFC 3339 text names.
  public static func instant(of text: String) -> Date? {
    let f = ISO8601DateFormatter()
    f.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
    if let d = f.date(from: text) { return d }
    f.formatOptions = [.withInternetDateTime]
    return f.date(from: text)
  }

  /// An instant as the engine writes it: UTC, milliseconds only when not zero.
  public static func text(of date: Date) -> String {
    let ms = Int64((date.timeIntervalSince1970 * 1000).rounded())
    let whole = Date(timeIntervalSince1970: TimeInterval(ms.floorDiv(1000)))
    let f = ISO8601DateFormatter()
    f.formatOptions = [.withInternetDateTime]
    f.timeZone = TimeZone(identifier: "UTC")
    let base = f.string(from: whole)
    let frac = ms.floorMod(1000)
    guard frac != 0 else { return base }
    return base.dropLast() + "." + String(format: "%03d", frac) + "Z"
  }

  /// The milliseconds a duration's text names.
  public static func milliseconds(of text: String) -> Int64? {
    guard text.hasSuffix("s") else { return nil }
    let body = text.dropLast()
    let negative = body.hasPrefix("-")
    let digits = negative ? body.dropFirst() : body
    let parts = digits.split(separator: ".", omittingEmptySubsequences: false)
    guard parts.count <= 2, let whole = Int64(parts[0]) else { return nil }
    var frac: Int64 = 0
    if parts.count == 2 {
      let f = parts[1]
      guard (1...3).contains(f.count), let n = Int64(f) else { return nil }
      frac = n * Int64([1, 100, 10, 1][f.count])
    }
    let ms = whole * 1000 + frac
    return negative ? -ms : ms
  }

  /// A duration's text.
  public static func text(ofMilliseconds ms: Int64) -> String {
    let sign = ms < 0 ? "-" : ""
    let a = abs(ms)
    let (whole, frac) = (a / 1000, a % 1000)
    guard frac != 0 else { return "\(sign)\(whole)s" }
    var f = String(format: "%03d", frac)
    while f.hasSuffix("0") { f.removeLast() }
    return "\(sign)\(whole).\(f)s"
  }
}

extension Int64 {
  fileprivate func floorDiv(_ d: Int64) -> Int64 { (self - floorMod(d)) / d }
  fileprivate func floorMod(_ d: Int64) -> Int64 { ((self % d) + d) % d }
}

/// What the host gives a module people own when it makes a port's implementation.
public struct SherpaEnvironment: Sendable {
  /// Whether the code runs under tests.
  public var testing: Bool

  public init(testing: Bool) {
    self.testing = testing
  }
}

/// Runs `operation`, or gives `onTimeout` when it takes longer than `milliseconds`.
public func withTimeout<T: Sendable, E: Error>(
  milliseconds: Int, onTimeout: E, _ operation: @escaping @Sendable () async throws(E) -> T
) async throws(E) -> T {
  let result: Result<T, E> = await withTaskGroup(of: Result<T, E>?.self) { group in
    group.addTask {
      do throws(E) { return .success(try await operation()) } catch { return .failure(error) }
    }
    group.addTask {
      try? await Task.sleep(for: .milliseconds(milliseconds))
      return Task.isCancelled ? nil : .failure(onTimeout)
    }
    var first: Result<T, E>? = nil
    while first == nil, let next = await group.next() { first = next }
    group.cancelAll()
    return first ?? .failure(onTimeout)
  }
  return try result.get()
}
