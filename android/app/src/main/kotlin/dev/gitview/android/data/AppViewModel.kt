package dev.gitview.android.data

import android.app.Application
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.gitview.android.Route
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import uniffi.gitview.DeviceCode
import uniffi.gitview.GitviewClient
import uniffi.gitview.GitviewException
import uniffi.gitview.TokenPoll
import uniffi.gitview.pollToken
import uniffi.gitview.requestDeviceCode

// Where signing in with GitHub's device flow has got to.
sealed interface SignIn {
	data object Idle : SignIn

	data object Requesting : SignIn

	// The user enters `code.userCode` at `code.verificationUri`; the app goes on by itself once they do.
	data class Waiting(val code: DeviceCode) : SignIn

	data class Failed(val message: String) : SignIn
}

// What lives as long as the app: the sign-in, the settings, the screens open, and the messages
// the snackbar says.
class AppViewModel(app: Application) : AndroidViewModel(app) {
	val settings = Settings(app)
	private val tokens = TokenStore(app)

	var client: GitviewClient? by mutableStateOf(tokens.load()?.let(::GitviewClient))
		private set

	// Goes up each time something changed on GitHub that screens further back show, as a merge does,
	// so they refresh when they're shown again.
	var revision by mutableIntStateOf(0)
		private set

	fun changed() {
		revision++
	}

	var signIn: SignIn by mutableStateOf(SignIn.Idle)
		private set

	private var signInJob: Job? = null

	// What the user has starred and watches, for the Star and Watch actions on repository rows.
	val marks = Marks(viewModelScope).also { marks -> client?.let(marks::load) }
	private val checkNow = Channel<Unit>(Channel.CONFLATED)

	// The screens, the main one at the bottom. A link opened before signing in waits here.
	val backStack = mutableStateListOf<Route>(Route.Main)

	private val messageChannel = Channel<String>(Channel.BUFFERED)
	val messages = messageChannel.receiveAsFlow()

	// Signals each sign-in that completes, so the app can come back from GitHub's page.
	private val signedInChannel = Channel<Unit>(Channel.CONFLATED)
	val signedIn = signedInChannel.receiveAsFlow()

	fun say(message: String) {
		messageChannel.trySend(message)
	}

	fun openRoute(route: Route) {
		if (backStack.lastOrNull() != route) backStack.add(route)
	}

	fun back() {
		if (backStack.size > 1) backStack.removeAt(backStack.lastIndex)
	}

	// Asks GitHub for a code, then asks at the code's interval whether the user has entered it,
	// and at once whenever they come back to the app, since a phone can freeze an app in the
	// background and leave it waiting out the interval after GitHub already said yes.
	fun startSignIn() {
		if (signInJob?.isActive == true) return
		signIn = SignIn.Requesting
		signInJob =
			viewModelScope.launch {
				try {
					val code = withContext(Dispatchers.IO) { requestDeviceCode() }
					signIn = SignIn.Waiting(code)
					var interval = code.interval.toLong() * 1000
					val expires = SystemClock.elapsedRealtime() + code.expiresIn.toLong() * 1000
					while (true) {
						withTimeoutOrNull(interval) { checkNow.receive() }
						if (SystemClock.elapsedRealtime() >= expires) {
							signIn = SignIn.Failed("The sign-in code expired. Try again.")
							return@launch
						}
						when (val poll = withContext(Dispatchers.IO) { pollToken(code) }) {
							is TokenPoll.Token -> {
								finishSignIn(poll.token)
								return@launch
							}
							TokenPoll.Pending -> {}
							TokenPoll.SlowDown -> interval += SLOW_DOWN_MS
						}
					}
				} catch (e: CancellationException) {
					throw e
				} catch (e: Exception) {
					signIn = SignIn.Failed(describe(e))
				}
			}
	}

	// Asks GitHub now, rather than at the next interval, whether the user has entered the code.
	fun checkSignInNow() {
		if (signIn is SignIn.Waiting) checkNow.trySend(Unit)
	}

	private fun finishSignIn(token: String) {
		tokens.save(token)
		client = GitviewClient(token).also(marks::load)
		signIn = SignIn.Idle
		signedInChannel.trySend(Unit)
		say("Signed in.")
	}

	fun cancelSignIn() {
		signInJob?.cancel()
		signIn = SignIn.Idle
	}

	fun signOut() {
		tokens.clear()
		// Left to the cleaner rather than destroyed: calls still under way, or about to start on a
		// screen that read it, would throw IllegalStateException on a destroyed client.
		client = null
		marks.clear()
		backStack.removeRange(1, backStack.size)
	}

	// Runs `block` with the client off the main thread. A failure is said, and a sign-in GitHub no
	// longer accepts signs out. Returns null when it failed or nobody is signed in.
	suspend fun <T> call(block: (GitviewClient) -> T): T? {
		val client = client ?: return null
		return try {
			withContext(Dispatchers.IO) { block(client) }
		} catch (e: GitviewException) {
			fail(e)
			null
		}
	}

	// Does something to GitHub in the background, saying `done` when it worked, then runs `after`.
	fun act(done: String, block: (GitviewClient) -> Unit, after: () -> Unit = {}) {
		viewModelScope.launch {
			if (call(block) != null) {
				say(done)
				after()
			}
		}
	}

	// Runs `block` for as long as the app lives, as fetching something a screen then opens.
	fun launch(block: suspend () -> Unit) {
		viewModelScope.launch { block() }
	}

	fun fail(e: Exception) {
		if (e is GitviewException.Unauthorized) signOut()
		say(describe(e))
	}
}

// GitHub's device flow docs ask for this much longer between polls each time it says to slow down.
private const val SLOW_DOWN_MS = 5000L

// A failure as a sentence for the user. The bindings leave the messages empty, so they're worded here.
fun describe(e: Exception): String = when (e) {
	is GitviewException.Unauthorized -> "GitHub no longer accepts your sign-in. Sign in again."
	is GitviewException.NotFound -> "GitHub couldn't find that, or your sign-in can't see it."
	is GitviewException.Restricted ->
		"${e.organization} only lets apps it has approved see this. An owner of ${e.organization} can " +
			"approve Gitview in its settings, under third-party access."
	is GitviewException.NeedsProfileAccess -> "Your sign-in doesn't allow editing your profile."
	is GitviewException.NeedsWorkflowAccess ->
		"Your sign-in doesn't allow merging changes to workflow files. Sign out and sign in again to allow it."
	is GitviewException.Cancelled -> "Sign-in was cancelled."
	is GitviewException.CodeExpired -> "The sign-in code expired. Try again."
	is GitviewException.AccessDenied -> "Sign-in was denied on GitHub."
	is GitviewException.Other -> e.reason
	else -> e.message ?: e.toString()
}
