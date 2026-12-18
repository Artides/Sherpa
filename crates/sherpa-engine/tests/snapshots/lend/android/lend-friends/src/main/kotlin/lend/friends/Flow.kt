// Generated lend.friends/flow from lend.friends@0.1.0 key af82db092556 by android@1.0.0. Do not edit.
package lend.friends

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
import lend.contacts.*
import lend.domain.*
import lend.loanstore.*
import app.runtime.*

/**
 * The screens of lend.friends that are open, and the moves between them, as its navigation
 * declares them. The stack moves only through the routes of the IR.
 */
public class LendFriendsFlow(
    private val store: LendLoanStorePort,
    private val contacts: LendContactsPort,
    private val onExit: suspend (LendFriendsExit) -> Unit = {},
) : Replayable {
    /** An open screen with its state holder. */
    public sealed interface Screen {
        /** The screen's ID in the IR. */
        public val id: String

        /** The screen FriendList. */
        public class FriendList(public val model: FriendListModel) : Screen {
            override val id: String get() = "FriendList"
        }

        /** The screen AddFriend. */
        public class AddFriend(public val model: AddFriendModel) : Screen {
            override val id: String get() = "AddFriend"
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
        openFriendList(modal = false)
    }

    /** Opens FriendList on top of the other screens. */
    public suspend fun openFriendList(modal: Boolean) {
        val model =
            FriendListModel(
                store = store,
                contacts = contacts,
                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.FriendList(model), modal))
        model.start()
    }

    /** Opens AddFriend on top of the other screens. */
    public suspend fun openAddFriend(modal: Boolean) {
        val model =
            AddFriendModel(
                store = store,
                contacts = contacts,
                navigate = ::go,
            )
        opened += 1
        entries.add(Entry(opened, Screen.AddFriend(model), modal))
        model.start()
    }

    /** Makes the move a screen asked for. */
    public suspend fun go(route: LendFriendsRoute) {
        when (route) {
            is LendFriendsRoute.OpenAdd ->
                openAddFriend(modal = false)
            is LendFriendsRoute.CloseAdd -> {
                entries.removeLastOrNull()
                (entries.lastOrNull()?.screen as? Screen.FriendList)?.model?.send(FriendListEvent.Refreshed)
            }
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
            "FriendList" -> openFriendList(modal = false)
            "AddFriend" -> openAddFriend(modal = false)
            else -> return false
        }
        return true
    }

    override suspend fun testSend(event: String, with: JsonElement): Boolean {
        when (val top = entries.lastOrNull()?.screen) {
            is Screen.FriendList -> top.model.send(FriendListEvent.decoded(event, with) ?: return false)
            is Screen.AddFriend -> top.model.send(AddFriendEvent.decoded(event, with) ?: return false)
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
                is Screen.FriendList -> top.model.testObserved()
                is Screen.AddFriend -> top.model.testObserved()
            }
        observed["screen"] = JsonPrimitive(top.id)
        return observed
    }
}

/**
 * lend.friends on screen: the screen on top of each layer of the flow, a layer being the screens
 * from the bottom, or from one presented over the others, up to the next one presented. [start]
 * opens the flow when it has no screen.
 */
@Composable
public fun LendFriendsFlowView(flow: LendFriendsFlow, start: suspend (LendFriendsFlow) -> Unit) {
    LaunchedEffect(flow) { if (flow.stack.isEmpty()) start(flow) }
    val stack = flow.stack
    val layers = stack.indices.filter { it == 0 || stack[it].modal }
    layers.forEachIndexed { layer, _ ->
        val top = stack[(layers.getOrNull(layer + 1) ?: stack.size) - 1]
        if (layer == 0) {
            LendFriendsScreen(top)
        } else {
            val properties =
                DialogProperties(
                    dismissOnBackPress = false,
                    dismissOnClickOutside = false,
                    usePlatformDefaultWidth = false,
                )
            Dialog(onDismissRequest = {}, properties = properties) { LendFriendsScreen(top) }
        }
    }
}

@Composable
private fun LendFriendsScreen(entry: LendFriendsFlow.Entry) {
    key(entry.id) {
        when (val screen = entry.screen) {
            is LendFriendsFlow.Screen.FriendList -> FriendListView(screen.model)
            is LendFriendsFlow.Screen.AddFriend -> AddFriendView(screen.model)
        }
    }
}
