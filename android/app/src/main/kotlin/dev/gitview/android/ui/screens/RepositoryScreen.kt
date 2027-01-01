package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.commitLabel
import dev.gitview.android.ui.commitMeta
import dev.gitview.android.ui.commitPage
import dev.gitview.android.ui.commonActions
import dev.gitview.android.ui.components.ActionRow
import dev.gitview.android.ui.components.FeedList
import dev.gitview.android.ui.components.MAX_ACTIONS
import dev.gitview.android.ui.components.RefreshOnChange
import dev.gitview.android.ui.components.RowAction
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.components.openInBrowser
import dev.gitview.android.ui.issueActions
import dev.gitview.android.ui.issueLabel
import dev.gitview.android.ui.releaseLabel
import dev.gitview.android.ui.state.FeedState
import dev.gitview.android.ui.state.Pager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import uniffi.gitview.Commit
import uniffi.gitview.Issue
import uniffi.gitview.Release
import uniffi.gitview.StateFilter

// The sections of a repository, in the desktop's order. Open issues and pull requests share one
// feed and closed ones another; closed ones and releases load when first chosen.
enum class RepositorySection(val title: String, val emptyMessage: String) {
	Commits("Commits", "No commits."),
	Issues("Issues", "No open issues."),
	PullRequests("Pull requests", "No open pull requests."),
	ClosedIssues("Closed issues", "No closed issues."),
	ClosedPullRequests("Closed pull requests", "No closed pull requests."),
	Releases("Releases", "No releases."),
	;

	val closed get() = this == ClosedIssues || this == ClosedPullRequests
	val pullRequests get() = this == PullRequests || this == ClosedPullRequests
}

class RepositoryViewModel(private val app: AppViewModel, private val repo: String) : ViewModel() {
	val open = FeedState(app, viewModelScope) { client -> issues(client.issues(repo, StateFilter.OPEN)) }
	val closed = FeedState(app, viewModelScope) { client -> issues(client.issues(repo, StateFilter.CLOSED)) }
	val releases =
		FeedState(app, viewModelScope) { client ->
			val feed = client.releases(repo)
			Pager<Release>(feed::next, feed::hasMore)
		}

	// The branch the commits are from: null for the default one until the branches arrive.
	var branch: String? by mutableStateOf(null)
		private set

	// The branches, the default one first, once they've arrived.
	var branches: List<String> by mutableStateOf(emptyList())
		private set

	val commits = FeedState(app, viewModelScope, commitsOn(null))

	// The app's revision these lists last loaded at.
	var seen = app.revision

	init {
		viewModelScope.launch {
			// Both at once: the repository says which branch is the default.
			val default = async { app.call { it.repository(repo) }?.defaultBranch }
			val names = app.call { it.branches(repo) } ?: return@launch
			val first = default.await()?.takeIf { it.isNotEmpty() }
			branches = if (first == null) names else listOf(first) + (names - first)
			branch = branch ?: first
		}
	}

	fun chooseBranch(name: String) {
		if (name == branch) return
		branch = name
		commits.restart(commitsOn(name))
	}

	private fun commitsOn(branch: String?): (uniffi.gitview.GitviewClient) -> Pager<Commit> = { client ->
		val feed = client.commits(repo, branch)
		Pager(feed::next, feed::hasMore)
	}

	private fun issues(feed: uniffi.gitview.IssueFeed) = Pager<Issue>(feed::next, feed::hasMore)

	// Every list that has loaded starts over, since closing or reopening moves an item between them.
	fun refresh() {
		for (feed in listOf(open, closed)) if (feed.started) feed.restart()
		if (commits.started) commits.restart(commitsOn(branch))
		if (releases.started) releases.restart()
	}

	// Loads commit `sha` with its pull requests and checks, and shows it as a page, as the desktop does.
	fun openCommit(sha: String) {
		viewModelScope.launch {
			// Without its activity, as when an organization keeps third-party apps out, the page goes without.
			val activity = async(Dispatchers.IO) { runCatching { app.client?.let { it.commitActivity(repo, sha) } }.getOrNull() }
			val details = app.call { it.commit(repo, sha) } ?: return@launch
			val page = commitPage(details, activity.await())
			app.openRoute(Route.Page(details.commit.summary, commitMeta(details.commit), page))
		}
	}
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RepositoryScreen(app: AppViewModel, repo: String) {
	val vm: RepositoryViewModel = viewModel(key = "repository:$repo") { RepositoryViewModel(app, repo) }
	val context = LocalContext.current
	var selected by rememberSaveable { mutableIntStateOf(0) }
	val section = RepositorySection.entries[selected]
	val url = "https://github.com/$repo"
	val marks = app.marks
	RefreshOnChange(app, { vm.seen }, { vm.seen = it }, vm::refresh)
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text(repo) },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
				actions = {
					OverflowMenu(
						listOf(
							if (marks.isStarred(repo)) {
								"Unstar" to {
									app.act("Unstarred.", { it.setStarred(repo, false) }) { marks.setStarred(repo, false) }
								}
							} else {
								"Star" to { app.act("Starred.", { it.setStarred(repo, true) }) { marks.setStarred(repo, true) } }
							},
							if (marks.isWatched(repo)) {
								"Unwatch" to {
									app.act("No longer watching.", { it.setWatching(repo, false) }) {
										marks.setWatched(repo, false)
									}
								}
							} else {
								"Watch" to {
									app.act("Watching.", { it.setWatching(repo, true) }) { marks.setWatched(repo, true) }
								}
							},
							"Refresh" to vm::refresh,
							"Copy link" to {
								copyText(context, url)
								app.say("Link copied.")
							},
							"Open in browser" to { openInBrowser(context, url) },
						)
					)
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding)) {
			PrimaryScrollableTabRow(selectedTabIndex = selected) {
				RepositorySection.entries.forEachIndexed { index, each ->
					Tab(selected = index == selected, onClick = { selected = index }, text = { Text(each.title) })
				}
			}
			when (section) {
				RepositorySection.Commits -> {
					BranchPicker(vm)
					FeedList(feed = vm.commits, emptyMessage = section.emptyMessage) { commit ->
						val label = commitLabel(commit)
						val link = "$url/commit/${commit.sha}"
						ActionRow(
							text = label,
							openLabel = "view details",
							onOpen = { vm.openCommit(commit.sha) },
							actions =
								listOf(RowAction("View details") { vm.openCommit(commit.sha) }) +
									commonActions(context, app, label, link).let { common ->
										// Copy SHA comes after Copy, as on the desktop.
										listOf(common[0]) +
											RowAction("Copy SHA") {
												copyText(context, commit.sha)
												app.say("Copied.")
											} + common.drop(1)
									},
						)
					}
				}
				RepositorySection.Releases ->
					FeedList(feed = vm.releases, emptyMessage = section.emptyMessage) { release ->
						val label = releaseLabel(release)
						ActionRow(
							text = label,
							onOpen = { app.openRoute(Route.Release(repo, release.id)) },
							actions =
								listOf(RowAction("Open") { app.openRoute(Route.Release(repo, release.id)) }) +
									commonActions(context, app, label, release.htmlUrl),
						)
					}
				else ->
					FeedList(
						feed = if (section.closed) vm.closed else vm.open,
						emptyMessage = section.emptyMessage,
						shows = { it.pullRequest == section.pullRequests },
					) { issue ->
						val label = issueLabel(issue, inRepository = true)
						ActionRow(
							text = label,
							onOpen = { app.openRoute(Route.Thread(repo, issue.number)) },
							actions = issueActions(context, app, repo, issue, label, vm::refresh),
						)
					}
			}
		}
	}
}

// Which branch the commits are from, as the desktop's Branch choice. The branches are TalkBack
// actions on the button too, so one can be chosen without opening the menu.
@Composable
private fun BranchPicker(vm: RepositoryViewModel) {
	val branches = vm.branches
	if (branches.isEmpty()) return
	var shown by remember { mutableStateOf(false) }
	val choose = { name: String ->
		shown = false
		vm.chooseBranch(name)
	}
	OutlinedButton(
		onClick = { shown = true },
		modifier =
			Modifier.padding(horizontal = 16.dp, vertical = 8.dp).semantics {
				customActions =
					branches.take(MAX_ACTIONS).map { name ->
						CustomAccessibilityAction(if (name == vm.branch) "$name, chosen" else name) {
							choose(name)
							true
						}
					}
			},
	) { Text("Branch: ${vm.branch ?: branches.first()}") }
	DropdownMenu(expanded = shown, onDismissRequest = { shown = false }) {
		for (name in branches) {
			DropdownMenuItem(
				text = { Text(name) },
				leadingIcon = chosenMark(name == vm.branch),
				onClick = { choose(name) },
				modifier =
					Modifier.semantics {
						role = Role.RadioButton
						selected = name == vm.branch
					},
			)
		}
	}
}
