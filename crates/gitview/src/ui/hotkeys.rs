//! System-wide hotkeys, which work whatever has focus. Only Windows has them.

use std::cell::RefCell;

use key_chord::KeyChord;
use patchboard::Error;

use super::keymap;
use crate::config::Shortcuts;

/// What a system-wide hotkey can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalAction {
	ShowHide,
}

impl GlobalAction {
	pub const ALL: [Self; 1] = [Self::ShowHide];

	/// What the settings file calls it.
	pub const fn id(self) -> &'static str {
		match self {
			Self::ShowHide => "show_hide",
		}
	}

	/// What the Keyboard Shortcuts dialog calls it.
	pub const fn name(self) -> &'static str {
		match self {
			Self::ShowHide => "Show or hide Gitview",
		}
	}

	/// Fedra's own is Ctrl+Alt+F, so Gitview's sits beside it.
	pub fn default_chord(self) -> KeyChord {
		match self {
			Self::ShowHide => KeyChord::new("G").ctrl().alt(),
		}
	}

	/// The key `shortcuts` binds this to, or the default when the user hasn't changed it.
	pub fn chord(self, shortcuts: &Shortcuts) -> Option<KeyChord> {
		shortcuts.global.get(self.id()).map_or_else(|| Some(self.default_chord()), |chord| keymap::saved_chord(chord))
	}
}

/// The hotkeys registered now, if any.
#[derive(Default)]
pub struct Hotkeys(RefCell<Option<patchboard::Hotkeys<GlobalAction>>>);

impl Hotkeys {
	/// Registers every bound global action, replacing whatever was registered before, and runs
	/// `on_hotkey` on the hotkey thread when one is pressed. Returns the keys that couldn't be
	/// registered, and why, so the user can be told rather than left with one that does nothing.
	pub fn register(
		&self,
		shortcuts: &Shortcuts,
		on_hotkey: impl Fn(GlobalAction) + Send + 'static,
	) -> Vec<(KeyChord, Error)> {
		// A key this process still holds can't be registered a second time.
		self.release();
		let hotkeys = patchboard::Hotkeys::new(move |&action| on_hotkey(action));
		let mut failed = Vec::new();
		for action in GlobalAction::ALL {
			let Some(chord) = action.chord(shortcuts) else {
				continue;
			};
			// Held down, Show or hide would otherwise go back and forth.
			match hotkeys.register_without_repeat(chord, action) {
				Ok(()) => tracing::info!(action = action.id(), key = %chord, "hotkey registered"),
				// No key would work on this platform, so there's nothing for the user to change.
				Err(Error::Unsupported) => {}
				Err(error) => failed.push((chord, error)),
			}
		}
		self.0.replace(Some(hotkeys));
		failed
	}

	/// Gives the hotkeys back to the system, such as when Gitview closes.
	pub fn release(&self) {
		self.0.replace(None);
	}
}

#[cfg(test)]
mod tests {
	use super::GlobalAction;
	use crate::config::Shortcuts;

	#[test]
	fn a_changed_key_replaces_the_default_and_none_unbinds_it() {
		let mut shortcuts = Shortcuts::default();
		let chord = |shortcuts: &Shortcuts| GlobalAction::ShowHide.chord(shortcuts).map(|chord| chord.to_string());
		assert_eq!(chord(&shortcuts).as_deref(), Some("Ctrl+Alt+G"));
		shortcuts.global.insert("show_hide".to_owned(), "Ctrl+Shift+F12".to_owned());
		assert_eq!(chord(&shortcuts).as_deref(), Some("Ctrl+Shift+F12"));
		shortcuts.global.insert("show_hide".to_owned(), "none".to_owned());
		assert_eq!(chord(&shortcuts), None);
	}
}
