package dev.gitview.android.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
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
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.gitview.android.data.AppViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gitview.GitviewException
import uniffi.gitview.Profile

class ProfileViewModel(private val app: AppViewModel) : ViewModel() {
	var loading by mutableStateOf(true)
		private set

	// Set when the sign-in was made before the app asked to edit profiles.
	var needsAccess by mutableStateOf(false)
		private set
	var loaded: Profile? by mutableStateOf(null)
		private set

	// The form, kept here so that turning the screen doesn't lose what was typed.
	var name by mutableStateOf("")
	var bio by mutableStateOf("")
	var blog by mutableStateOf("")
	var company by mutableStateOf("")
	var location by mutableStateOf("")
	var hireable by mutableStateOf(false)

	init {
		load()
	}

	fun load() {
		val client = app.client ?: return
		loading = true
		viewModelScope.launch {
			// Called here rather than through `app.call`, which can't say that the sign-in lacks access.
			try {
				val profile = withContext(Dispatchers.IO) { client.profile() }
				loaded = profile
				name = profile.name
				bio = profile.bio
				blog = profile.blog
				company = profile.company
				location = profile.location
				hireable = profile.hireable
			} catch (e: GitviewException.NeedsProfileAccess) {
				needsAccess = true
			} catch (e: GitviewException) {
				app.fail(e)
			} finally {
				loading = false
			}
		}
	}

	fun save() {
		val profile = loaded ?: return
		val edited =
			profile.copy(
				name = name.trim(),
				bio = bio.trim(),
				blog = blog.trim(),
				company = company.trim(),
				location = location.trim(),
				hireable = hireable,
			)
		app.act("Profile saved.", { it.updateProfile(edited, false) }) { app.back() }
	}
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProfileScreen(app: AppViewModel) {
	val vm: ProfileViewModel = viewModel { ProfileViewModel(app) }
	Scaffold(
		topBar = {
			TopAppBar(
				title = { Text("Edit profile") },
				navigationIcon = {
					IconButton(onClick = app::back) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Back") }
				},
				actions = {
					if (vm.loaded != null) TextButton(onClick = vm::save) { Text("Save") }
				},
			)
		},
	) { padding ->
		Column(Modifier.padding(padding).fillMaxSize()) {
			when {
				vm.needsAccess ->
					Text(
						"Your sign-in doesn't allow editing your profile. Sign out and sign in again to allow it.",
						Modifier.padding(16.dp),
					)
				vm.loaded != null ->
					Column(
						Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
						verticalArrangement = Arrangement.spacedBy(8.dp),
					) {
						OutlinedTextField(
							value = vm.name,
							onValueChange = { vm.name = it },
							label = { Text("Name") },
							singleLine = true,
							modifier = Modifier.fillMaxWidth(),
						)
						OutlinedTextField(
							value = vm.bio,
							onValueChange = { vm.bio = it },
							label = { Text("Bio") },
							modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp),
						)
						OutlinedTextField(
							value = vm.blog,
							onValueChange = { vm.blog = it },
							label = { Text("Website") },
							singleLine = true,
							modifier = Modifier.fillMaxWidth(),
						)
						OutlinedTextField(
							value = vm.company,
							onValueChange = { vm.company = it },
							label = { Text("Company") },
							singleLine = true,
							modifier = Modifier.fillMaxWidth(),
						)
						OutlinedTextField(
							value = vm.location,
							onValueChange = { vm.location = it },
							label = { Text("Location") },
							singleLine = true,
							modifier = Modifier.fillMaxWidth(),
						)
						// The whole row toggles, so TalkBack reads it as one checkbox.
						Row(
							Modifier
								.fillMaxWidth()
								.toggleable(value = vm.hireable, role = Role.Checkbox, onValueChange = { vm.hireable = it })
								.padding(vertical = 8.dp),
							verticalAlignment = Alignment.CenterVertically,
						) {
							Checkbox(checked = vm.hireable, onCheckedChange = null)
							Text("Available for hire", Modifier.padding(start = 8.dp))
						}
					}
				vm.loading ->
					CircularProgressIndicator(Modifier.padding(16.dp).semantics { contentDescription = "Loading" })
				else -> {
					Text("Could not load your profile.", Modifier.padding(16.dp))
					TextButton(onClick = vm::load, modifier = Modifier.padding(horizontal = 16.dp)) { Text("Try again") }
				}
			}
		}
	}
}
