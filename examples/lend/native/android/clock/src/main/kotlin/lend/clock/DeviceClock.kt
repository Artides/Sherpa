package lend.clock

import app.runtime.AppEnvironment
import app.runtime.Timestamp
import java.time.Clock
import java.time.DateTimeException
import java.time.Instant
import java.time.ZoneOffset
import java.time.temporal.ChronoUnit

/**
 * The clock of lend.clock for [environment]: the phone's clock in UTC, or under tests a clock
 * that always gives the same instant, so a test reads the same time on every run.
 */
public fun makeLendClock(environment: AppEnvironment): LendClockPort =
    if (environment.testing) {
        UtcClock(Clock.fixed(TESTING_NOW, ZoneOffset.UTC))
    } else {
        UtcClock(Clock.systemUTC())
    }

/** The instant the clock gives under tests. */
private val TESTING_NOW: Instant = Instant.parse("2027-01-04T09:00:00Z")

/** The time [source] gives, to the millisecond, as the wire format writes instants. */
private class UtcClock(private val source: Clock) : LendClockPort {
    override suspend fun now(): Timestamp =
        try {
            source.instant().truncatedTo(ChronoUnit.MILLIS)
        } catch (e: DateTimeException) {
            throw LendClockException(LendClockError.Unavailable)
        }
}
