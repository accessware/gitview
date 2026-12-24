#[cfg(not(target_os = "macos"))]
use std::{cell::RefCell, collections::HashMap};
#[cfg(target_os = "macos")]
use std::{env, fs, io, path::PathBuf};

use wxdragon::sound::{Sound, SoundFlags};

static FILE_WAV: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../sounds/filewithcomment.wav"));
static LINE_WAV: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../sounds/linewithcomment.wav"));

#[cfg(not(target_os = "macos"))]
thread_local! {
	/// The sounds played so far, by name, kept for the life of the app.
	static SOUNDS: RefCell<HashMap<&'static str, Sound>> = RefCell::default();
}

/// Plays the sound for a file with an unresolved thread.
pub fn play_file_sound() {
	play_embedded(FILE_WAV, "filewithcomment.wav");
}

/// Plays the sound for a line with an unresolved thread.
pub fn play_line_sound() {
	play_embedded(LINE_WAV, "linewithcomment.wav");
}

fn play_embedded(bytes: &[u8], name: &'static str) {
	if !play(bytes, name) {
		tracing::debug!(name, "failed to play embedded sound");
	}
}

#[cfg(not(target_os = "macos"))]
fn play(bytes: &[u8], name: &'static str) -> bool {
	SOUNDS
		.with_borrow_mut(|sounds| sounds.entry(name).or_insert_with(|| Sound::from_data(bytes)).play(SoundFlags::Async))
}

/// On macOS `wxSound::Create(size, data)` is a `wxFAIL_MSG` that aborts with asserts compiled in, and `AudioServices` needs a file URL, so the bytes go to disk first.
#[cfg(target_os = "macos")]
fn play(bytes: &[u8], name: &str) -> bool {
	match cached_wav(bytes, name) {
		Ok(path) => Sound::play_file(&path.to_string_lossy(), SoundFlags::Async),
		Err(e) => {
			tracing::debug!(error = %e, name, "could not write sound to the cache directory");
			false
		}
	}
}

/// Rewritten when the length no longer matches, so a build with different sounds is not stuck with old ones.
#[cfg(target_os = "macos")]
fn cached_wav(bytes: &[u8], name: &str) -> io::Result<PathBuf> {
	let dir = env::temp_dir().join("gitview-sounds");
	fs::create_dir_all(&dir)?;
	let path = dir.join(name);
	if !fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64) {
		fs::write(&path, bytes)?;
	}
	Ok(path)
}
