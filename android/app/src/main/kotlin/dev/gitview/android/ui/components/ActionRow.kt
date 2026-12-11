package dev.gitview.android.ui.components

import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ListItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.core.net.toUri
import dev.gitview.android.MainActivity

// The most TalkBack actions one element can have: Compose crashes the app past it. Its message
// says "more than 32", but it throws at 32 itself. Lists of actions that can be longer, such as a
// repository's branches, give their first this many, and the menu the element opens has them all.
const val MAX_ACTIONS = 31

// Something that can be done to a row: what the desktop puts in the row's context menu.
data class RowAction(val label: String, val run: () -> Unit)

// A row of a list. Tapping it opens it; everything the desktop's context menu has for it is a
// TalkBack action, and for sighted users a menu on a long press.
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun ActionRow(
	text: String,
	actions: List<RowAction>,
	modifier: Modifier = Modifier,
	openLabel: String = "open",
	onOpen: (() -> Unit)? = null,
) {
	var menuShown by remember { mutableStateOf(false) }
	Box(modifier) {
		ListItem(
			headlineContent = { Text(text) },
			modifier =
				Modifier
					.combinedClickable(
						onClickLabel = if (onOpen != null) openLabel else "show actions",
						onClick = { onOpen?.invoke() ?: run { menuShown = true } },
						onLongClickLabel = "show actions",
						onLongClick = { menuShown = true },
					).semantics {
						customActions = actions.take(MAX_ACTIONS).map { action ->
							CustomAccessibilityAction(action.label) {
								action.run()
								true
							}
						}
					},
		)
		DropdownMenu(expanded = menuShown, onDismissRequest = { menuShown = false }) {
			for (action in actions) {
				DropdownMenuItem(
					text = { Text(action.label) },
					onClick = {
						menuShown = false
						action.run()
					},
				)
			}
		}
	}
}

// Puts `text` on the clipboard. Android 13 and later say so themselves.
fun copyText(context: Context, text: String) {
	val clipboard = context.getSystemService(ClipboardManager::class.java)
	clipboard.setPrimaryClip(ClipData.newPlainText("Gitview", text))
}

// Opens `url` in the browser, never in Gitview, which also offers to open GitHub links.
fun openInBrowser(context: Context, url: String) {
	val view = Intent(Intent.ACTION_VIEW, url.toUri()).addCategory(Intent.CATEGORY_BROWSABLE)
	val chooser =
		Intent.createChooser(view, null).apply {
			putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS, arrayOf(ComponentName(context, MainActivity::class.java)))
			addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
		}
	context.startActivity(chooser)
}
