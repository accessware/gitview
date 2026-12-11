package dev.gitview.android.ui.screens

import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.Route
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.data.describe
import dev.gitview.android.ui.Download
import dev.gitview.android.ui.components.ActionRow
import dev.gitview.android.ui.components.RowAction
import dev.gitview.android.ui.components.copyText
import dev.gitview.android.ui.components.openInBrowser
import dev.gitview.android.ui.count
import dev.gitview.android.ui.downloads
import dev.gitview.android.ui.localTime
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gitview.DownloadProgress
import uniffi.gitview.GitviewException
import uniffi.gitview.Release
import java.io.File

// How far a download has got: the share done, or null while its size isn't known.
data class Downloading(val name: String, val fraction: Float?)

class ReleaseViewModel(private val app: AppViewModel, private val repo: String, private val id: ULong) : ViewModel() {
	var release: Release? by mutableStateOf(null)
		private set
	var loading by mutableStateOf(true)
		private set
	var downloading: Downloading? by mutableStateOf(null)
		private set

	// Set to stop the download under way, which the next progress report does.
	@Volatile private var stopping = false

	init {
		load()
	}

	fun load() {
		loading = true
		viewModelScope.launch {
			release = app.call { it.release(repo, id) } ?: release
			loading = false
		}
	}

	fun stop() {
		stopping = true
	}

	// Downloads `file` to a file of the app's own first, since the core writes to a path, then copies
	// it to where the user chose to save it.
	// Leaving the screen stops the download, rather than letting it run on unseen.
	override fun onCleared() {
		stopping = true
	}

	fun download(activity: Context, file: Download, to: Uri) {
		val client = app.client ?: return
		// The application's, since this outlives the activity across a rotation.
		val context = activity.applicationContext
		stopping = false
		downloading = Downloading(file.fileName, null)
		viewModelScope.launch {
			val temporary = File(context.cacheDir, "download-${System.nanoTime()}")
			val finished =
				try {
					withContext(Dispatchers.IO) {
						val done =
							client.download(
								file.url,
								temporary.path,
								object : DownloadProgress {
									override fun progress(downloaded: ULong, total: ULong?): Boolean {
										val fraction = total?.takeIf { it > 0u }?.let { downloaded.toFloat() / it.toFloat() }
										downloading = Downloading(file.fileName, fraction)
										return !stopping
									}
								},
							)
						if (done) {
							context.contentResolver.openOutputStream(to)?.use { out ->
								temporary.inputStream().use { it.copyTo(out) }
							} ?: error("Couldn't write to the chosen file.")
						}
						done
					}
				} catch (e: CancellationException) {
					throw e
				} catch (e: GitviewException) {
					app.say("Could not download ${file.fileName}. ${describe(e)}")
					null
				} catch (e: Exception) {
					app.say("Could not save ${file.fileName}. ${e.message.orEmpty()}")
					null
				} finally {
					temporary.delete()
				}
			downloading = null
			when (finished) {
				true -> app.say("Downloaded ${file.fileName}.")
				false -> app.say("Download cancelled.")
				null -> {}
			}
			// A cancelled or failed download leaves the empty file the picker made, which goes.
			if (finished != true) {
				runCatching { android.provider.DocumentsContract.deleteDocument(context.contentResolver, to) }
			}
		}
	}
}

// A release's files to download, its source code included, and its notes, as the desktop's release
// dialog offers them.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ReleaseScreen(app: AppViewModel, repo: String, id: ULong) {
	val vm: ReleaseViewModel = viewModel(key = "release:$repo:$id") { ReleaseViewModel(app, repo, id) }
	val context = LocalContext.current
	val release = vm.release
	// The file the save picker is choosing a place for.
	var saving: Download? by remember { mutableStateOf(null) }
	val picker =
		rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
			val file = saving
			saving = null
			if (uri != null && file != null) vm.download(context, file, uri)
		}
	val save = { file: Download ->
		if (vm.downloading != null) {
			app.say("Wait for the download under way, or cancel it.")
		} else {
			saving = file
			picker.launch(file.fileName)
		}
	}
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text(release?.let { "$repo: ${it.title}" } ?: repo, maxLines = 2) },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
				actions = {
					if (release != null) {
						OverflowMenu(
							listOf(
								"Release notes" to { openNotes(app, release) },
								"Copy link" to {
									copyText(context, release.htmlUrl)
									app.say("Link copied.")
								},
								"Open in browser" to { openInBrowser(context, release.htmlUrl) },
							)
						)
					}
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding).fillMaxSize()) {
			vm.downloading?.let { DownloadProgressRow(it, vm::stop) }
			when {
				release != null -> {
					val files = downloads(repo, release)
					Text(
						"Files. ${count(files.size.toULong(), "file", "files")} to download.",
						style = MaterialTheme.typography.titleMedium,
						modifier = Modifier.padding(16.dp).semantics { heading() },
					)
					LazyColumn(Modifier.fillMaxSize()) {
						items(files) { file ->
							ActionRow(
								text = file.label,
								openLabel = "download",
								onOpen = { save(file) },
								actions =
									listOf(
										RowAction("Download") { save(file) },
										RowAction("Release notes") { openNotes(app, release) },
									),
							)
							HorizontalDivider()
						}
					}
				}
				vm.loading -> CircularProgressIndicator(Modifier.padding(16.dp).semantics { contentDescription = "Loading" })
				else -> {
					Text("Could not open this release.", Modifier.padding(16.dp))
					TextButton(onClick = vm::load, modifier = Modifier.padding(horizontal = 16.dp)) { Text("Try again") }
				}
			}
		}
	}
}

@Composable
private fun DownloadProgressRow(downloading: Downloading, onCancel: () -> Unit) {
	Row(Modifier.fillMaxWidth().padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
		Column(Modifier.weight(1f)) {
			Text("Downloading ${downloading.name}")
			val fraction = downloading.fraction
			if (fraction == null) {
				LinearProgressIndicator(Modifier.fillMaxWidth())
			} else {
				LinearProgressIndicator(progress = { fraction }, modifier = Modifier.fillMaxWidth())
			}
		}
		TextButton(onClick = onCancel) { Text("Cancel") }
	}
}

private fun openNotes(app: AppViewModel, release: Release) {
	val meta =
		listOfNotNull(release.tagName, release.publishedAt?.let { "published ${localTime(it)}" }).joinToString(", ")
	app.openRoute(Route.Page(release.title, meta, release.bodyHtml.ifEmpty { "<p>No release notes.</p>" }))
}
