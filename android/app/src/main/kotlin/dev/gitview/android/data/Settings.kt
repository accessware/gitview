package dev.gitview.android.data

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.edit

// What the user chose, kept between runs. Each setting is Compose state, so screens follow a change
// as soon as it's made.
class Settings(context: Context) {
	private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)

	var viewOrder: List<View> by mutableStateOf(View.arrange(prefs.getString(VIEW_ORDER, "")!!.split(',')))
		private set

	var hiddenViews: Set<View> by mutableStateOf(
		prefs.getStringSet(HIDDEN_VIEWS, emptySet())!!.mapNotNull(View::fromId).toSet()
	)
		private set

	// Reverses the lists, apart from threads and a user's followers and following.
	var oldestFirst: Boolean by mutableStateOf(prefs.getBoolean(OLDEST_FIRST, false))
		private set

	var hideForks: Boolean by mutableStateOf(prefs.getBoolean(HIDE_FORKS, false))
		private set

	var hideArchived: Boolean by mutableStateOf(prefs.getBoolean(HIDE_ARCHIVED, false))
		private set

	var assignedKind: IssueKind by mutableStateOf(
		IssueKind.entries.firstOrNull { it.id == prefs.getString(ASSIGNED_KIND, null) } ?: IssueKind.Both
	)
		private set

	private val filters = mutableStateOf(View.entries.associateWith(::savedFilter))
	private val sorts = mutableStateOf(View.entries.associateWith(::savedSort))

	val shownViews: List<View> get() = viewOrder.filterNot { it in hiddenViews }

	fun filter(view: View): Filter = filters.value.getValue(view)

	fun sort(view: View): Sort = sorts.value.getValue(view)

	fun setFilter(view: View, filter: Filter) {
		filters.value += view to filter
		prefs.edit { putString(FILTER + view.id, filter.id) }
	}

	fun setSort(view: View, sort: Sort) {
		sorts.value += view to sort
		prefs.edit { putString(SORT + view.id, sort.id) }
	}

	// Moves `view` by `by` places among all the views, as Shift+Up and Shift+Down do on the desktop.
	fun moveView(view: View, by: Int) {
		val order = viewOrder.toMutableList()
		val from = order.indexOf(view)
		val to = (from + by).coerceIn(0, order.lastIndex)
		if (from == to) return
		order.add(to, order.removeAt(from))
		viewOrder = order
		prefs.edit { putString(VIEW_ORDER, order.joinToString(",") { it.id }) }
	}

	fun setShown(view: View, shown: Boolean) {
		hiddenViews = if (shown) hiddenViews - view else hiddenViews + view
		prefs.edit { putStringSet(HIDDEN_VIEWS, hiddenViews.map { it.id }.toSet()) }
	}

	fun updateOldestFirst(value: Boolean) {
		oldestFirst = value
		prefs.edit { putBoolean(OLDEST_FIRST, value) }
	}

	fun updateHideForks(value: Boolean) {
		hideForks = value
		prefs.edit { putBoolean(HIDE_FORKS, value) }
	}

	fun updateHideArchived(value: Boolean) {
		hideArchived = value
		prefs.edit { putBoolean(HIDE_ARCHIVED, value) }
	}

	fun updateAssignedKind(kind: IssueKind) {
		assignedKind = kind
		prefs.edit { putString(ASSIGNED_KIND, kind.id) }
	}

	// The saved choice, or the view's default when it names none the view offers.
	private fun savedFilter(view: View): Filter =
		view.filters.firstOrNull { it.id == prefs.getString(FILTER + view.id, null) } ?: view.defaultFilter

	private fun savedSort(view: View): Sort =
		view.sorts.firstOrNull { it.id == prefs.getString(SORT + view.id, null) } ?: view.defaultSort

	private companion object {
		const val VIEW_ORDER = "view_order"
		const val HIDDEN_VIEWS = "hidden_views"
		const val OLDEST_FIRST = "oldest_first"
		const val HIDE_FORKS = "hide_forks"
		const val HIDE_ARCHIVED = "hide_archived"
		const val ASSIGNED_KIND = "assigned_kind"
		const val FILTER = "filter."
		const val SORT = "sort."
	}
}
