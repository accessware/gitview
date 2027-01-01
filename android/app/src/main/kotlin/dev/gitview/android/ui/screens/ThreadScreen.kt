package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.Comment
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.checksHtml
import dev.gitview.android.ui.checksSummary
import dev.gitview.android.ui.commentCount
import dev.gitview.android.ui.commonActions
import dev.gitview.android.ui.components.ActionRow
import dev.gitview.android.ui.components.RefreshOnChange
import dev.gitview.android.ui.components.RowAction
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.localTime
import dev.gitview.android.ui.stateActions
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import uniffi.gitview.Comment
import uniffi.gitview.Issue
import uniffi.gitview.PullRequestStatus
import uniffi.gitview.plainText

// One entry of a thread: the issue's own description, or a comment on it.
data class Post(
	// What the list says: who wrote it and when, then the whole text.
	val label: String,
	val heading: String,
	val meta: String,
	val html: String,
	// The markdown as written, for quoting in a reply.
	val markdown: String,
	val url: String,
) {
	// The text without the line saying who wrote it.
	val text: String get() = label.substringAfter('\n')

	// The markdown with each line quoted, then a blank line to start the reply on.
	fun quote(): String = markdown.lines().joinToString("") { "> $it\n" } + "\n"

	companion object {
		private fun textOf(html: String) = plainText(html).ifEmpty { "No text." }

		fun of(issue: Issue): Post {
			val kind = if (issue.pullRequest) "pull request" else "issue"
			val opened = "${issue.author} opened this $kind on ${localTime(issue.createdAt)}"
			return Post(
				"$opened:\n${textOf(issue.bodyHtml)}",
				"${issue.title} #${issue.number}",
				opened,
				issue.bodyHtml,
				issue.body,
				issue.htmlUrl,
			)
		}

		fun of(comment: Comment): Post {
			val heading = "${comment.author} commented on ${localTime(comment.createdAt)}"
			return Post("$heading:\n${textOf(comment.bodyHtml)}", heading, "", comment.bodyHtml, comment.body, comment.htmlUrl)
		}
	}
}

// What the thread's heading says: its kind, state and comments, and for a pull request whether it's
// a draft, its review, conflicts and checks, as the desktop's thread label does.
fun threadSummary(issue: Issue, status: PullRequestStatus?): String = buildString {
	append(if (issue.pullRequest) "Pull request " else "Issue ")
	append(
		if (issue.merged) {
			"merged"
		} else if (issue.open) {
			"open"
		} else {
			"closed"
		}
	)
	if (status?.draft == true) append(", draft")
	append(", ").append(commentCount(issue.comments)).append('.')
	if (status == null) return@buildString
	status.review?.let { append(' ').append(it).append('.') }
	if (status.conflicts && issue.open) append(" Has conflicts.")
	if (status.checks.isNotEmpty()) append(" Checks: ").append(checksSummary(status.checks)).append('.')
}

class ThreadViewModel(private val app: AppViewModel, private val repo: String, private val number: ULong) :
	ViewModel() {
	var issue: Issue? by mutableStateOf(null)
		private set
	var status: PullRequestStatus? by mutableStateOf(null)
		private set
	val posts = mutableStateListOf<Post>()

	// The app's revision this thread last loaded at.
	var seen = app.revision
	var loading by mutableStateOf(true)
		private set

	init {
		load()
	}

	fun load() {
		loading = true
		viewModelScope.launch {
			// Asked for side by side, as the desktop does.
			val comments = async { app.call { it.comments(repo, number) } }
			val loaded = app.call { it.issue(repo, number) }
			val status = if (loaded?.pullRequest == true) app.call { it.pullRequestStatus(repo, number) } else null
			val all = comments.await()
			loading = false
			if (loaded == null || all == null) return@launch
			issue = loaded
			this@ThreadViewModel.status = status
			posts.clear()
			posts.add(Post.of(loaded))
			all.mapTo(posts, Post::of)
		}
	}

	fun comment(body: String, done: () -> Unit) {
		viewModelScope.launch {
			val comment = app.call { it.addComment(repo, number, body) } ?: return@launch
			posts.add(Post.of(comment))
			app.say("Comment posted.")
			done()
		}
	}
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ThreadScreen(app: AppViewModel, repo: String, number: ULong) {
	val vm: ThreadViewModel = viewModel { ThreadViewModel(app, repo, number) }
	val context = LocalContext.current
	RefreshOnChange(app, { vm.seen }, { vm.seen = it }, vm::load)
	// The text of a comment being written, or null when none is.
	var draft: String? by rememberSaveable { mutableStateOf(null) }
	val issue = vm.issue
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text(issue?.let { "$repo#$number: ${it.title}" } ?: "$repo#$number", maxLines = 2) },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
				actions = {
					if (issue != null) {
						val url = issue.htmlUrl
						OverflowMenu(
							stateActions(app, repo, issue, vm::load).map { it.label to it.run } +
								checksItem(app, number, vm.status) +
								listOf(
									"Refresh" to vm::load,
									"Copy link" to {
										copyText(context, url)
										app.say("Link copied.")
									},
									"Open in browser" to { dev.gitview.android.ui.components.openInBrowser(context, url) },
								)
						)
					}
				},
			)
		},
		floatingActionButton = {
			if (issue != null) {
				// The form with icon and text parameters animates its text in a way
				// that leaves it out of the accessibility tree, so TalkBack skipped
				// the button; this form keeps the text as the button's label.
				ExtendedFloatingActionButton(onClick = { draft = "" }) {
					Icon(Icons.AutoMirrored.Filled.Comment, null)
					Spacer(Modifier.width(12.dp))
					Text("Comment")
				}
			}
		},
	) { padding ->
		Column(Modifier.padding(padding).fillMaxSize()) {
			when {
				issue != null -> {
					Text(
						"Thread. ${threadSummary(issue, vm.status)}",
						style = MaterialTheme.typography.titleMedium,
						modifier = Modifier.padding(16.dp).semantics { heading() },
					)
					LazyColumn(Modifier.fillMaxSize()) {
						items(vm.posts) { post ->
							ActionRow(
								text = post.label,
								openLabel = "show formatted",
								onOpen = { app.openRoute(Route.Page(post.heading, post.meta, post.html)) },
								actions =
									listOf(
										RowAction("Open") { app.openRoute(Route.Page(post.heading, post.meta, post.html)) },
										RowAction("Reply with quote") { draft = post.quote() },
									) + commonActions(context, app, post.text, post.url).mapIndexed { index, action ->
										// Copy takes the text alone, without the line saying who wrote it.
										if (index == 0) action.copy(label = "Copy text") else action
									},
							)
							HorizontalDivider()
						}
					}
				}
				vm.loading -> CircularProgressIndicator(Modifier.padding(16.dp).semantics { contentDescription = "Loading" })
				else -> {
					Text("Could not open this thread.", Modifier.padding(16.dp))
					TextButton(onClick = vm::load, modifier = Modifier.padding(horizontal = 16.dp)) { Text("Try again") }
				}
			}
		}
	}
	draft?.let { text ->
		CommentDialog(
			text = text,
			onChange = { draft = it },
			onPost = { vm.comment(text) { draft = null } },
			onDismiss = { draft = null },
		)
	}
}

@Composable
private fun CommentDialog(text: String, onChange: (String) -> Unit, onPost: () -> Unit, onDismiss: () -> Unit) {
	AlertDialog(
		onDismissRequest = onDismiss,
		title = { Text("Comment") },
		text = {
			OutlinedTextField(
				value = text,
				onValueChange = onChange,
				label = { Text("Comment") },
				modifier = Modifier.fillMaxWidth().heightIn(min = 160.dp),
			)
		},
		confirmButton = { TextButton(onClick = onPost, enabled = text.isNotBlank()) { Text("Post") } },
		dismissButton = { TextButton(onClick = onDismiss) { Text("Cancel") } },
	)
}

// A pull request's checks, each with its link, on a page of their own, as the desktop's Checks button
// shows them.
private fun checksItem(app: AppViewModel, number: ULong, status: PullRequestStatus?): List<Pair<String, () -> Unit>> {
	val checks = status?.checks?.takeIf { it.isNotEmpty() } ?: return emptyList()
	return listOf(
		"Checks" to { app.openRoute(Route.Page("Checks on #$number", checksSummary(checks), checksHtml(checks))) }
	)
}
