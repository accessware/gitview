package dev.gitview.android.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import dev.gitview.android.data.AppViewModel

// Runs `refresh` when the screen is shown after something changed on GitHub since it last loaded, as
// when a merge from it returns to it. `seen` and `see` keep the revision it last loaded at.
@Composable
fun RefreshOnChange(app: AppViewModel, seen: () -> Int, see: (Int) -> Unit, refresh: () -> Unit) {
	val revision = app.revision
	LaunchedEffect(revision) {
		if (seen() != revision) {
			see(revision)
			refresh()
		}
	}
}
