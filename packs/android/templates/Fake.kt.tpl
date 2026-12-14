{{header}}
package generated.{{ir.package}}

{{#each requires}}
import generated.{{package}}.*
{{/each}}
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement

/** A {{ir.Port}} for tests. It answers what the test scripted, in order, and records every call. */
public class Fake{{ir.Port}} : {{ir.Port}} {
    /** One scripted answer: the value to return as JSON, or the ID of the port error the call fails with. */
    public data class Answer(public val operation: String, public val returns: JsonElement?, public val fails: String?)

    /** One call that was made, with its arguments as a JSON object. */
    public data class Call(public val operation: String, public val args: JsonObject)

    private val answers: ArrayDeque<Answer> = ArrayDeque()
    private val made: MutableList<Call> = mutableListOf()
    private val wrong: MutableList<String> = mutableListOf()

    /** What went wrong with the fake itself: a call nobody scripted, or an answer that is no value of the type. A test fails on any. */
    public val misuse: List<String> get() = wrong.toList()

    /** The scripted answers nobody asked for. */
    public val unanswered: Int get() = answers.size

    public fun script(answer: Answer) {
        answers.addLast(answer)
    }

    /** The calls made since the last time this was asked. */
    public fun takeCalls(): List<Call> {
        val calls = made.toList()
        made.clear()
        return calls
    }

    private fun next(operation: String, args: Map<String, JsonElement>): {{ir.Port}}Result<JsonElement> {
        made.add(Call(operation, JsonObject(args.toSortedMap())))
        val answer = answers.removeFirstOrNull() ?: return refuse("$operation was called and no answer is scripted")
        if (answer.operation != operation) {
            return refuse("$operation was called and the next scripted answer is for ${answer.operation}")
        }
        val error = {{ir.Port}}Error.entries.firstOrNull { it.id == answer.fails }
        return if (error != null) {{ir.Port}}Result.Failed(error) else {{ir.Port}}Result.Ok(answer.returns ?: JsonNull)
    }

    /** A fake cannot answer what was not scripted. It records the misuse and fails the call. */
    private fun refuse(what: String): {{ir.Port}}Result.Failed {
        wrong.add(what)
        return {{ir.Port}}Result.Failed({{ir.Port}}Error.entries.first())
    }

    private inline fun <reified T> typed(operation: String, answer: {{ir.Port}}Result<JsonElement>): {{ir.Port}}Result<T> = when (answer) {
        is {{ir.Port}}Result.Failed -> answer
        is {{ir.Port}}Result.Ok -> try {
            {{ir.Port}}Result.Ok(Json.decodeFromJsonElement<T>(answer.value))
        } catch (_: SerializationException) {
            refuse("the answer scripted for $operation is not a value of its type")
        } catch (_: IllegalArgumentException) {
            refuse("the answer scripted for $operation is not a value of its type")
        }
    }
{{#each operations}}

    override suspend fun {{name}}({{#each input sep=", "}}{{name}}: {{typeNative}}{{/each}}): {{ir.Port}}Result<{{outputNative}}> {
        val args = mapOf<String, JsonElement>({{#each input sep=", "}}"{{id}}" to Json.encodeToJsonElement({{name}}){{/each}})
{{#if returnsValue}}
        return typed("{{id}}", next("{{id}}", args))
{{else}}
        return when (val answer = next("{{id}}", args)) {
            is {{ir.Port}}Result.Failed -> answer
            is {{ir.Port}}Result.Ok -> {{ir.Port}}Result.Ok(Unit)
        }
{{/if}}
    }
{{/each}}
}
