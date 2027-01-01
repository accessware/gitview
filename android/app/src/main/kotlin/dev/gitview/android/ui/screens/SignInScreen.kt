package dev.gitview.android.ui.screens

import android.content.Context
import androidx.browser.customtabs.CustomTabsClient
import androidx.browser.customtabs.CustomTabsIntent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.core.net.toUri
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.data.SignIn
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.components.openInBrowser

// Signs in with GitHub's device flow, as the desktop does: GitHub gives a code, the user enters it
// on GitHub's site, and Gitview goes on by itself once they approve it.
@Composable
fun SignInScreen(app: AppViewModel) {
	val context = LocalContext.current
	Column(
		Modifier.fillMaxSize().safeDrawingPadding().padding(24.dp),
		verticalArrangement = Arrangement.spacedBy(16.dp),
	) {
		Text(
			"Sign in to Gitview", style = MaterialTheme.typography.headlineMedium,
			modifier = Modifier.semantics {
				heading()
			}
		)
		when (val state = app.signIn) {
			SignIn.Idle, is SignIn.Failed -> {
				Text("Gitview needs your GitHub account to show your repositories, issues and pull requests.")
				if (state is SignIn.Failed) {
					Text(
						state.message,
						color = MaterialTheme.colorScheme.error,
						modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive },
					)
				}
				Button(onClick = app::startSignIn) { Text("Sign in with GitHub") }
			}
			SignIn.Requesting -> {
				CircularProgressIndicator(Modifier.semantics { contentDescription = "Asking GitHub for a code" })
			}
			is SignIn.Waiting -> {
				val code = state.code.userCode
				Text("Enter this code on GitHub, then approve Gitview. Gitview goes on by itself once you do.")
				Text(
					code,
					style = MaterialTheme.typography.displaySmall,
					// Spelled out, so TalkBack reads each character rather than guessing at a word.
					modifier =
						Modifier.semantics {
							contentDescription = "Code: " + code.toList().joinToString(" ")
							liveRegion = LiveRegionMode.Polite
						},
				)
				Button(onClick = {
					copyText(context, code)
					openSignInPage(context, state.code.verificationUri)
				}) { Text("Copy code and open GitHub") }
				OutlinedButton(onClick = app::cancelSignIn) { Text("Cancel") }
			}
		}
	}
}

// Opens GitHub's page for entering the code in a Custom Tab, which keeps Gitview in front, so it
// stays online while it waits and can close the page once GitHub says yes. Without a browser that
// offers Custom Tabs, the page opens in the browser, and the user comes back by themselves.
private fun openSignInPage(context: Context, url: String) {
	// Named outright, or Android could offer Gitview itself, which opens GitHub links.
	val browser = CustomTabsClient.getPackageName(context, null)
	if (browser == null) {
		openInBrowser(context, url)
		return
	}
	val tab = CustomTabsIntent.Builder().setShowTitle(true).build()
	tab.intent.setPackage(browser)
	tab.launchUrl(context, url.toUri())
}
