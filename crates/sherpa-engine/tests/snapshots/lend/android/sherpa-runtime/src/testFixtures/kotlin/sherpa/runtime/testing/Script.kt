// sherpa: generated workspace/runtimeTesting from project key 99103387d74d by android@1.0.0. Do not edit.
package sherpa.runtime.testing

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import sherpa.runtime.Replayable
import sherpa.runtime.Wire
import sherpa.runtime.at
import sherpa.runtime.items
import sherpa.runtime.text

/** What a scripted port answers: a value, or one of its errors by ID. */
public sealed interface Answer {
    /** The call gives [value]. */
    public data class Returns(public val value: JsonElement) : Answer

    /** The call raises the error [error]. */
    public data class Fails(public val error: String) : Answer
}

/**
 * The calls a step of a scenario expects of the ports, and the calls the code made. A fake port
 * answers each call with the first expected call of the same operation; a call the step does not
 * expect stops the test with an [AssertionError], since nothing in the vectors says what it answers.
 */
public class Script {
    private val expected = mutableListOf<Pair<String, Answer>>()
    private val made = mutableListOf<JsonElement>()

    /** Sets the calls of the next step from its record's `calls`. */
    @Synchronized
    public fun expect(calls: List<JsonElement>) {
        expected.clear()
        made.clear()
        for (call in calls) {
            val operation = call.at("operation").text ?: continue
            val error = call.at("fails").text
            expected += operation to if (error != null) Answer.Fails(error) else Answer.Returns(call.at("returns"))
        }
    }

    /** The answer to a call of [operation] with [arguments], recorded as made. */
    @Synchronized
    public fun answer(operation: String, arguments: Map<String, JsonElement>): Answer {
        val index = expected.indexOfFirst { it.first == operation }
        if (index < 0) {
            throw AssertionError(
                "sherpa: the scenario does not expect a call of $operation with ${Wire.line(JsonObject(arguments))}",
            )
        }
        val answer = expected.removeAt(index).second
        val outcome =
            when (answer) {
                is Answer.Returns -> "returns" to answer.value
                is Answer.Fails -> "fails" to JsonPrimitive(answer.error)
            }
        made += JsonObject(mapOf("operation" to JsonPrimitive(operation), "with" to JsonObject(arguments), outcome))
        return answer
    }

    /** The calls made since the step began, in order. */
    @Synchronized
    public fun calls(): List<JsonElement> = made.toList()
}

/** The lines a test prints for the engine to read. */
public object Observe {
    /** Prints [value] after [prefix] on one line. */
    public fun print(prefix: String, value: JsonElement) {
        println("$prefix ${Wire.line(value)}")
    }
}

/** The text of the resource [name] on the test's class path. */
public fun resourceText(name: String): String {
    val loader = Thread.currentThread().contextClassLoader ?: Script::class.java.classLoader
    val url = loader.getResource(name) ?: throw AssertionError("sherpa: no resource $name")
    return url.readText()
}

/** The scenarios of a vectors file, by ID. */
public class Vectors(public val all: JsonElement) {
    /** The records of the scenario [id]. */
    public fun records(id: String): List<JsonElement> =
        all.at("scenarios").items.firstOrNull { it.at("id").text == id }?.at("records")?.items.orEmpty()

    public companion object {
        /** The vectors in the resource [name]. */
        public fun read(name: String): Vectors = Vectors(Wire.parse(resourceText(name)))
    }
}

/**
 * Replays the scenario [scenario] of [vectors] on [flow], step by step, with the ports answered by
 * [script]: each step prints one `SHERPA-OBSERVED` line in the suite [suite], for the engine to
 * compare with what the interpreter recorded.
 */
public suspend fun replay(suite: String, scenario: String, vectors: Vectors, script: Script, flow: Replayable) {
    for ((step, record) in vectors.records(scenario).withIndex()) {
        script.expect(record.at("calls").items)
        val action = record.at("action")
        val start = action.at("start")
        val send = action.at("send")
        if (start is JsonObject) {
            val opened = flow.sherpaStart(start.at("screen").text.orEmpty(), start.at("with"))
            check(opened) { "$scenario step $step: no screen ${Wire.line(action)}" }
        } else if (send is JsonObject) {
            val sent = flow.sherpaSend(send.at("event").text.orEmpty(), send.at("with"))
            check(sent) { "$scenario step $step: the screen on top has no event ${Wire.line(action)}" }
        }
        val observed = flow.sherpaObserved() + ("calls" to JsonArray(script.calls()))
        val line =
            mapOf(
                "suite" to JsonPrimitive(suite),
                "scenario" to JsonPrimitive(scenario),
                "step" to JsonPrimitive(step),
                "observed" to JsonObject(observed),
            )
        Observe.print("SHERPA-OBSERVED", JsonObject(line))
    }
}
