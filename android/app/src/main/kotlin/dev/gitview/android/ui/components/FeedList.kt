package dev.gitview.android.ui.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import dev.gitview.android.ui.state.FeedState

// The rows of `feed` that `shows` keeps, in the order the settings say, loading more when the last
// one comes into view. A list with nothing says `emptyMessage` instead, or why it failed.
@Composable
fun <T> FeedList(
	feed: FeedState<T>,
	emptyMessage: String,
	oldestFirst: Boolean = false,
	shows: (T) -> Boolean = { true },
	row: @Composable (T) -> Unit,
) {
	LaunchedEffect(feed) { feed.start() }
	val shown = feed.items.filter(shows).let { if (oldestFirst) it.reversed() else it }
	// A section of a shared feed, such as a repository's pull requests, can come up empty on a page
	// full of the other kind, so it keeps reading while there's more.
	LaunchedEffect(shown.isEmpty(), feed.loading, feed.hasMore) {
		if (shown.isEmpty() && feed.started && !feed.loading && feed.hasMore) feed.loadMore()
	}
	when {
		shown.isEmpty() && (feed.loading || feed.hasMore) && feed.failure == null ->
			Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
				CircularProgressIndicator(Modifier.semantics { contentDescription = "Loading" })
			}
		shown.isEmpty() -> Text(feed.failure ?: emptyMessage, Modifier.fillMaxWidth().padding(16.dp))
		else ->
			LazyColumn(Modifier.fillMaxSize()) {
				itemsIndexed(shown) { index, item ->
					row(item)
					HorizontalDivider()
					// Oldest first, the end that loads more is the top.
					val atEnd = if (oldestFirst) index == 0 else index == shown.lastIndex
					if (atEnd) LaunchedEffect(shown.size) { feed.loadMore() }
				}
				if (feed.loading) {
					item {
						Box(Modifier.fillMaxWidth().padding(16.dp), contentAlignment = Alignment.Center) {
							CircularProgressIndicator(Modifier.semantics { contentDescription = "Loading more" })
						}
					}
				}
			}
	}
}
