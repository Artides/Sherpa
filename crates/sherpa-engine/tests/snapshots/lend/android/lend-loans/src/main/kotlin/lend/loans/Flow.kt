// Generated lend.loans/flow from lend.loans@0.1.0 key 62b1a9041988 by android@1.0.0. Do not edit.
package lend.loans

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import lend.clock.*
import lend.domain.*
import lend.loanstore.*
import lend.reminders.*
import app.runtime.*

/**
 * The screens of lend.loans that are open, and the moves between them, as its navigation
 * declares them. The stack moves only through the routes of the IR.
 */
public class LendLoansFlow(
    private val store: LendLoanStorePort,
    private val reminders: LendRemindersPort,
    private val clock: LendClockPort,
    private val onExit: suspend (LendLoansExit) -> Unit = {},
) : Replayable {
    /** An open screen with its state holder. */
    public sealed interface Screen {
        /** The screen's ID in the IR. */
        public val id: String

        /** The screen LoanList. */
        public class LoanList(public val model: LoanListModel) : Screen {
            override val id: String get() = "LoanList"
        }

        /** The screen LoanDetail. */
        public class LoanDetail(public val model: LoanDetailModel) : Screen {
            override val id: String get() = "LoanDetail"
        }

        /** The screen AddLoan. */
        public class AddLoan(public val model: AddLoanModel) : Screen {
            override val id: String get() = "AddLoan"
        }
    }

    /** One place of the stack: a screen, and whether it was presented over the screens below. */
    public class Entry(public val id: Int, public val screen: Screen, public val modal: Boolean)

    private val entries = mutableStateListOf<Entry>()
    private var opened = 0

    /** The open screens, the first at the bottom. */
    public val stack: List<Entry> get() = entries

    /** Opens the feature at its entry main. */
    public suspend fun startMain() {
        openLoanList(modal = false)
    }

    /** Opens LoanList on top of the other screens. */
    public suspend fun openLoanList(modal: Boolean) {
        val model =
            LoanListModel(
                store = store,
                reminders = reminders,
                clock = clock,
                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.LoanList(model), modal))
        model.start()
    }

    /** Opens LoanDetail on top of the other screens. */
    public suspend fun openLoanDetail(loan: Loan, modal: Boolean) {
        val model =
            LoanDetailModel(
                loan = loan,
                store = store,
                reminders = reminders,
                clock = clock,
                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.LoanDetail(model), modal))
        model.start()
    }

    /** Opens AddLoan on top of the other screens. */
    public suspend fun openAddLoan(modal: Boolean) {
        val model =
            AddLoanModel(
                store = store,
                reminders = reminders,
                clock = clock,
                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.AddLoan(model), modal))
        model.start()
    }

    /** Makes the move a screen asked for. */
    public suspend fun go(route: LendLoansRoute) {
        when (route) {
            is LendLoansRoute.OpenLoan ->
                openLoanDetail(loan = route.loan, modal = false)
            is LendLoansRoute.OpenNew ->
                openAddLoan(modal = true)
            is LendLoansRoute.BackToList -> {
                entries.removeLastOrNull()
                (entries.lastOrNull()?.screen as? Screen.LoanList)?.model?.send(LoanListEvent.Refreshed)
            }
            is LendLoansRoute.CloseNew -> {
                entries.removeLastOrNull()
                (entries.lastOrNull()?.screen as? Screen.LoanList)?.model?.send(LoanListEvent.Refreshed)
            }
            is LendLoansRoute.OpenFriends ->
                onExit(LendLoansExit.OpenFriends)
        }
    }

    /** Opens the entry [entry] when it takes no argument; false otherwise. */
    public suspend fun enter(entry: String): Boolean {
        when (entry) {
            "main" -> startMain()
            else -> return false
        }
        return true
    }

    override suspend fun testStart(screen: String, with: JsonElement): Boolean {
        when (screen) {
            "LoanList" -> openLoanList(modal = false)
            "LoanDetail" -> {
                val loan = Wire.decode<Loan>(with.at("loan")) { return false }
                openLoanDetail(loan = loan, modal = false)
            }
            "AddLoan" -> openAddLoan(modal = false)
            else -> return false
        }
        return true
    }

    override suspend fun testSend(event: String, with: JsonElement): Boolean {
        when (val top = entries.lastOrNull()?.screen) {
            is Screen.LoanList -> top.model.send(LoanListEvent.decoded(event, with) ?: return false)
            is Screen.LoanDetail -> top.model.send(LoanDetailEvent.decoded(event, with) ?: return false)
            is Screen.AddLoan -> top.model.send(AddLoanEvent.decoded(event, with) ?: return false)
            null -> return false
        }
        return true
    }

    override fun testObserved(): Map<String, JsonElement> {
        val screens = JsonArray(entries.map { JsonPrimitive(it.screen.id) })
        val observed = mutableMapOf<String, JsonElement>("stack" to screens)
        // With no screen open, the flow shows nothing: the vectors record no screen, no state and
        // empty members.
        val top =
            entries.lastOrNull()?.screen ?: return observed.apply {
                put("screen", JsonNull)
                put("state", JsonNull)
                put("fields", JsonObject(emptyMap()))
                put("derived", JsonObject(emptyMap()))
                put("visible", JsonObject(emptyMap()))
            }
        observed +=
            when (top) {
                is Screen.LoanList -> top.model.testObserved()
                is Screen.LoanDetail -> top.model.testObserved()
                is Screen.AddLoan -> top.model.testObserved()
            }
        observed["screen"] = JsonPrimitive(top.id)
        return observed
    }
}

/**
 * lend.loans on screen: the screen on top of each layer of the flow, a layer being the screens
 * from the bottom, or from one presented over the others, up to the next one presented. [start]
 * opens the flow when it has no screen.
 */
@Composable
public fun LendLoansFlowView(flow: LendLoansFlow, start: suspend (LendLoansFlow) -> Unit) {
    LaunchedEffect(flow) { if (flow.stack.isEmpty()) start(flow) }
    val stack = flow.stack
    val layers = stack.indices.filter { it == 0 || stack[it].modal }
    layers.forEachIndexed { layer, _ ->
        val top = stack[(layers.getOrNull(layer + 1) ?: stack.size) - 1]
        if (layer == 0) {
            LendLoansScreen(top)
        } else {
            val properties =
                DialogProperties(
                    dismissOnBackPress = false,
                    dismissOnClickOutside = false,
                    usePlatformDefaultWidth = false,
                )
            Dialog(onDismissRequest = {}, properties = properties) { LendLoansScreen(top) }
        }
    }
}

@Composable
private fun LendLoansScreen(entry: LendLoansFlow.Entry) {
    key(entry.id) {
        when (val screen = entry.screen) {
            is LendLoansFlow.Screen.LoanList -> LoanListView(screen.model)
            is LendLoansFlow.Screen.LoanDetail -> LoanDetailView(screen.model)
            is LendLoansFlow.Screen.AddLoan -> AddLoanView(screen.model)
        }
    }
}
