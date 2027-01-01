package dev.gitview.android

// The screens the app can show. They stay in memory rather than in saved state, since a page can
// carry a whole post's HTML.
sealed interface Route {
	data object Main : Route

	data class Repository(val repo: String) : Route

	data class Thread(val repo: String, val number: ULong) : Route

	// Asks how to merge a pull request, then merges it.
	data class Merge(val repo: String, val number: ULong) : Route

	data class Release(val repo: String, val id: ULong) : Route

	// Anyone's profile, repositories, stars and followers, as the desktop's Go to User shows them.
	data class User(val login: String) : Route

	// The signed-in user's profile, to edit.
	data object Profile : Route

	// A post or other text shown formatted, as the desktop shows it in a web view.
	data class Page(val title: String, val meta: String, val html: String) : Route
}

// Reads what Go to User takes as a login.
object GitHubUser {
	// The login a username, `@mention` or link to a profile names, as Go to User takes them.
	fun parse(text: String): String? {
		val trimmed = text.trim().removePrefix("@")
		if (Regex("""^[A-Za-z0-9-]+$""").matches(trimmed)) return trimmed
		return (GitHubLink.parse(trimmed) as? Route.User)?.login
	}
}

// Reads a GitHub link, or `owner/name`, as the screen it names.
object GitHubLink {
	private val login = Regex("""^[A-Za-z0-9-]+$""")

	// GitHub's own pages, which sit where a profile would.
	private val notUsers = setOf("settings", "notifications", "explore", "marketplace", "login", "pulls", "issues")
	private val ownerName = Regex("""^[A-Za-z0-9-]+/[A-Za-z0-9._-]+$""")

	fun parse(text: String): Route? {
		val trimmed = text.trim().removeSuffix("/").removeSuffix(".git")
		if (ownerName.matches(trimmed)) return Route.Repository(trimmed)
		val path =
			trimmed
				.removePrefix("https://")
				.removePrefix("http://")
				.removePrefix("www.")
				.takeIf { it.startsWith("github.com/") }
				?.removePrefix("github.com/")
				?.substringBefore('?')
				?.substringBefore('#') ?: return null
		val parts = path.split('/').filter { it.isNotEmpty() }
		if (parts.size == 1) return Route.User(parts[0]).takeIf { login.matches(parts[0]) && parts[0] !in notUsers }
		if (parts.size < 2) return null
		val repo = "${parts[0]}/${parts[1]}"
		val number = parts.getOrNull(3)?.toULongOrNull()
		return when {
			number != null && parts[2] in setOf("issues", "pull") -> Route.Thread(repo, number)
			else -> Route.Repository(repo)
		}
	}
}
