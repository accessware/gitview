package dev.gitview.android.ui

import android.content.Context
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.components.RowAction
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.components.openInBrowser
import uniffi.gitview.CloseAs
import uniffi.gitview.Issue
import uniffi.gitview.Notification
import uniffi.gitview.Repository

// What the desktop's Actions menu offers for each kind of item, in its order, as row actions.

// Copy, Copy link and Open in browser, which every row has last.
fun commonActions(context: Context, app: AppViewModel, label: String, url: String): List<RowAction> = listOf(
	RowAction("Copy") {
		copyText(context, label)
		app.say("Copied.")
	},
	RowAction("Copy link") {
		copyText(context, url)
		app.say("Link copied.")
	},
	RowAction("Open in browser") { openInBrowser(context, url) },
)

// A repository: open it, star or unstar it and watch or unwatch it, as the user's starred and
// watched repositories say, then copy or share it.
fun repositoryActions(
	context: Context,
	app: AppViewModel,
	repository: Repository,
	label: String,
	changed: () -> Unit = {},
): List<RowAction> {
	val repo = repository.fullName
	val marks = app.marks
	return buildList {
		add(RowAction("Open") { app.openRoute(Route.Repository(repo)) })
		add(
			if (marks.isStarred(repo)) {
				RowAction("Unstar") {
					app.act("Unstarred.", { it.setStarred(repo, false) }) {
						marks.setStarred(repo, false)
						changed()
					}
				}
			} else {
				RowAction("Star") {
					app.act("Starred.", { it.setStarred(repo, true) }) {
						marks.setStarred(repo, true)
						changed()
					}
				}
			}
		)
		add(
			if (marks.isWatched(repo)) {
				RowAction("Unwatch") {
					app.act("No longer watching.", { it.setWatching(repo, false) }) {
						marks.setWatched(repo, false)
						changed()
					}
				}
			} else {
				RowAction("Watch") {
					app.act("Watching.", { it.setWatching(repo, true) }) {
						marks.setWatched(repo, true)
						changed()
					}
				}
			}
		)
		addAll(commonActions(context, app, label, repository.htmlUrl))
	}
}

// An issue or pull request in `repo`: open it, close or reopen it, and copy or share it.
fun issueActions(
	context: Context,
	app: AppViewModel,
	repo: String,
	issue: Issue,
	label: String,
	changed: () -> Unit,
): List<RowAction> {
	val number = issue.number
	return buildList {
		add(RowAction("Open") { app.openRoute(Route.Thread(repo, number)) })
		addAll(stateActions(app, repo, issue, changed))
		addAll(commonActions(context, app, label, issue.htmlUrl))
	}
}

// Closing an open issue, as completed or not planned, or a pull request without merging it; or
// reopening a closed one.
fun stateActions(app: AppViewModel, repo: String, issue: Issue, changed: () -> Unit): List<RowAction> {
	val number = issue.number
	return when {
		!issue.open && !issue.merged -> listOf(
			RowAction("Reopen") {
				app
					.act("Reopened.", { it.reopen(repo, number) }, changed)
			}
		)
		!issue.open -> emptyList()
		issue.pullRequest ->
			listOf(
				RowAction("Merge") { app.openRoute(Route.Merge(repo, number)) },
				RowAction("Close") { app.act("Closed.", { it.closePullRequest(repo, number) }, changed) },
			)
		else ->
			listOf(
				RowAction("Close as completed") {
					app.act("Closed as completed.", { it.closeIssue(repo, number, CloseAs.Completed) }, changed)
				},
				RowAction("Close as not planned") {
					app.act("Closed as not planned.", { it.closeIssue(repo, number, CloseAs.NotPlanned) }, changed)
				},
			)
	}
}

// A notification: open what it's about, close or reopen an issue or pull request it's about, mark
// it read or done or unsubscribe from its thread, then copy or share it, as the desktop offers.
fun notificationActions(
	context: Context,
	app: AppViewModel,
	notification: Notification,
	label: String,
	changed: () -> Unit,
): List<RowAction> {
	val id = notification.id
	val number = notification.number
	return buildList {
		add(RowAction("Open") { openNotification(app, notification) })
		if (number != null) {
			// A notification doesn't say whether its issue is open, so it offers closing and reopening.
			val repo = notification.repository
			if (notification.pullRequest) {
				add(RowAction("Close") { app.act("Closed.", { it.closePullRequest(repo, number) }, changed) })
			} else {
				add(
					RowAction("Close as completed") {
						app.act("Closed as completed.", { it.closeIssue(repo, number, CloseAs.Completed) }, changed)
					}
				)
				add(
					RowAction("Close as not planned") {
						app.act("Closed as not planned.", { it.closeIssue(repo, number, CloseAs.NotPlanned) }, changed)
					}
				)
			}
			add(RowAction("Reopen") { app.act("Reopened.", { it.reopen(repo, number) }, changed) })
		}
		if (notification.unread) {
			add(RowAction("Mark as read") { app.act("Marked as read.", { it.markNotificationRead(id) }, changed) })
		}
		add(RowAction("Mark as done") { app.act("Marked as done.", { it.markNotificationDone(id) }, changed) })
		add(RowAction("Unsubscribe") { app.act("Unsubscribed.", { it.unsubscribe(id) }, changed) })
		add(
			RowAction("Copy") {
				copyText(context, label)
				app.say("Copied.")
			}
		)
		add(
			RowAction("Copy link") {
				withNotificationLink(app, notification) { url ->
					copyText(context, url)
					app.say("Link copied.")
				}
			}
		)
		add(RowAction("Open in browser") { withNotificationLink(app, notification) { openInBrowser(context, it) } })
	}
}

// Opens the thread a notification is about, or for a release and the like, what it points at,
// marking it read as GitHub does.
fun openNotification(app: AppViewModel, notification: Notification) {
	val id = notification.id
	// Nothing waits on this, and a failure costs only a notification left unread.
	app.launch { app.call { it.markNotificationRead(id) } }
	val number = notification.number
	if (number != null) {
		app.openRoute(Route.Thread(notification.repository, number))
		return
	}
	val url = notification.subjectUrl
	if (url == null) {
		app.say("GitHub gives nothing to open for this notification.")
		return
	}
	app.launch {
		val subject = app.call { it.subject(url) } ?: return@launch
		val meta =
			"${notificationKind(notification.kind)} in ${notification.repository}. " +
				"${notification.reason.replace('_', ' ')}."
		app.openRoute(Route.Page(subject.heading, meta, subject.bodyHtml))
	}
}

// Hands `use` the page a notification is about. Notifications other than issues only say where
// theirs is once fetched.
private fun withNotificationLink(app: AppViewModel, notification: Notification, use: (String) -> Unit) {
	notification.htmlUrl?.let {
		use(it)
		return
	}
	val url = notification.subjectUrl
	if (url == null) {
		app.say("GitHub gives no link for this notification.")
		return
	}
	app.launch {
		val subject = app.call { it.subject(url) } ?: return@launch
		subject.htmlUrl?.let(use) ?: app.say("GitHub gives no link for this notification.")
	}
}
