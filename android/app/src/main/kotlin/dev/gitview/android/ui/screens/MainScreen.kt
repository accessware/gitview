package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Sort
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.FilterList
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.GitHubLink
import dev.gitview.android.GitHubUser
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.data.Filter
import dev.gitview.android.data.IssueKind
import dev.gitview.android.data.View
import dev.gitview.android.ui.components.ActionRow
import dev.gitview.android.ui.components.FeedList
import dev.gitview.android.ui.components.MAX_ACTIONS
import dev.gitview.android.ui.components.RefreshOnChange
import dev.gitview.android.ui.issueActions
import dev.gitview.android.ui.issueLabel
import dev.gitview.android.ui.notificationActions
import dev.gitview.android.ui.notificationLabel
import dev.gitview.android.ui.openNotification
import dev.gitview.android.ui.repositoryActions
import dev.gitview.android.ui.repositoryLabel
import dev.gitview.android.ui.state.FeedState
import dev.gitview.android.ui.state.Pager
import kotlinx.coroutines.launch
import uniffi.gitview.GitviewClient
import uniffi.gitview.Issue
import uniffi.gitview.Notification
import uniffi.gitview.Repository

// An item of one of the main screen's views.
sealed interface MainItem {
	data class Note(val notification: Notification) : MainItem

	data class Repo(val repository: Repository) : MainItem

	data class Thread(val issue: Issue) : MainItem
}

// Each view's list, made the first time its tab is shown, as the filter and sort say.
class MainViewModel(private val app: AppViewModel) : ViewModel() {
	private val feeds = mutableMapOf<View, FeedState<MainItem>>()

	fun feed(view: View): FeedState<MainItem> = feeds.getOrPut(view) { FeedState(app, viewModelScope, maker(view)) }

	// Starts `view` over, as after a change of its filter or sort.
	fun restart(view: View) {
		feeds[view]?.restart(maker(view))
	}

	// The app's revision these lists last loaded at.
	var seen = app.revision

	// Every list that has loaded starts over.
	fun refreshAll() {
		for (feed in feeds.values) if (feed.started) feed.restart()
	}

	private fun maker(view: View): (GitviewClient) -> Pager<MainItem> {
		val settings = app.settings
		val filter = settings.filter(view)
		val sort = settings.sort(view)
		return { client ->
			when (view) {
				View.Notifications -> {
					val feed = client.notifications(filter == Filter.All)
					Pager({ feed.next().map(MainItem::Note) }, feed::hasMore)
				}
				View.Repositories -> repositories(client.repositories(filter.repositoryFilter, sort.repositorySort))
				View.Starred -> repositories(client.starred(sort.starredSort))
				View.Watched -> repositories(client.watched())
				View.Assigned -> issues(client.assigned(filter.state, settings.assignedKind.filter, sort.searchSort))
				View.ReviewRequested -> issues(client.reviewRequests(filter.state, sort.searchSort))
			}
		}
	}

	private fun repositories(feed: uniffi.gitview.RepositoryFeed): Pager<MainItem> =
		Pager({ feed.next().map(MainItem::Repo) }, feed::hasMore)

	private fun issues(feed: uniffi.gitview.IssueFeed): Pager<MainItem> =
		Pager({ feed.next().map(MainItem::Thread) }, feed::hasMore)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MainScreen(app: AppViewModel) {
	val vm: MainViewModel = viewModel { MainViewModel(app) }
	val settings = app.settings
	val views = settings.shownViews
	var selectedId by rememberSaveable { mutableStateOf(views.first().id) }
	val view = views.firstOrNull { it.id == selectedId } ?: views.first()
	var goTo: GoTo? by remember { mutableStateOf(null) }
	RefreshOnChange(app, { vm.seen }, { vm.seen = it }, vm::refreshAll)
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text("Gitview") },
				actions = {
					MenuButton(Icons.Default.FilterList, "Filter", filterEntries(app, vm, view))
					MenuButton(Icons.AutoMirrored.Filled.Sort, "Sort", sortEntries(app, vm, view))
					IconButton(onClick = { vm.feed(view).restart() }) { Icon(Icons.Default.Refresh, "Refresh") }
					OverflowMenu(
						listOf(
							"Go to repository" to { goTo = GoTo.Repository },
							"Go to user" to { goTo = GoTo.User },
							"Edit profile" to { app.openRoute(Route.Profile) },
							"Sign out" to app::signOut,
						)
					)
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding)) {
			PrimaryScrollableTabRow(selectedTabIndex = views.indexOf(view)) {
				for (tab in views) {
					Tab(
						selected = tab == view,
						onClick = { selectedId = tab.id },
						text = { Text(tab.title) },
						// Shift+Up and Shift+Down move a view on the desktop; here they're TalkBack actions.
						modifier =
							Modifier.semantics {
								customActions =
									listOf(
										CustomAccessibilityAction("Move left") {
											settings.moveView(tab, -1)
											true
										},
										CustomAccessibilityAction("Move right") {
											settings.moveView(tab, 1)
											true
										},
									)
							},
					)
				}
			}
			ViewList(app, vm, view)
		}
	}
	when (goTo) {
		GoTo.Repository -> GoToRepositoryDialog(app, onDismiss = { goTo = null })
		GoTo.User -> GoToUserDialog(app, onDismiss = { goTo = null })
		null -> {}
	}
}

private enum class GoTo { Repository, User }

@Composable
private fun ViewList(app: AppViewModel, vm: MainViewModel, view: View) {
	val context = LocalContext.current
	val settings = app.settings
	val feed = vm.feed(view)
	val refresh = { feed.restart() }
	FeedList(
		feed = feed,
		emptyMessage = view.emptyMessageFor(settings.assignedKind),
		shows = { item ->
			val repository = (item as? MainItem.Repo)?.repository
			view != View.Repositories ||
				repository == null ||
				!(settings.hideForks && repository.fork || settings.hideArchived && repository.archived)
		},
	) { item ->
		when (item) {
			is MainItem.Note -> {
				val label = notificationLabel(item.notification)
				ActionRow(
					text = label,
					onOpen = { openNotification(app, item.notification) },
					actions = notificationActions(context, app, item.notification, label, refresh),
				)
			}
			is MainItem.Repo -> {
				val label = repositoryLabel(item.repository)
				ActionRow(
					text = label,
					onOpen = { app.openRoute(Route.Repository(item.repository.fullName)) },
					actions =
						repositoryActions(context, app, item.repository, label) {
							// Starring or watching changes what those two views list.
							vm.restart(View.Starred)
							vm.restart(View.Watched)
						},
				)
			}
			is MainItem.Thread -> {
				val label = issueLabel(item.issue, inRepository = false)
				val repo = item.issue.repository ?: return@FeedList
				ActionRow(
					text = label,
					onOpen = { app.openRoute(Route.Thread(repo, item.issue.number)) },
					actions = issueActions(context, app, repo, item.issue, label, refresh),
				)
			}
		}
	}
}

// An entry of a menu button: something to do, or a choice that's chosen or not, or a divider.
sealed interface MenuEntry {
	data class Item(val label: String, val chosen: Boolean? = null, val run: () -> Unit) : MenuEntry

	data object Divider : MenuEntry
}

// What the view shows, as the desktop's Filter menu.
private fun filterEntries(app: AppViewModel, vm: MainViewModel, view: View): List<MenuEntry> {
	val settings = app.settings
	if (view.filters.isEmpty()) return emptyList()
	return buildList {
		for (filter in view.filters) {
			add(
				MenuEntry.Item(filter.label, settings.filter(view) == filter) {
					settings.setFilter(view, filter)
					vm.restart(view)
				}
			)
		}
		if (view == View.Assigned) {
			add(MenuEntry.Divider)
			for (kind in IssueKind.entries) {
				add(
					MenuEntry.Item(kind.label, settings.assignedKind == kind) {
						settings.updateAssignedKind(kind)
						vm.restart(view)
					}
				)
			}
		}
		if (view == View.Repositories) {
			add(MenuEntry.Divider)
			add(MenuEntry.Item("Hide forks", settings.hideForks) { settings.updateHideForks(!settings.hideForks) })
			add(
				MenuEntry.Item("Hide archived", settings.hideArchived) {
					settings.updateHideArchived(!settings.hideArchived)
				}
			)
		}
	}
}

// The order of the view, as the desktop's Sort menu.
private fun sortEntries(app: AppViewModel, vm: MainViewModel, view: View): List<MenuEntry> = view.sorts.map { sort ->
	MenuEntry.Item(sort.label, app.settings.sort(view) == sort) {
		app.settings.setSort(view, sort)
		vm.restart(view)
	}
}

// A button showing a menu of `entries`, which are TalkBack actions on the button too, as in
// Paperback, so they can be reached without opening the menu. Nothing shows without entries.
@Composable
fun MenuButton(icon: ImageVector, description: String, entries: List<MenuEntry>) {
	if (entries.isEmpty()) return
	var shown by remember { mutableStateOf(false) }
	val items = entries.filterIsInstance<MenuEntry.Item>()
	IconButton(
		onClick = { shown = true },
		modifier =
			Modifier.semantics {
				onClick(label = "show all options in a menu") {
					shown = true
					true
				}
				customActions =
					items.take(MAX_ACTIONS).map { item ->
						CustomAccessibilityAction(choiceLabel(item)) {
							item.run()
							true
						}
					}
			},
	) { Icon(icon, description) }
	DropdownMenu(expanded = shown, onDismissRequest = { shown = false }) {
		for (entry in entries) {
			when (entry) {
				MenuEntry.Divider -> HorizontalDivider()
				is MenuEntry.Item ->
					DropdownMenuItem(
						text = { Text(entry.label) },
						onClick = {
							shown = false
							entry.run()
						},
						leadingIcon = chosenMark(entry.chosen),
						// A choice reads as selected or not, so its text doesn't say "chosen" too.
						modifier =
							if (entry.chosen != null) {
								Modifier.semantics {
									role = Role.RadioButton
									selected = entry.chosen
								}
							} else {
								Modifier
							},
					)
			}
		}
	}
}

// A TalkBack action has no selected state, so its label says which choice is chosen.
private fun choiceLabel(item: MenuEntry.Item) = if (item.chosen == true) "${item.label}, chosen" else item.label

// A tick shown by the chosen entry of a menu of choices, for those who see the menu; screen readers
// hear the entry as selected instead. Choices not chosen leave the tick's room empty, so they line up.
fun chosenMark(chosen: Boolean?): (@Composable () -> Unit)? {
	if (chosen == null) return null
	return {
		if (chosen) Icon(Icons.Filled.Check, null) else Spacer(Modifier.size(24.dp))
	}
}

// The More options button.
@Composable
fun OverflowMenu(items: List<Pair<String, () -> Unit>>) {
	MenuButton(Icons.Default.MoreVert, "More options", items.map { (label, run) -> MenuEntry.Item(label, run = run) })
}

// Opens a repository by `owner/name`, a link to anything in it, or only a name for one of the
// user's own, as the desktop's Go to Repository does.
@Composable
private fun GoToRepositoryDialog(app: AppViewModel, onDismiss: () -> Unit) {
	val scope = rememberCoroutineScope()
	GoToDialog("Go to repository", "Repository, owner/name, or link", onDismiss) { typed ->
		scope.launch {
			val route =
				GitHubLink.parse(typed)?.takeIf { it is Route.Repository || it is Route.Thread }
					?: typed.takeIf { it.isNotEmpty() && '/' !in it }?.let { name ->
						app.call { it.login() }?.let { login -> Route.Repository("$login/$name") }
					}
			if (route == null) {
				app.say("Type owner/name, or a link to the repository.")
			} else {
				onDismiss()
				app.openRoute(route)
			}
		}
	}
}

// Opens anyone by username, @mention, or link to their profile, as the desktop's Go to User does.
@Composable
private fun GoToUserDialog(app: AppViewModel, onDismiss: () -> Unit) {
	GoToDialog("Go to user", "Username, @mention, or link", onDismiss) { typed ->
		val login = GitHubUser.parse(typed)
		if (login == null) {
			app.say("Type a username, or a link to their profile.")
		} else {
			onDismiss()
			app.openRoute(Route.User(login))
		}
	}
}

@Composable
private fun GoToDialog(title: String, label: String, onDismiss: () -> Unit, go: (String) -> Unit) {
	var text by rememberSaveable { mutableStateOf("") }
	AlertDialog(
		onDismissRequest = onDismiss,
		title = { Text(title) },
		text = {
			OutlinedTextField(value = text, onValueChange = { text = it }, label = { Text(label) }, singleLine = true)
		},
		confirmButton = { TextButton(onClick = { go(text.trim()) }) { Text("Go") } },
		dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
	)
}
