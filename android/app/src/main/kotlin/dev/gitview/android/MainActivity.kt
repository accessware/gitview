package dev.gitview.android

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.ui.Modifier
import androidx.lifecycle.lifecycleScope
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.theme.GitviewTheme
import kotlinx.coroutines.launch

class MainActivity : ComponentActivity() {
	private val app: AppViewModel by viewModels()

	override fun onCreate(savedInstanceState: Bundle?) {
		super.onCreate(savedInstanceState)
		// The bindings look for a library named after the namespace; the crate builds gitview_core.
		System.setProperty("uniffi.component.gitview.libraryOverride", "gitview_core")
		enableEdgeToEdge()
		if (savedInstanceState == null) openLink(intent)
		// Collected while the activity exists, not only while it shows, since GitHub's page is on top then.
		lifecycleScope.launch { app.signedIn.collect { comeBack() } }
		setContent {
			GitviewTheme {
				Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
					GitviewApp(app)
				}
			}
		}
	}

	// Back from GitHub's page, the sign-in is checked at once.
	override fun onResume() {
		super.onResume()
		app.checkSignInNow()
	}

	override fun onNewIntent(intent: Intent) {
		super.onNewIntent(intent)
		setIntent(intent)
		openLink(intent)
	}

	// Closes GitHub's sign-in page, which is a Custom Tab above this activity in its task, by bringing
	// this activity back to the top.
	private fun comeBack() {
		startActivity(
			Intent(this, MainActivity::class.java).addFlags(
				Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
			)
		)
	}

	// A GitHub link the app was opened with goes to the repository, thread, commit or person it names.
	private fun openLink(intent: Intent?) {
		val url = intent?.takeIf { it.action == Intent.ACTION_VIEW }?.dataString ?: return
		GitHubLink.parse(url)?.let(app::openRoute)
	}
}
