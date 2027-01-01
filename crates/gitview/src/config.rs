//! Settings kept between runs, in `gitview.toml`. A portable copy keeps them beside the
//! executable, and an installed one in the platform's usual folder for them.
//!
//! The file is read once, as Gitview starts. After that the settings are kept in memory, and each
//! change is saved as it's made.

use std::{
	collections::BTreeMap,
	io,
	path::PathBuf,
	sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

use gitview_core::models::Repository;
use homeport::{Homeport, Loaded, Store};
use logkeeper::Level;
use serde::{Deserialize, Serialize};
use toml::de;

use crate::template::Templates;

const FILE_NAME: &str = "gitview.toml";
/// When set, names the folder settings go in, whatever the install, such as to try a second
/// copy with settings of its own.
const CONFIG_DIR_VARIABLE: &str = "GITVIEW_CONFIG_DIR";
/// Startup, sign-in, the changes the user makes and every problem, without a line per request.
pub const DEFAULT_LOG_LEVEL: Level = Level::Info;

/// The one store for the settings file, since it remembers whether saving over it is safe.
static STORE: LazyLock<Store> = LazyLock::new(|| home().store(FILE_NAME));
static CURRENT: LazyLock<Mutex<Config>> = LazyLock::new(Mutex::default);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
	pub views: Views,
	pub shortcuts: Shortcuts,
	/// How much goes in the log, by logkeeper's names for its levels, such as `debug`.
	pub log_level: Option<String>,
	pub lists: Lists,
	/// The row templates the user has changed.
	pub templates: Templates,
	pub updates: Updates,
	pub notifications: Notifications,
	/// The order each view is sorted in, by the view's name and the order's.
	pub sorts: BTreeMap<String, String>,
	/// What each view shows, by the view's name and the filter's.
	pub filters: BTreeMap<String, String>,
	pub repositories: RepositoryFilters,
	/// Whether Assigned to me lists issues, pull requests, or both: `issues`, `pull_requests`,
	/// or `both`.
	pub assigned_kind: Option<String>,
}

/// What the Repositories view leaves out, whichever of its filters is chosen. GitHub can't leave
/// these out itself, so Gitview does once they arrive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RepositoryFilters {
	pub hide_forks: bool,
	pub hide_archived: bool,
}

impl RepositoryFilters {
	/// Whether `repository` stays in the list.
	#[must_use]
	pub const fn shows(self, repository: &Repository) -> bool {
		!(self.hide_forks && repository.fork || self.hide_archived && repository.archived)
	}
}

/// Where updates come from, and whether Gitview looks for one when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Updates {
	pub channel: Channel,
	pub check_on_startup: bool,
}

impl Default for Updates {
	fn default() -> Self {
		Self { channel: Channel::for_this_build(), check_on_startup: true }
	}
}

/// How Gitview tells the user what arrives while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
	/// Whether new GitHub notifications show as desktop notifications.
	pub desktop: bool,
}

impl Default for Notifications {
	fn default() -> Self {
		Self { desktop: true }
	}
}

/// Which builds the updater offers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
	/// Tagged releases, such as 0.1.0.
	Stable,
	/// The development build made from every push.
	Dev,
}

impl Channel {
	/// A development build follows development builds, and a release follows releases, until the
	/// user chooses otherwise.
	pub fn for_this_build() -> Self {
		if env!("GITVIEW_IS_DEV") == "1" { Self::Dev } else { Self::Stable }
	}
}

/// Which way lists run, as Fedra's Display options have it. A thread always reads oldest first,
/// as a conversation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lists {
	/// Every list runs oldest to newest, rather than newest first.
	pub oldest_first: bool,
}

impl Lists {
	/// Whether row `index` of `len` holds a list's oldest item, where reaching it loads more:
	/// the last row, or the first when lists run oldest first.
	#[must_use]
	pub const fn at_oldest(self, index: usize, len: usize) -> bool {
		if self.oldest_first { index == 0 } else { index + 1 == len }
	}
}

impl Config {
	/// The log level in the settings, or info when they don't name one Gitview knows.
	pub fn log_level(&self) -> Level {
		self.log_level.as_deref().and_then(|level| level.parse().ok()).unwrap_or(DEFAULT_LOG_LEVEL)
	}
}

/// The keys bound differently from Gitview's defaults, by action id, written as Gitview shows
/// them, such as `Ctrl+Alt+G`. `none` leaves an action unbound.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
	/// System-wide hotkeys, which work whatever has focus.
	pub global: BTreeMap<String, String>,
	/// Keys for what the main window's menus do.
	pub window: BTreeMap<String, String>,
}

/// Which views the main window lists, as view ids.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Views {
	/// Every view in the order chosen, shown or not.
	pub order: Vec<String>,
	pub hidden: Vec<String>,
}

/// Reads the saved settings, which Gitview does once, as it starts. When there are some that can't
/// be used, it runs on the defaults, and this returns what to tell the user.
pub fn load() -> Option<String> {
	let (config, problem) = read(&STORE);
	*lock() = config;
	problem
}

/// The settings as they are now.
pub fn current() -> Config {
	lock().clone()
}

/// Changes the settings and saves them. When they can't be saved, the change lasts until Gitview
/// closes.
pub fn change(change: impl FnOnce(&mut Config)) -> io::Result<()> {
	let mut config = lock();
	change(&mut config);
	let text = toml::to_string_pretty(&*config);
	drop(config);
	STORE.save(&text.map_err(io::Error::other)?)
}

fn lock() -> MutexGuard<'static, Config> {
	CURRENT.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read(store: &Store) -> (Config, Option<String>) {
	let problem = match store.load(|text| toml::from_str(text).map_err(|error| describe(&error, text))) {
		Loaded::Loaded(config) => return (config, None),
		Loaded::Missing => return (Config::default(), None),
		Loaded::SetAside { error, path } => format!(
			"Gitview could not read its settings, so it is using the defaults. Your old settings are now in {}.\n\n{error}",
			path.display()
		),
		Loaded::Unreadable(error) => format!(
			"Gitview could not read its settings in {}, so it is using the defaults. Until Gitview restarts, it will not save changes to the settings.\n\n{error}",
			store.path().display()
		),
	};
	(Config::default(), Some(problem))
}

/// What's wrong and on which line, without the drawing of it that `Display` adds, which reads badly
/// in speech.
fn describe(error: &de::Error, text: &str) -> String {
	let line = error.span().and_then(|span| text.get(..span.start)).map(|before| before.matches('\n').count() + 1);
	line.map_or_else(|| error.message().to_owned(), |line| format!("Line {line}: {}", error.message()))
}

/// The folder this copy of Gitview keeps its settings in, and its log beside them.
pub fn folder() -> PathBuf {
	home().config_dir()
}

/// Where this copy of Gitview keeps its settings. Linux keeps the lowercase folder name it has
/// always used there.
/// The folder this copy of Gitview's own files are in, such as the manual.
pub fn resource_dir() -> PathBuf {
	home().resource_dir()
}

/// Whether this copy was installed or keeps its settings beside it, which says how an update
/// replaces it.
pub fn install_kind() -> homeport::InstallKind {
	home().kind()
}

fn home() -> Homeport {
	let name = if cfg!(any(target_os = "windows", target_os = "macos")) { "Gitview" } else { "gitview" };
	Homeport::new(name).with_config_override(CONFIG_DIR_VARIABLE)
}

#[cfg(test)]
mod tests {
	use std::{env, fs, path::PathBuf, process};

	use homeport::Store;

	use super::{Config, FILE_NAME, Lists, read};

	/// A folder of its own for one test, removed after it.
	struct Folder(PathBuf);

	impl Folder {
		fn new(name: &str) -> Self {
			let path = env::temp_dir().join(format!("gitview-{name}-{}", process::id()));
			let _ = fs::remove_dir_all(&path);
			fs::create_dir_all(&path).unwrap();
			Self(path)
		}
	}

	impl Drop for Folder {
		fn drop(&mut self) {
			let _ = fs::remove_dir_all(&self.0);
		}
	}

	#[test]
	fn no_settings_yet_is_not_a_problem() {
		let folder = Folder::new("no-settings");
		let (_, problem) = read(&Store::new(folder.0.join(FILE_NAME)));
		assert_eq!(problem, None);
	}

	#[test]
	fn a_mistake_in_the_settings_is_reported_and_loses_nothing() {
		let folder = Folder::new("mistake");
		let path = folder.0.join(FILE_NAME);
		let written = "[lists]\noldest_first = ture\n";
		fs::write(&path, written).unwrap();
		let store = Store::new(&path);
		let (config, problem) = read(&store);
		let problem = problem.unwrap();
		assert!(!config.lists.oldest_first);
		assert!(problem.contains("Line 2: ") && problem.contains("gitview.toml.bad"), "{problem}");

		store.save(&toml::to_string_pretty(&config).unwrap()).unwrap();
		assert_eq!(fs::read_to_string(folder.0.join("gitview.toml.bad")).unwrap(), written);
		assert_eq!(read(&store).1, None);
	}

	#[test]
	fn settings_that_cannot_be_read_are_reported_and_never_replaced() {
		let folder = Folder::new("unreadable");
		let path = folder.0.join(FILE_NAME);
		// A folder can't be read as a file.
		fs::create_dir(&path).unwrap();
		let store = Store::new(&path);
		assert!(read(&store).1.unwrap().contains("will not save"));
		assert!(store.save("").is_err());
		assert!(path.is_dir());
	}

	#[test]
	fn desktop_notifications_are_on_until_turned_off() {
		let desktop = |text: &str| toml::from_str::<Config>(text).unwrap().notifications.desktop;
		assert!(Config::default().notifications.desktop);
		assert!(desktop("") && desktop("[notifications]"));
		assert!(!desktop("[notifications]\ndesktop = false"));
	}

	#[test]
	fn lists_run_newest_first_by_default() {
		assert!(!Lists::default().oldest_first);
	}

	#[test]
	fn the_oldest_row_is_last_unless_lists_run_oldest_first() {
		let newest_first = Lists::default();
		assert!(newest_first.at_oldest(9, 10) && !newest_first.at_oldest(0, 10));
		let oldest_first = Lists { oldest_first: true };
		assert!(oldest_first.at_oldest(0, 10) && !oldest_first.at_oldest(9, 10));
	}
}
