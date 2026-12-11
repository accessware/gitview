package dev.gitview.android.data

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gitview.GitviewClient
import uniffi.gitview.RepositoryFeed

// Which repositories the user has starred and watches, so every repository row can offer Star or
// Unstar and Watch or Unwatch, the way the desktop decides from its Starred and Watching lists.
// Both are read in full in the background once signed in, and kept up to date as the user toggles.
class Marks(private val scope: CoroutineScope) {
	var starred: Set<String> by mutableStateOf(emptySet())
		private set

	var watched: Set<String> by mutableStateOf(emptySet())
		private set

	fun isStarred(repo: String) = repo.lowercase() in starred

	fun isWatched(repo: String) = repo.lowercase() in watched

	// The load under way, cancelled when signing out so it can't fill in the last account's marks.
	private var job: Job? = null

	fun load(client: GitviewClient) {
		job?.cancel()
		job = scope.launch {
			starred = readAll(client.starred(uniffi.gitview.StarredSort.STARRED)) ?: starred
			watched = readAll(client.watched()) ?: watched
		}
	}

	fun clear() {
		job?.cancel()
		job = null
		starred = emptySet()
		watched = emptySet()
	}

	fun setStarred(repo: String, value: Boolean) {
		starred = if (value) starred + repo.lowercase() else starred - repo.lowercase()
	}

	fun setWatched(repo: String, value: Boolean) {
		watched = if (value) watched + repo.lowercase() else watched - repo.lowercase()
	}

	// Every repository's name in `feed`, as far as MAX_PAGES go, or null when it can't be read.
	private suspend fun readAll(feed: RepositoryFeed): Set<String>? = withContext(Dispatchers.IO) {
		try {
			val names = mutableSetOf<String>()
			var pages = 0
			while (feed.hasMore() && pages++ < MAX_PAGES) {
				feed.next().mapTo(names) { it.fullName.lowercase() }
			}
			names
		} catch (_: Exception) {
			null
		}
	}

	private companion object {
		// A hundred to a page.
		const val MAX_PAGES = 30
	}
}
