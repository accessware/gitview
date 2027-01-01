package dev.gitview.android.ui

import uniffi.gitview.ChangedFile
import uniffi.gitview.Check
import uniffi.gitview.Commit
import uniffi.gitview.CommitActivity
import uniffi.gitview.CommitDetails
import uniffi.gitview.Release
import java.time.Duration
import java.time.OffsetDateTime
import java.util.Locale

// The pages and lines the desktop builds for commits and releases, so both apps say the same things.

fun escapeHtml(text: String): String = text
	.replace("&", "&amp;")
	.replace("<", "&lt;")
	.replace(">", "&gt;")
	.replace("\"", "&quot;")

// Plain text as a paragraph, for the bodies GitHub did not render for us.
fun paragraph(text: String): String = "<p>${escapeHtml(text).replace("\n", "<br>")}</p>"

// How many checks ended each way, the failures first, such as "1 failed, 3 passed".
fun checksSummary(checks: List<Check>): String = checks
	.groupBy { it.result }
	.toSortedMap()
	.map { (_, group) -> "${group.size} ${group.first().label}" }
	.joinToString(", ")

// Checks as a page lists them: each one's name, linking to its page when it has one, how it went, and how long it
// took once it finished.
fun checksHtml(checks: List<Check>): String = buildString {
	append("<ul>")
	for (check in checks) {
		var name = escapeHtml(check.name)
		check.url?.let { name = "<a href=\"${escapeHtml(it)}\">$name</a>" }
		var how = check.label
		val started = check.started
		val finished = check.finished
		if (started != null && finished != null) {
			duration(started, finished)?.let { how = "$how, $it" }
		}
		append("<li>$name: $how</li>")
	}
	append("</ul>")
}

// How long something took between two GitHub timestamps, such as "45 seconds" or "3 minutes", when both parse.
fun duration(started: String, finished: String): String? = try {
	val seconds = Duration.between(OffsetDateTime.parse(started), OffsetDateTime.parse(finished)).seconds
	when {
		seconds < 0 -> null
		seconds < 60 -> count(seconds.toULong(), "second", "seconds")
		else -> count(((seconds + 30) / 60).toULong(), "minute", "minutes")
	}
} catch (_: Exception) {
	null
}

// A file's size as people say it, such as "309 bytes", "12.4 KB" or "4.9 MB".
fun fileSize(bytes: ULong): String {
	if (bytes < 1024uL) return count(bytes, "byte", "bytes")
	val units = listOf("KB", "MB", "GB", "TB")
	var size = bytes.toDouble() / 1024.0
	var unit = units[0]
	for (next in units.drop(1)) {
		if (size < 1024.0) break
		size /= 1024.0
		unit = next
	}
	// Locale.ROOT so a comma-decimal locale doesn't change what the desktop would say.
	return String.format(Locale.ROOT, "%.1f %s", size, unit)
}

// The lines of a commit's Details: its SHA, who wrote it, who committed it when that was someone else, the commits it
// follows, and its signature when it has one.
fun commitDetails(commit: Commit): List<String> {
	fun person(name: String, login: String?, date: String) =
		if (login != null && login != name) "$name ($login), ${localTime(date)}" else "$name, ${localTime(date)}"
	val lines = mutableListOf(
		"SHA: ${commit.sha}",
		"Author: ${person(commit.authorName, commit.authorLogin, commit.date)}",
	)
	if (commit.committedBySomeoneElse) {
		lines += "Committer: ${person(commit.committerName, commit.committerLogin, commit.committerDate)}"
	}
	val parents = commit.parents.map { it.take(7) }
	lines += when (parents.size) {
		0 -> "No parents: the repository's first commit."
		1 -> "Parent: ${parents[0]}"
		else -> "Parents: ${parents.joinToString(", ")}. A merge commit."
	}
	val reason = commit.verificationReason
	when {
		commit.verified == true -> lines += "Signature: verified"
		commit.verified == false && reason != null && reason != "unsigned" ->
			lines += "Signature: not verified, ${reason.replace('_', ' ')}"
	}
	return lines
}

// How one file changed, such as "Modified src/main.rs: 3 additions, 1 deletion".
fun fileLine(file: ChangedFile): String {
	val previous = file.previousFilename
	val what = when {
		file.status == "renamed" && previous != null -> "Renamed $previous to ${file.filename}"
		file.status == "added" -> "Added ${file.filename}"
		file.status == "removed" -> "Deleted ${file.filename}"
		file.status == "modified" -> "Modified ${file.filename}"
		file.status == "copied" -> "Copied ${file.filename}"
		else -> "Changed ${file.filename}"
	}
	return "$what: ${count(file.additions, "addition", "additions")}, ${count(file.deletions, "deletion", "deletions")}"
}

// The page under a commit's heading: the rest of its message, then what it changed, file by file.
fun commitPage(details: CommitDetails, activity: CommitActivity?): String = buildString {
	val description = details.commit.description
	if (description.isNotEmpty()) append(paragraph(description))
	append("<h2>Details</h2><ul>")
	for (line in commitDetails(details.commit)) append("<li>${escapeHtml(line)}</li>")
	val checks = activity?.checks.orEmpty()
	for (pull in activity?.pullRequests.orEmpty()) {
		append("<li>Pull request: <a href=\"${escapeHtml(pull.url)}\">#${pull.number} ${escapeHtml(pull.title)}</a>, ")
		append("${pull.state}</li>")
	}
	if (checks.isNotEmpty()) append("<li>Checks: ${checksSummary(checks)}</li>")
	append("</ul>")
	if (checks.isNotEmpty()) append("<h2>Checks</h2>").append(checksHtml(checks))
	append("<h2>Changes</h2><p>")
	append("${count(details.files.size.toULong(), "file changed", "files changed")}, ")
	append("${count(details.additions, "addition", "additions")} and ")
	append("${count(details.deletions, "deletion", "deletions")}.</p><ul>")
	for (file in details.files) append("<li>${escapeHtml(fileLine(file))}</li>")
	append("</ul>")
}

// What sits under a commit's heading, as the desktop's open_commit builds it.
fun commitMeta(commit: Commit): String = "${commit.authorName} committed on ${localTime(commit.date)}"

// A release as the Releases section lists it: its title, its tag when the title differs, whether it's a pre-release or
// a draft, when it was published, and how many files it has.
fun releaseLabel(release: Release): String = buildString {
	append(release.title)
	if (release.title != release.tagName) append(", tag ").append(release.tagName)
	if (release.prerelease) append(", pre-release")
	if (release.draft) append(", draft")
	release.publishedAt?.let { append(", ").append(localTime(it)) }
	append(", ").append(count(release.assets.size.toULong(), "asset", "assets"))
}

// A file a release offers: what the list says about it, the name it's saved under, and where it comes from.
data class Download(val label: String, val fileName: String, val url: String)

// The release's own files, then its source code as GitHub archives it.
fun downloads(repo: String, release: Release): List<Download> {
	val files = release.assets.map { asset ->
		Download(
			"${asset.name}, ${fileSize(asset.size)}, ${count(asset.downloadCount, "download", "downloads")}",
			asset.name,
			asset.url,
		)
	}
	// Named as GitHub names them, from the repository and the tag.
	val stem = "${repo.substringAfter('/')}-${release.tagName.replace('/', '-')}"
	val sources = listOf(
		Triple("Source code (zip)", release.zipballUrl, "zip"),
		Triple("Source code (tar.gz)", release.tarballUrl, "tar.gz"),
	).mapNotNull { (label, url, extension) -> url?.let { Download(label, "$stem.$extension", it) } }
	return files + sources
}
