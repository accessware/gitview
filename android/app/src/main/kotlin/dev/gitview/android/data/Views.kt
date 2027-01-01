package dev.gitview.android.data

import uniffi.gitview.KindFilter
import uniffi.gitview.RepositoryFilter
import uniffi.gitview.RepositorySort
import uniffi.gitview.SearchSort
import uniffi.gitview.StarredSort
import uniffi.gitview.StateFilter

// The lists the main screen shows as tabs, as the desktop app's views. Each id is what the
// settings call it, the same as in the desktop's gitview.toml.
enum class View(
	val id: String,
	val title: String,
	val filters: List<Filter>,
	val sorts: List<Sort>,
	val emptyMessage: String,
) {
	Notifications("notifications", "Notifications", listOf(Filter.Unread, Filter.All), emptyList(), "No notifications."),
	Repositories(
		"repositories",
		"Repositories",
		listOf(Filter.All, Filter.Owned, Filter.Public, Filter.Private),
		listOf(Sort.Updated, Sort.Pushed, Sort.Created, Sort.Name),
		"No repositories.",
	),
	Starred("starred", "Starred", emptyList(), listOf(Sort.Starred, Sort.Updated), "No starred repositories."),
	Watched("watched", "Watching", emptyList(), emptyList(), "You aren't watching any repositories."),
	Assigned(
		"assigned",
		"Assigned to me",
		listOf(Filter.Open, Filter.Closed, Filter.All),
		listOf(Sort.Updated, Sort.Opened, Sort.Comments),
		"Nothing assigned to you.",
	),
	ReviewRequested(
		"review_requested",
		"Review requested",
		listOf(Filter.Open, Filter.Closed, Filter.All),
		listOf(Sort.Updated, Sort.Opened, Sort.Comments),
		"No reviews requested from you.",
	),
	;

	val defaultFilter: Filter get() = filters.firstOrNull() ?: Filter.All
	val defaultSort: Sort get() = sorts.firstOrNull() ?: Sort.Updated

	// What the list says when it's empty, which in Assigned to me depends on the kind it lists.
	fun emptyMessageFor(kind: IssueKind): String = when {
		this == Assigned && kind == IssueKind.Issues -> "No issues assigned to you."
		this == Assigned && kind == IssueKind.PullRequests -> "No pull requests assigned to you."
		else -> emptyMessage
	}

	companion object {
		fun fromId(id: String): View? = entries.firstOrNull { it.id == id }

		// Every view in the order the user chose; views missing from it go at the end, so one
		// added in a later version turns up without being looked for.
		fun arrange(order: List<String>): List<View> = (order.mapNotNull(::fromId) + entries).distinct()
	}
}

enum class Filter(val id: String, val label: String) {
	All("all", "All"),
	Unread("unread", "Unread"),
	Open("open", "Open"),
	Closed("closed", "Closed"),
	Owned("owned", "Owned by me"),
	Public("public", "Public"),
	Private("private", "Private"),
	;

	val state: StateFilter
		get() =
			when (this) {
				Closed -> StateFilter.CLOSED
				All -> StateFilter.ALL
				else -> StateFilter.OPEN
			}

	val repositoryFilter: RepositoryFilter
		get() =
			when (this) {
				Owned -> RepositoryFilter.OWNED
				Public -> RepositoryFilter.PUBLIC
				Private -> RepositoryFilter.PRIVATE
				else -> RepositoryFilter.ALL
			}
}

enum class Sort(val id: String, val label: String) {
	Updated("updated", "Last updated"),
	Pushed("pushed", "Last pushed"),
	Created("created", "Date created"),
	Name("name", "Name"),
	Starred("starred", "Date starred"),
	Opened("opened", "Date opened"),
	Comments("comments", "Most commented"),
	;

	val repositorySort: RepositorySort
		get() =
			when (this) {
				Pushed -> RepositorySort.PUSHED
				Created -> RepositorySort.CREATED
				Name -> RepositorySort.NAME
				else -> RepositorySort.UPDATED
			}

	val starredSort: StarredSort get() = if (this == Updated) StarredSort.UPDATED else StarredSort.STARRED

	val searchSort: SearchSort
		get() =
			when (this) {
				Opened -> SearchSort.OPENED
				Comments -> SearchSort.COMMENTS
				else -> SearchSort.UPDATED
			}
}

// The kinds Assigned to me can list.
enum class IssueKind(val id: String, val label: String, val filter: KindFilter) {
	Both("both", "Both", KindFilter.BOTH),
	Issues("issues", "Issues", KindFilter.ISSUES),
	PullRequests("pull_requests", "Pull requests", KindFilter.PULL_REQUESTS),
}
