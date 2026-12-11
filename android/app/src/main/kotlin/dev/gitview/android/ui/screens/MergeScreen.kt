package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.data.AppViewModel
import dev.gitview.android.data.describe
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gitview.GitviewException
import uniffi.gitview.MergeInfo
import uniffi.gitview.MergeMethod
import uniffi.gitview.PullRequestStatus

val MergeMethod.label: String
	get() =
		when (this) {
			MergeMethod.MERGE -> "Create a merge commit"
			MergeMethod.SQUASH -> "Squash and merge"
			MergeMethod.REBASE -> "Rebase and merge"
		}

// A rebase makes no commit of its own, so has no title, message or email to give.
val MergeMethod.makesACommit: Boolean get() = this != MergeMethod.REBASE

// Why the pull request can't be merged, or null when it can, as the desktop says.
fun whyNotMerge(status: PullRequestStatus, repo: String): String? {
	val merge = status.merge
	return when {
		!merge.open -> "This pull request isn't open any more."
		!merge.allowed -> "Merging into $repo takes write access, which you don't have."
		status.draft -> "This pull request is a draft. Mark it ready for review on GitHub before merging it."
		status.conflicts -> "This pull request has conflicts to resolve before it can merge."
		merge.methods.isEmpty() -> "$repo doesn't let pull requests merge."
		else -> null
	}
}

// The commit title GitHub would give a merge by `method`, which the form starts with.
fun defaultMergeTitle(method: MergeMethod, number: ULong, merge: MergeInfo): String = when (method) {
	MergeMethod.MERGE -> "Merge pull request #$number from ${merge.headOwner}/${merge.headBranch}"
	MergeMethod.SQUASH, MergeMethod.REBASE -> "${merge.title} (#$number)"
}

class MergeViewModel(private val app: AppViewModel, private val repo: String, private val number: ULong) :
	ViewModel() {
	var status: PullRequestStatus? by mutableStateOf(null)
		private set

	// Why it can't merge, or why its state couldn't be read.
	var problem: String? by mutableStateOf(null)
		private set
	var emails: List<String> by mutableStateOf(emptyList())
		private set
	var method: MergeMethod? by mutableStateOf(null)
		private set
	var title by mutableStateOf("")
	var message by mutableStateOf("")
	var email: String? by mutableStateOf(null)
	var deleteBranch by mutableStateOf(false)
	var merging by mutableStateOf(false)
		private set

	init {
		viewModelScope.launch {
			// Asked afresh, since it may have changed since the thread was opened. Without the addresses,
			// the merge gets GitHub's choice of email.
			val addresses = async(Dispatchers.IO) { runCatching { app.client?.verifiedEmails() }.getOrNull().orEmpty() }
			val loaded =
				try {
					app.client?.let { client ->
						withContext(Dispatchers.IO) {
							client.pullRequestStatus(repo, number)
						}
					}
				} catch (e: GitviewException) {
					problem = "Could not merge. ${describe(e)}"
					return@launch
				} ?: return@launch
			emails = addresses.await()
			email = emails.firstOrNull()
			problem = whyNotMerge(loaded, repo)
			status = loaded
			if (problem == null) choose(loaded.merge.methods.first())
		}
	}

	// A title the user hasn't changed follows the method, since each has its own default.
	fun choose(chosen: MergeMethod) {
		val merge = status?.merge ?: return
		val shown = method
		if (shown == null || title == defaultMergeTitle(shown, number, merge)) {
			title = defaultMergeTitle(chosen, number, merge)
		}
		method = chosen
	}

	fun merge(done: () -> Unit) {
		val merge = status?.merge ?: return
		val chosen = method ?: return
		val commits = chosen.makesACommit
		merging = true
		viewModelScope.launch {
			val merged =
				app.call {
					it.mergePullRequest(
						merge,
						chosen,
						title.trim().takeIf { commits && it.isNotEmpty() },
						message.trim().takeIf { commits && it.isNotEmpty() },
						email.takeIf { commits },
					)
				}
			merging = false
			if (merged == null) return@launch
			if (deleteBranch && !merge.fromFork) {
				try {
					withContext(Dispatchers.IO) {
						app.client?.deleteBranch(repo, merge.headBranch)
					}
					app.say("Merged, and deleted ${merge.headBranch}.")
				} catch (e: GitviewException) {
					app.say("The pull request merged, but its branch couldn't be deleted. ${describe(e)}")
				}
			} else {
				app.say("Merged.")
			}
			app.changed()
			done()
		}
	}
}

// Merging a pull request: how, and with what commit title, message and email, as the desktop's
// Merge Pull Request dialog asks.
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MergeScreen(app: AppViewModel, repo: String, number: ULong) {
	val vm: MergeViewModel = viewModel(key = "merge:$repo#$number") { MergeViewModel(app, repo, number) }
	val status = vm.status
	val method = vm.method
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text("Merge pull request #$number") },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp)) {
			val problem = vm.problem
			when {
				problem != null -> Text(problem)
				status == null || method == null ->
					CircularProgressIndicator(Modifier.semantics { contentDescription = "Loading" })
				else -> {
					Text(
						"Merge method",
						style = MaterialTheme.typography.titleMedium,
						modifier = Modifier.semantics { heading() },
					)
					Column(Modifier.selectableGroup()) {
						for (each in status.merge.methods) {
							Choice(each.label, each == method) { vm.choose(each) }
						}
					}
					if (method.makesACommit) {
						OutlinedTextField(
							value = vm.title,
							onValueChange = { vm.title = it },
							label = { Text("Commit title") },
							modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
						)
						OutlinedTextField(
							value = vm.message,
							onValueChange = { vm.message = it },
							label = { Text("Commit message (blank for GitHub's)") },
							modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp).padding(top = 8.dp),
						)
						// Only worth asking with more than one address to choose from.
						if (vm.emails.size > 1) {
							Text(
								"Commit email",
								style = MaterialTheme.typography.titleMedium,
								modifier = Modifier.padding(top = 16.dp).semantics { heading() },
							)
							Column(Modifier.selectableGroup()) {
								for (address in vm.emails) Choice(address, address == vm.email) { vm.email = address }
							}
						}
					} else {
						Text("A rebase keeps each commit as it is, with its own author.", Modifier.padding(top = 8.dp))
					}
					// A fork's branch isn't the repository's to delete.
					if (!status.merge.fromFork) {
						Row(
							Modifier
								.fillMaxWidth()
								.padding(top = 8.dp)
								.toggleable(vm.deleteBranch, role = Role.Checkbox) { vm.deleteBranch = it },
							verticalAlignment = Alignment.CenterVertically,
						) {
							Checkbox(checked = vm.deleteBranch, onCheckedChange = null)
							Text("Delete the branch ${status.merge.headBranch} afterwards")
						}
					}
					Row(Modifier.padding(top = 16.dp)) {
						Button(onClick = { vm.merge(app::back) }, enabled = !vm.merging) { Text("Merge") }
						TextButton(onClick = app::back) { Text("Cancel") }
					}
				}
			}
		}
	}
}

@Composable
private fun Choice(label: String, chosen: Boolean, onChoose: () -> Unit) {
	Row(
		Modifier.fillMaxWidth().selectable(chosen, role = Role.RadioButton, onClick = onChoose).padding(vertical = 4.dp),
		verticalAlignment = Alignment.CenterVertically,
	) {
		RadioButton(selected = chosen, onClick = null)
		Text(label)
	}
}
