import Foundation
import AppRuntime
import LendClock

/// The clock of lend.clock for the app: the device's own time, which `Date` keeps in UTC. Under
/// tests it gives one fixed instant, so a run prints the same thing every time.
public func makeLendClock(environment: AppEnvironment) -> any LendClockPort {
  environment.testing ? FixedClock() : DeviceClock()
}

/// The device's time.
struct DeviceClock: LendClockPort {
  func now() async throws(LendClockError) -> Date {
    Date()
  }
}

/// One instant, always the same: 2027-01-04T09:00:00Z.
struct FixedClock: LendClockPort {
  func now() async throws(LendClockError) -> Date {
    Date(timeIntervalSince1970: 1_799_053_200)
  }
}
