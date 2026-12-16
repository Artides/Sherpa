{{header}}
package generated.{{ir.package}}

/** {{description}} */
public object {{Id}} {
    /** The events of the machine. The id is the event's ID in the IR. */
    public enum class Event(public val id: String) {
{{#each events}}
        /** {{description}} */
        {{Id}}("{{id}}"),
{{/each}}
    }

    /**
     * The subject after the event: its {{subject.field}} is the state the transition leads to.
     * null when the machine ignores the event in the subject's state, or the state is terminal.
     */
    public fun apply(event: Event, subject: {{subject.type}}): {{subject.type}}? = TODO("sherpa: not generated")
}
