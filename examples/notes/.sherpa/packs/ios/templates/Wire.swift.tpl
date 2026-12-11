{{header}}
import Foundation
import SherpaRuntime

/// The wire types of the IR, under their names in this module: `timestamp`, `duration` and `bytes`.
public typealias Timestamp = SherpaRuntime.Timestamp
public typealias TimeSpan = SherpaRuntime.TimeSpan
/// Bytes are Foundation's `Data`: base64 on the wire, `count` for `size()`.
public typealias Bytes = Foundation.Data
