// Generated lend.domain/lifecycle/LoanLifecycle from lend.domain@0.1.0 key 31aa650e111a by android@1.0.0. Do not edit.
package lend.domain

import app.runtime.*

/** Lent, then due, then returned or lost; a due date can be pushed later. */
public object LoanLifecycle {
    /** The events of LoanLifecycle. [id] is the event's ID in the IR. */
    public enum class Event(public val id: String) {
        /** The due date has come. */
        ReachDue("reachDue"),
        /** The user says the thing came back. */
        MarkReturned("markReturned"),
        /** The user says the thing is not coming back. */
        MarkLost("markLost"),
        /** The user gives the friend more time. */
        Extend("extend"),
    }

    /**
     * [subject] after [event], with its `status` moved as the transitions say; null
     * when the event is ignored in the subject's state.
     * - fallsDue: reachDue from lent to due
     * - comesBack: markReturned from lent, due to returned
     * - isLost: markLost from lent, due to lost
     * - extended: extend from lent, due to lent
     */
    public fun apply(event: Event, subject: Loan): Loan? {
        val open = subject.status == LoanStatus.Lent || subject.status == LoanStatus.Due
        val to =
            when (event) {
                Event.ReachDue -> LoanStatus.Due.takeIf { subject.status == LoanStatus.Lent }
                Event.MarkReturned -> LoanStatus.Returned.takeIf { open }
                Event.MarkLost -> LoanStatus.Lost.takeIf { open }
                Event.Extend -> LoanStatus.Lent.takeIf { open }
            }
        return to?.let { subject.copy(status = it) }
    }
}
