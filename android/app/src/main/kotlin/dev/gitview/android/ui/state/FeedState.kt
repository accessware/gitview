package dev.gitview.android.ui.state

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.gitview.android.data.AppViewModel
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gitview.GitviewClient
import uniffi.gitview.GitviewException

// One of the core's feeds, which hand out a page at a time. Each feed type has its own class in the
// bindings, so a screen wraps the one it makes in this.
class Pager<T>(val next: () -> List<T>, val hasMore: () -> Boolean)

// A list GitHub hands out a page at a time, loaded as far as the user reads, as the desktop's
// feeds are. `make` starts the list afresh, as a change of filter does.
class FeedState<T>(
	private val app: AppViewModel,
	private val scope: CoroutineScope,
	private var make: (GitviewClient) -> Pager<T>,
) {
	val items = mutableStateListOf<T>()

	var loading by mutableStateOf(false)
		private set

	// Why the list couldn't load, said in place of its items.
	var failure: String? by mutableStateOf(null)
		private set

	var hasMore by mutableStateOf(true)
		private set

	var started = false
		private set

	private var pager: Pager<T>? = null
	private var job: Job? = null

	// Loads the first page, unless it already has.
	fun start() {
		if (!started) restart()
	}

	// Empties the list and fills it again, with `make` when given.
	fun restart(make: ((GitviewClient) -> Pager<T>)? = null) {
		make?.let { this.make = it }
		job?.cancel()
		started = true
		items.clear()
		failure = null
		hasMore = true
		pager = null
		loading = false
		loadMore()
	}

	// Fetches the next page, when there is one and none is on its way.
	fun loadMore() {
		val client = app.client ?: return
		if (loading || !hasMore) return
		loading = true
		// Taken now, so a restart while this page is on its way can't have it fill the new list.
		val make = make
		val current = pager
		job =
			scope.launch {
				val self = coroutineContext.job
				try {
					val (pager, page, more) =
						withContext(Dispatchers.IO) {
							val feed = current ?: make(client)
							Triple(feed, feed.next(), feed.hasMore())
						}
					this@FeedState.pager = pager
					items.addAll(page)
					hasMore = more
				} catch (e: GitviewException) {
					hasMore = false
					if (e is GitviewException.Restricted) {
						// The list says why, which needs no message on top.
						failure = describeRestriction(e.organization)
					} else {
						if (items.isEmpty()) failure = "Could not load this list."
						app.fail(e)
					}
				} finally {
					// A load a restart cancelled leaves the flag to the one that replaced it.
					if (job === self) loading = false
				}
			}
	}
}

fun describeRestriction(organization: String): String =
	"$organization only lets apps it has approved see this. An owner of $organization can approve " +
		"Gitview in its settings, under third-party access."
