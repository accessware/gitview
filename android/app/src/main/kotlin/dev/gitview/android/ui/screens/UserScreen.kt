package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.PrimaryScrollableTabRow
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.commonActions
import dev.gitview.android.ui.components.ActionRow
import dev.gitview.android.ui.components.FeedList
import dev.gitview.android.ui.components.RowAction
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.components.openInBrowser
import dev.gitview.android.ui.localTime
import dev.gitview.android.ui.repositoryActions
import dev.gitview.android.ui.repositoryLabel
import dev.gitview.android.ui.state.FeedState
import dev.gitview.android.ui.state.Pager
import kotlinx.coroutines.launch
import uniffi.gitview.Person
import uniffi.gitview.Repository
import uniffi.gitview.UserProfile

// The sections of a user, as the desktop's user dialog lists them. An organization has no starred
// repositories and follows nobody.
enum class UserSection(val title: String) {
	Profile("Profile"),
	Repositories("Repositories"),
	Starred("Starred"),
	Followers("Followers"),
	Following("Following"),
}

class UserViewModel(private val app: AppViewModel, private val login: String) : ViewModel() {
	var profile: UserProfile? by mutableStateOf(null)
		private set
	var loading by mutableStateOf(true)
		private set

	// The feeds only start once their tab is shown, which is after the profile has loaded, so the
	// followers feed can ask whether this is an organization.
	val repositories = FeedState(app, viewModelScope) { client -> repos(client.userRepositories(login)) }
	val starred = FeedState(app, viewModelScope) { client -> repos(client.userStarred(login)) }
	val followers =
		FeedState(app, viewModelScope) { client ->
			val feed = client.followers(login, profile?.organization ?: false)
			Pager<Person>(feed::next, feed::hasMore)
		}
	val following =
		FeedState(app, viewModelScope) { client ->
			val feed = client.following(login)
			Pager<Person>(feed::next, feed::hasMore)
		}

	init {
		load()
	}

	private fun repos(feed: uniffi.gitview.RepositoryFeed) = Pager<Repository>(feed::next, feed::hasMore)

	fun load() {
		loading = true
		viewModelScope.launch {
			val loaded = app.call { it.user(login) }
			loading = false
			if (loaded != null) profile = loaded
		}
	}

	// The profile loads again and each list that was opened starts over.
	fun refresh() {
		load()
		for (feed in listOf(repositories, starred, followers, following)) {
			if (feed.started) feed.restart()
		}
	}
}

// The lines of the profile tab as "Label: value", leaving out what the user hasn't filled in.
private fun profileLines(user: UserProfile): List<Pair<String, String>> = buildList {
	fun add(label: String, value: String?) {
		if (!value.isNullOrBlank()) add(label to value)
	}
	add("Name", user.name)
	add("Bio", user.bio)
	add("Company", user.company)
	add("Location", user.location)
	add("Website", user.blog)
	add("Followers", user.followers.toString())
	add("Following", user.following.toString())
	add("Public repositories", user.publicRepos.toString())
	add("Joined", localTime(user.createdAt).takeIf { user.createdAt.isNotEmpty() })
}

// A website as a link, which people often write without the scheme.
private fun websiteUrl(blog: String): String = if (blog.contains("://")) blog else "https://$blog"

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun UserScreen(app: AppViewModel, login: String) {
	val vm: UserViewModel = viewModel(key = "user:$login") { UserViewModel(app, login) }
	val context = LocalContext.current
	var selected by rememberSaveable { mutableIntStateOf(0) }
	val user = vm.profile
	val sections =
		if (user?.organization == true) {
			listOf(UserSection.Profile, UserSection.Repositories, UserSection.Followers)
		} else {
			UserSection.entries
		}
	val section = sections[selected.coerceIn(0, sections.lastIndex)]
	val url = user?.htmlUrl ?: "https://github.com/$login"
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text(user?.name?.takeIf { it.isNotBlank() }?.let { "$login ($it)" } ?: login, maxLines = 2) },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
				actions = {
					OverflowMenu(
						listOf(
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
		Column(Modifier.padding(padding).fillMaxSize()) {
			if (user == null) {
				if (vm.loading) {
					CircularProgressIndicator(Modifier.padding(16.dp).semantics { contentDescription = "Loading" })
				} else {
					Text("Could not load this profile.", Modifier.padding(16.dp))
					TextButton(onClick = vm::load, modifier = Modifier.padding(horizontal = 16.dp)) { Text("Try again") }
				}
				return@Column
			}
			PrimaryScrollableTabRow(selectedTabIndex = sections.indexOf(section)) {
				sections.forEachIndexed { index, each ->
					Tab(selected = each == section, onClick = { selected = index }, text = { Text(each.title) })
				}
			}
			when (section) {
				UserSection.Profile -> LazyColumn(Modifier.fillMaxSize()) {
					items(profileLines(user)) { (label, value) ->
						val line = "$label: $value"
						val copy = RowAction("Copy") {
							copyText(context, line)
							app.say("Copied.")
						}
						if (label == "Website") {
							val site = websiteUrl(value)
							ActionRow(
								text = line,
								openLabel = "open website",
								onOpen = { openInBrowser(context, site) },
								actions = listOf(RowAction("Open website") { openInBrowser(context, site) }, copy),
							)
						} else {
							ActionRow(text = line, actions = listOf(copy))
						}
						HorizontalDivider()
					}
				}
				UserSection.Repositories -> RepositoryList(app, vm.repositories, "No repositories.")
				UserSection.Starred -> RepositoryList(app, vm.starred, "No starred repositories.")
				UserSection.Followers -> PersonList(app, vm.followers, "No followers.")
				UserSection.Following -> PersonList(app, vm.following, "Not following anyone.")
			}
		}
	}
}

@Composable
private fun RepositoryList(app: AppViewModel, feed: FeedState<Repository>, emptyMessage: String) {
	val context = LocalContext.current
	FeedList(feed = feed, emptyMessage = emptyMessage) { repository ->
		val label = repositoryLabel(repository)
		ActionRow(
			text = label,
			onOpen = { app.openRoute(Route.Repository(repository.fullName)) },
			actions = repositoryActions(context, app, repository, label),
		)
	}
}

@Composable
private fun PersonList(app: AppViewModel, feed: FeedState<Person>, emptyMessage: String) {
	val context = LocalContext.current
	FeedList(feed = feed, emptyMessage = emptyMessage) { person ->
		val label = person.login + if (person.organization) ", organization" else ""
		ActionRow(
			text = label,
			onOpen = { app.openRoute(Route.User(person.login)) },
			actions =
				listOf(RowAction("Open") { app.openRoute(Route.User(person.login)) }) +
					commonActions(context, app, label, "https://github.com/${person.login}"),
		)
	}
}
