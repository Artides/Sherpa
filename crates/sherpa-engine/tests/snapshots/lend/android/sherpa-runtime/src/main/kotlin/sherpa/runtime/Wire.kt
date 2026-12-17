// sherpa: generated workspace/runtimeWire from project key cc89f75534d9 by android@1.0.0. Do not edit.
package sherpa.runtime

import java.time.Instant
import java.time.OffsetDateTime
import java.time.format.DateTimeFormatter
import java.time.format.DateTimeParseException
import java.util.Base64
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.modules.contextual
import kotlinx.serialization.serializer

/**
 * The wire format of the IR's values: RFC 3339 instants in UTC to the millisecond, durations as
 * [TimeSpan], bytes as base64, absent optionals left out. The vectors, the scripted answers and
 * the observation lines all hold values in this form, as [JsonElement]s.
 */
public object Wire {
    /** The JSON format of the engine's values. */
    @OptIn(ExperimentalSerializationApi::class)
    public val format: Json = Json {
        explicitNulls = false
        serializersModule = SerializersModule { contextual(InstantSerializer) }
    }

    /** [value] decoded from its wire form; a [SerializationException] when it is not a [T]. */
    public inline fun <reified T> decode(value: JsonElement): T =
        format.decodeFromJsonElement(format.serializersModule.serializer<T>(), value)

    /** [value] in its wire form. */
    public inline fun <reified T> json(value: T): JsonElement =
        format.encodeToJsonElement(format.serializersModule.serializer<T>(), value)

    /** [value] decoded from its wire form, or what [otherwise] does when it is not a [T]. */
    public inline fun <reified T> decode(value: JsonElement, otherwise: () -> Nothing): T =
        try {
            decode<T>(value)
        } catch (e: IllegalArgumentException) {
            otherwise()
        }

    /** The JSON value of [text]. */
    public fun parse(text: String): JsonElement = format.parseToJsonElement(text)

    /** One line of canonical JSON: keys sorted by Unicode scalar value, integers without a fraction. */
    public fun line(value: JsonElement): String =
        format.encodeToString(JsonElement.serializer(), canonical(value))

    private fun canonical(value: JsonElement): JsonElement =
        when (value) {
            is JsonObject ->
                JsonObject(
                    value.entries
                        .sortedWith { a, b -> scalarOrder(a.key, b.key) }
                        .associate { it.key to canonical(it.value) },
                )
            is JsonArray -> JsonArray(value.map(::canonical))
            is JsonPrimitive -> integral(value)
        }

    private fun integral(value: JsonPrimitive): JsonPrimitive {
        if (value is JsonNull || value.isString) return value
        val number = value.content.toDoubleOrNull() ?: return value
        val whole = number.toLong()
        val exact = whole.toDouble() == number && kotlin.math.abs(number) < 9.007199254740992E15
        return if (exact) JsonPrimitive(whole) else value
    }

    private fun scalarOrder(a: String, b: String): Int {
        val x = a.encodeToByteArray()
        val y = b.encodeToByteArray()
        for (i in 0 until minOf(x.size, y.size)) {
            val c = (x[i].toInt() and 0xFF) - (y[i].toInt() and 0xFF)
            if (c != 0) return c
        }
        return x.size - y.size
    }

    /** The instant an RFC 3339 text names. */
    public fun instant(text: String): Instant =
        try {
            OffsetDateTime.parse(text).toInstant()
        } catch (e: DateTimeParseException) {
            throw SerializationException("not an instant: $text")
        }

    /** An instant as the engine writes it: UTC, milliseconds only when not zero. */
    public fun text(instant: Instant): String {
        val ms = instant.toEpochMilli()
        val base = DateTimeFormatter.ISO_INSTANT.format(Instant.ofEpochSecond(Math.floorDiv(ms, 1000L)))
        val fraction = Math.floorMod(ms, 1000L)
        return if (fraction == 0L) base else base.dropLast(1) + "." + fraction.toString().padStart(3, '0') + "Z"
    }

    /** The milliseconds a duration's text names. */
    public fun milliseconds(text: String): Long {
        val body = text.removeSuffix("s")
        val negative = body.startsWith("-")
        val parts = body.removePrefix("-").split(".")
        val whole = parts[0].toLongOrNull()
        val fraction = parts.getOrNull(1)
        if (body == text || parts.size > 2 || whole == null || (fraction != null && fraction.length !in 1..3)) {
            throw SerializationException("not a duration: $text")
        }
        val ms = whole * 1000 + (fraction?.padEnd(3, '0')?.toLongOrNull() ?: 0L)
        return if (negative) -ms else ms
    }

    /** A duration's text. */
    public fun text(milliseconds: Long): String {
        val sign = if (milliseconds < 0) "-" else ""
        val a = kotlin.math.abs(milliseconds)
        val fraction = (a % 1000).toString().padStart(3, '0').trimEnd('0')
        return if (fraction.isEmpty()) "$sign${a / 1000}s" else "$sign${a / 1000}.${fraction}s"
    }
}

/** The member [key] of an object; [JsonNull] otherwise. */
public fun JsonElement.at(key: String): JsonElement = (this as? JsonObject)?.get(key) ?: JsonNull

/** The text of a string; null otherwise. */
public val JsonElement.text: String?
    get() = (this as? JsonPrimitive)?.takeIf { it.isString }?.content

/** The items of an array; empty otherwise. */
public val JsonElement.items: List<JsonElement>
    get() = this as? JsonArray ?: emptyList()

/** An instant of the IR's `timestamp`. */
public typealias Timestamp = @Serializable(with = InstantSerializer::class) Instant

/** Writes an [Instant] as the engine does. */
public object InstantSerializer : KSerializer<Instant> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("sherpa.Timestamp", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Instant): Unit = encoder.encodeString(Wire.text(value))

    override fun deserialize(decoder: Decoder): Instant = Wire.instant(decoder.decodeString())
}

/**
 * A span of time, written as the engine writes a duration: seconds with up to three decimals and
 * an `s`, such as `90s` or `-1.5s`.
 */
@Serializable(with = TimeSpanSerializer::class)
public data class TimeSpan(public val milliseconds: Long) : Comparable<TimeSpan> {
    override fun compareTo(other: TimeSpan): Int = milliseconds.compareTo(other.milliseconds)

    override fun toString(): String = Wire.text(milliseconds)
}

/** Writes a [TimeSpan] as the engine does. */
public object TimeSpanSerializer : KSerializer<TimeSpan> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("sherpa.TimeSpan", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: TimeSpan): Unit = encoder.encodeString(Wire.text(value.milliseconds))

    override fun deserialize(decoder: Decoder): TimeSpan = TimeSpan(Wire.milliseconds(decoder.decodeString()))
}

/** The IR's `bytes`: an immutable byte string, written as base64. */
@Serializable(with = BytesSerializer::class)
public class Bytes(content: ByteArray) {
    private val content: ByteArray = content.copyOf()

    /** A copy of the bytes. */
    public fun toByteArray(): ByteArray = content.copyOf()

    override fun equals(other: Any?): Boolean = other is Bytes && content.contentEquals(other.content)

    override fun hashCode(): Int = content.contentHashCode()

    override fun toString(): String = Base64.getEncoder().encodeToString(content)
}

/** Writes [Bytes] as base64. */
public object BytesSerializer : KSerializer<Bytes> {
    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor("sherpa.Bytes", PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: Bytes): Unit = encoder.encodeString(value.toString())

    override fun deserialize(decoder: Decoder): Bytes =
        try {
            Bytes(Base64.getDecoder().decode(decoder.decodeString()))
        } catch (e: IllegalArgumentException) {
            throw SerializationException("not base64: ${e.message}")
        }
}

/**
 * What the host gives a module people own when it makes a port's implementation: whether the code
 * runs under tests, and on a device the app's `android.content.Context`, which the module casts.
 */
public data class SherpaEnvironment(
    public val testing: Boolean,
    public val context: Any? = null,
)

/** Runs [operation], or throws what [onTimeout] gives when it takes longer than [milliseconds]. */
public suspend fun <T> withTimeLimit(milliseconds: Long, onTimeout: () -> Throwable, operation: suspend () -> T): T {
    val done = withTimeoutOrNull(milliseconds) { Done(operation()) }
    if (done == null) throw onTimeout()
    return done.value
}

private class Done<T>(val value: T)

/** What a feature's flow gives the scenario tests, in the vectors' terms. */
public interface Replayable {
    /** Opens [screen] with the arguments a scenario gives; false for a screen the feature does not have. */
    public suspend fun sherpaStart(screen: String, with: JsonElement): Boolean

    /** Sends the event a scenario names to the screen on top; false when it has no such event. */
    public suspend fun sherpaSend(event: String, with: JsonElement): Boolean

    /** What a test observes after a step: the stack, the screen on top and its state. */
    public fun sherpaObserved(): Map<String, JsonElement>
}
