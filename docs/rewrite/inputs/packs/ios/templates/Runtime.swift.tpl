{{header}}
import Foundation

/// An instant, to the millisecond. On the wire: RFC 3339 in UTC, `2026-01-02T03:04:05.250Z`.
public struct Timestamp: Codable, Sendable, Hashable, Comparable, CustomStringConvertible {
  /// Milliseconds since 1970-01-01T00:00:00Z.
  public var epochMilliseconds: Int64

  public init(epochMilliseconds: Int64) {
    self.epochMilliseconds = epochMilliseconds
  }

  public init(_ date: Date) {
    epochMilliseconds = Int64((date.timeIntervalSince1970 * 1000).rounded())
  }

  /// Reads the wire form. Nil when the text is not one.
  public init?(wire: String) {
    let text = Array(wire.utf8)
    func number(_ from: Int, _ count: Int) -> Int64? {
      guard from + count <= text.count else { return nil }
      var value: Int64 = 0
      for byte in text[from..<(from + count)] {
        guard byte >= 48, byte <= 57 else { return nil }
        value = value * 10 + Int64(byte - 48)
      }
      return value
    }
    func has(_ at: Int, _ character: Character) -> Bool { at < text.count && text[at] == character.asciiValue }
    guard text.count >= 20, has(4, "-"), has(7, "-"), has(10, "T"), has(13, ":"), has(16, ":"), text.last == Character("Z").asciiValue,
      let year = number(0, 4), let month = number(5, 2), let day = number(8, 2),
      let hour = number(11, 2), let minute = number(14, 2), let second = number(17, 2),
      (1...12).contains(month), (1...31).contains(day), hour < 24, minute < 60, second < 60
    else { return nil }
    var fraction: Int64 = 0
    if text.count > 20 {
      let digits = text.count - 21
      guard has(19, "."), (1...3).contains(digits), let value = number(20, digits) else { return nil }
      fraction = value * (digits == 1 ? 100 : digits == 2 ? 10 : 1)
    }
    // Days from the civil date, in the proleptic Gregorian calendar.
    let y = month <= 2 ? year - 1 : year
    let era = (y >= 0 ? y : y - 399) / 400
    let yearOfEra = y - era * 400
    let dayOfYear = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1
    let dayOfEra = yearOfEra * 365 + yearOfEra / 4 - yearOfEra / 100 + dayOfYear
    let days = era * 146_097 + dayOfEra - 719_468
    epochMilliseconds = ((days * 24 + hour) * 60 + minute) * 60_000 + second * 1000 + fraction
  }

  public var date: Date { Date(timeIntervalSince1970: Double(epochMilliseconds) / 1000) }

  /// The wire form: whole seconds have no fraction, anything else has three digits.
  public var wire: String {
    func floorDivide(_ a: Int64, _ b: Int64) -> Int64 { a >= 0 ? a / b : -((-a + b - 1) / b) }
    let days = floorDivide(epochMilliseconds, 86_400_000)
    let inDay = epochMilliseconds - days * 86_400_000
    let z = days + 719_468
    let era = floorDivide(z, 146_097)
    let dayOfEra = z - era * 146_097
    let yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36_524 - dayOfEra / 146_096) / 365
    let dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100)
    let mp = (5 * dayOfYear + 2) / 153
    let day = dayOfYear - (153 * mp + 2) / 5 + 1
    let month = mp < 10 ? mp + 3 : mp - 9
    let year = yearOfEra + era * 400 + (month <= 2 ? 1 : 0)
    func pad(_ value: Int64, _ width: Int) -> String {
      let digits = String(value)
      return String(repeating: "0", count: max(0, width - digits.count)) + digits
    }
    let milliseconds = inDay % 1000
    let time = "\(pad(inDay / 3_600_000, 2)):\(pad(inDay / 60_000 % 60, 2)):\(pad(inDay / 1000 % 60, 2))"
    return "\(pad(year, 4))-\(pad(month, 2))-\(pad(day, 2))T\(time)\(milliseconds == 0 ? "" : "." + pad(milliseconds, 3))Z"
  }

  public var description: String { wire }

  public init(from decoder: any Decoder) throws {
    let container = try decoder.singleValueContainer()
    let text = try container.decode(String.self)
    guard let value = Timestamp(wire: text) else {
      throw DecodingError.dataCorruptedError(in: container, debugDescription: "\(text) is not a timestamp")
    }
    self = value
  }

  public func encode(to encoder: any Encoder) throws {
    var container = encoder.singleValueContainer()
    try container.encode(wire)
  }

  public static func < (a: Timestamp, b: Timestamp) -> Bool { a.epochMilliseconds < b.epochMilliseconds }

  /// The instant a span later. A span counts in whole milliseconds here.
  public static func + (instant: Timestamp, span: TimeSpan) -> Timestamp {
    Timestamp(epochMilliseconds: instant.epochMilliseconds + span.wholeMilliseconds)
  }

  public static func - (instant: Timestamp, span: TimeSpan) -> Timestamp {
    Timestamp(epochMilliseconds: instant.epochMilliseconds - span.wholeMilliseconds)
  }

  /// The span from the second instant to the first.
  public static func - (a: Timestamp, b: Timestamp) -> TimeSpan {
    TimeSpan(nanoseconds: (a.epochMilliseconds - b.epochMilliseconds) * 1_000_000)
  }
}

/// A length of time, to the nanosecond; it may be negative. On the wire: seconds with an `s`, `90s`, `0.25s`.
public struct TimeSpan: Codable, Sendable, Hashable, Comparable, CustomStringConvertible {
  public var nanoseconds: Int64

  public init(nanoseconds: Int64) {
    self.nanoseconds = nanoseconds
  }

  public init(seconds: Int64) {
    nanoseconds = seconds * 1_000_000_000
  }

  public init(milliseconds: Int64) {
    nanoseconds = milliseconds * 1_000_000
  }

  /// Reads the wire form. Nil when the text is not one.
  public init?(wire: String) {
    var text = Substring(wire)
    guard text.hasSuffix("s") else { return nil }
    text = text.dropLast()
    let negative = text.hasPrefix("-")
    if negative { text = text.dropFirst() }
    let parts = text.split(separator: ".", omittingEmptySubsequences: false)
    guard (1...2).contains(parts.count), !parts[0].isEmpty, parts[0].allSatisfy(\.isASCIIDigit), let whole = Int64(parts[0]) else { return nil }
    var fraction: Int64 = 0
    if parts.count == 2 {
      guard (1...9).contains(parts[1].count), parts[1].allSatisfy(\.isASCIIDigit), let value = Int64(parts[1]) else { return nil }
      fraction = value
      for _ in parts[1].count..<9 { fraction *= 10 }
    }
    let total = whole * 1_000_000_000 + fraction
    nanoseconds = negative ? -total : total
  }

  /// The wire form, exact, without zeros at the end of the fraction.
  public var wire: String {
    let magnitude = nanoseconds.magnitude
    var fraction = String(magnitude % 1_000_000_000)
    fraction = String(repeating: "0", count: 9 - fraction.count) + fraction
    while fraction.hasSuffix("0") { fraction.removeLast() }
    return "\(nanoseconds < 0 ? "-" : "")\(magnitude / 1_000_000_000)\(fraction.isEmpty ? "" : "." + fraction)s"
  }

  public var description: String { wire }

  /// The span in whole milliseconds, rounded down.
  public var wholeMilliseconds: Int64 {
    nanoseconds >= 0 ? nanoseconds / 1_000_000 : -((-nanoseconds + 999_999) / 1_000_000)
  }

  public var duration: Duration { .nanoseconds(nanoseconds) }

  public init(from decoder: any Decoder) throws {
    let container = try decoder.singleValueContainer()
    let text = try container.decode(String.self)
    guard let value = TimeSpan(wire: text) else {
      throw DecodingError.dataCorruptedError(in: container, debugDescription: "\(text) is not a duration")
    }
    self = value
  }

  public func encode(to encoder: any Encoder) throws {
    var container = encoder.singleValueContainer()
    try container.encode(wire)
  }

  public static func < (a: TimeSpan, b: TimeSpan) -> Bool { a.nanoseconds < b.nanoseconds }
  public static func + (a: TimeSpan, b: TimeSpan) -> TimeSpan { TimeSpan(nanoseconds: a.nanoseconds + b.nanoseconds) }
  public static func - (a: TimeSpan, b: TimeSpan) -> TimeSpan { TimeSpan(nanoseconds: a.nanoseconds - b.nanoseconds) }
  public static prefix func - (a: TimeSpan) -> TimeSpan { TimeSpan(nanoseconds: -a.nanoseconds) }
}

private extension Character {
  var isASCIIDigit: Bool { isASCII && isNumber }
}
