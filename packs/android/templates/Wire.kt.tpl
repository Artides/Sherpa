{{header}}
package generated.sherpa

import java.util.Base64
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder

/** An instant, to the millisecond. On the wire: RFC 3339 in UTC, `2026-01-02T03:04:05.250Z`. */
@Serializable(with = TimestampSerializer::class)
public data class Timestamp(
    /** Milliseconds since 1970-01-01T00:00:00Z. */
    public val epochMilliseconds: Long,
) : Comparable<Timestamp> {
    /** The wire form: whole seconds have no fraction, anything else has three digits. */
    public val wire: String get() = java.time.Instant.ofEpochMilli(epochMilliseconds).toString()

    override fun compareTo(other: Timestamp): Int = epochMilliseconds.compareTo(other.epochMilliseconds)

    /** The instant a span later. A span counts in whole milliseconds here. */
    public operator fun plus(span: TimeSpan): Timestamp = Timestamp(epochMilliseconds + span.wholeMilliseconds)

    public operator fun minus(span: TimeSpan): Timestamp = Timestamp(epochMilliseconds - span.wholeMilliseconds)

    /** The span from the other instant to this one. */
    public operator fun minus(other: Timestamp): TimeSpan = TimeSpan((epochMilliseconds - other.epochMilliseconds) * 1_000_000)

    override fun toString(): String = wire

    public companion object {
        private val form = Regex("""\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,3})?Z""")

        /** Reads the wire form. Null when the text is not one. */
        public fun parse(wire: String): Timestamp? =
            if (!form.matches(wire)) {
                null
            } else {
                try {
                    Timestamp(java.time.Instant.parse(wire).toEpochMilli())
                } catch (_: java.time.format.DateTimeParseException) {
                    null
                }
            }
    }
}

/** A length of time, to the nanosecond; it may be negative. On the wire: seconds with an `s`, `90s`, `0.25s`. */
@Serializable(with = TimeSpanSerializer::class)
public data class TimeSpan(public val nanoseconds: Long) : Comparable<TimeSpan> {
    /** The span in whole milliseconds, rounded down. */
    public val wholeMilliseconds: Long get() = Math.floorDiv(nanoseconds, 1_000_000L)

    /** The wire form, exact, without zeros at the end of the fraction. */
    public val wire: String
        get() {
            val magnitude = if (nanoseconds < 0) -nanoseconds else nanoseconds
            val fraction = (magnitude % 1_000_000_000L).toString().padStart(9, '0').trimEnd('0')
            return (if (nanoseconds < 0) "-" else "") + (magnitude / 1_000_000_000L) + (if (fraction.isEmpty()) "" else ".$fraction") + "s"
        }

    override fun compareTo(other: TimeSpan): Int = nanoseconds.compareTo(other.nanoseconds)

    public operator fun plus(other: TimeSpan): TimeSpan = TimeSpan(nanoseconds + other.nanoseconds)

    public operator fun minus(other: TimeSpan): TimeSpan = TimeSpan(nanoseconds - other.nanoseconds)

    public operator fun unaryMinus(): TimeSpan = TimeSpan(-nanoseconds)

    override fun toString(): String = wire

    public companion object {
        private val form = Regex("""(-?)(\d+)(?:\.(\d{1,9}))?s""")

        public fun ofSeconds(seconds: Long): TimeSpan = TimeSpan(seconds * 1_000_000_000L)

        public fun ofMilliseconds(milliseconds: Long): TimeSpan = TimeSpan(milliseconds * 1_000_000L)

        /** Reads the wire form. Null when the text is not one. */
        public fun parse(wire: String): TimeSpan? {
            val match = form.matchEntire(wire) ?: return null
            val whole = match.groupValues[2].toLongOrNull() ?: return null
            val total = whole * 1_000_000_000L + match.groupValues[3].padEnd(9, '0').toLong()
            return TimeSpan(if (match.groupValues[1] == "-") -total else total)
        }
    }
}

/** Bytes, equal when their content is. On the wire: base64 with padding. */
@Serializable(with = BytesSerializer::class)
public class Bytes(value: ByteArray) {
    private val value: ByteArray = value.copyOf()

    /** How many bytes there are: `size()` of the IR. */
    public val size: Int get() = value.size

    public val wire: String get() = Base64.getEncoder().encodeToString(value)

    public fun toByteArray(): ByteArray = value.copyOf()

    override fun equals(other: Any?): Boolean = other is Bytes && value.contentEquals(other.value)

    override fun hashCode(): Int = value.contentHashCode()

    override fun toString(): String = wire

    public companion object {
        /** Reads the wire form. Null when the text is not one. */
        public fun parse(wire: String): Bytes? =
            try {
                Bytes(Base64.getDecoder().decode(wire))
            } catch (_: IllegalArgumentException) {
                null
            }
    }
}

internal object TimestampSerializer : KSerializer<Timestamp> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("generated.sherpa.Timestamp", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Timestamp): Unit = encoder.encodeString(value.wire)

    override fun deserialize(decoder: Decoder): Timestamp {
        val text = decoder.decodeString()
        return Timestamp.parse(text) ?: throw SerializationException("$text is not a timestamp")
    }
}

internal object TimeSpanSerializer : KSerializer<TimeSpan> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("generated.sherpa.TimeSpan", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: TimeSpan): Unit = encoder.encodeString(value.wire)

    override fun deserialize(decoder: Decoder): TimeSpan {
        val text = decoder.decodeString()
        return TimeSpan.parse(text) ?: throw SerializationException("$text is not a duration")
    }
}

internal object BytesSerializer : KSerializer<Bytes> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("generated.sherpa.Bytes", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Bytes): Unit = encoder.encodeString(value.wire)

    override fun deserialize(decoder: Decoder): Bytes {
        val text = decoder.decodeString()
        return Bytes.parse(text) ?: throw SerializationException("$text is not base64")
    }
}
