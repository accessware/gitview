package dev.gitview.android

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.lifecycle.viewmodel.navigation3.rememberViewModelStoreNavEntryDecorator
import androidx.navigation3.runtime.entryProvider
import androidx.navigation3.runtime.rememberSaveableStateHolderNavEntryDecorator
import androidx.navigation3.ui.NavDisplay
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.ui.screens.MainScreen
import dev.gitview.android.ui.screens.MergeScreen
import dev.gitview.android.ui.screens.PageScreen
import dev.gitview.android.ui.screens.ProfileScreen
import dev.gitview.android.ui.screens.ReleaseScreen
import dev.gitview.android.ui.screens.RepositoryScreen
import dev.gitview.android.ui.screens.SignInScreen
import dev.gitview.android.ui.screens.ThreadScreen
import dev.gitview.android.ui.screens.UserScreen

// The app: signing in until there's a sign-in, then the screens on the back stack. What actions did
// is said in a snackbar, which TalkBack reads out.
@Composable
fun GitviewApp(app: AppViewModel) {
	val snackbar = remember { SnackbarHostState() }
	LaunchedEffect(app) {
		app.messages.collect { message -> snackbar.showSnackbar(message) }
	}
	Box(Modifier.fillMaxSize()) {
		if (app.client == null) {
			SignInScreen(app)
		} else {
			NavDisplay(
				backStack = app.backStack,
				onBack = { app.back() },
				entryDecorators =
					listOf(rememberSaveableStateHolderNavEntryDecorator(), rememberViewModelStoreNavEntryDecorator()),
				entryProvider =
					entryProvider {
						entry<Route.Main> { MainScreen(app) }
						entry<Route.Repository> { route -> RepositoryScreen(app, route.repo) }
						entry<Route.Thread> { route -> ThreadScreen(app, route.repo, route.number) }
						entry<Route.Page> { route -> PageScreen(app, route) }
						entry<Route.User> { route -> UserScreen(app, route.login) }
						entry<Route.Profile> { ProfileScreen(app) }
						entry<Route.Release> { route -> ReleaseScreen(app, route.repo, route.id) }
						entry<Route.Merge> { route -> MergeScreen(app, route.repo, route.number) }
					},
			)
		}
		SnackbarHost(snackbar, Modifier.align(Alignment.BottomCenter).navigationBarsPadding())
	}
}
