package dev.gitview.android.ui

import uniffi.gitview.Commit
import uniffi.gitview.Issue
import uniffi.gitview.Notification
import uniffi.gitview.Repository
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

// Rows say what the desktop's default templates say, so a list reads the same on both.

fun repositoryLabel(repository: Repository): String = buildString {
	append(repository.fullName)
	repository.description?.trim()?.trimEnd('.')?.takeIf { it.isNotEmpty() }?.let { append(": ").append(it) }
	if (repository.`private`) append(", private")
	if (repository.fork) append(", fork")
	if (repository.archived) append(", archived")
	repository.language?.takeIf { it.isNotEmpty() }?.let { append(", ").append(it) }
	if (repository.stars > 0uL) append(", ").append(count(repository.stars, "star", "stars"))
	if (repository.forks > 0uL) append(", ").append(count(repository.forks, "fork", "forks"))
}

// What a notification is about, as a list says it, such as "Pull request".
fun notificationKind(kind: String): String = when (kind) {
	"PullRequest" -> "Pull request"
	"CheckSuite" -> "Check suite"
	"RepositoryVulnerabilityAlert" -> "Security alert"
	else -> kind
}

// Most notifications come from watching a repository, so that goes unsaid.
fun notificationLabel(notification: Notification): String = buildString {
	append(notification.repository).append(": ")
	notification.number?.let { append("#$it ") }
	append(notification.title.trimEnd('.')).append(", ").append(notificationKind(notification.kind).lowercase())
	if (notification.reason != "watching") append(", ").append(notification.reason)
}

// Checks that passed go unsaid, or every commit of a repository with CI would say so.
fun commitLabel(commit: Commit): String = buildString {
	append("${commit.summary}, by ${commit.author}, ${localTime(commit.date)}, ${commit.shortSha}")
	commit.checks?.takeIf { it != "passed" }?.let { append(", checks ").append(it) }
}

// In a repository's own screen every row shares the repository, so it goes unsaid.
fun issueLabel(issue: Issue, inRepository: Boolean): String {
	val kind = if (issue.pullRequest) "pull request" else "issue"
	val repository = if (inRepository) null else issue.repository ?: "unknown"
	return buildString {
		if (repository != null) {
			append("$repository: #${issue.number} ${issue.title}, $kind by ")
		} else {
			append("#${issue.number} ${issue.title}, by ")
		}
		append(issue.author).append(", ").append(commentCount(issue.comments))
		if (issue.ending.isNotEmpty()) append(", ").append(issue.ending)
	}
}

// "1 comment", not "1 comments".
fun commentCount(comments: ULong): String = count(comments, "comment", "comments")

fun count(number: ULong, one: String, many: String): String = "$number ${if (number == 1uL) one else many}"

// A GitHub timestamp in the phone's own time zone, such as "Sep 28, 2026 at 3:04 PM".
fun localTime(timestamp: String): String = try {
	val format = DateTimeFormatter.ofPattern("MMM d, yyyy 'at' h:mm a", Locale.getDefault())
	OffsetDateTime.parse(timestamp).atZoneSameInstant(ZoneId.systemDefault()).format(format)
} catch (_: Exception) {
	timestamp
}
