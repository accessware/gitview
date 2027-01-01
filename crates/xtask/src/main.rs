use std::{env, error::Error, process::ExitCode};

mod android;
mod release;

fn run() -> Result<(), Box<dyn Error>> {
	match env::args().nth(1).as_deref() {
		Some("release") => release::release()?,
		Some("android") => android::android()?,
		_ => print_help(),
	}
	Ok(())
}

fn main() -> ExitCode {
	// Printed here rather than returned from main, which would print it with Debug, in quotes.
	if let Err(error) = run() {
		eprintln!("Error: {error}");
		return ExitCode::FAILURE;
	}
	ExitCode::SUCCESS
}

fn print_help() {
	println!("Tasks:");
	println!("	release    Build Gitview in release mode, then package it as a zip and, on Windows, an installer");
	println!("	android    Generate Kotlin bindings and build native Android libraries");
	println!("	  --release          Build APK using gradlew assembleRelease");
	println!("	  --debug            Build APK using gradlew assembleDebug");
	println!("	  --install-release  Install release APK using gradlew installRelease");
	println!("	  --install-debug    Install debug APK using gradlew installDebug");
	println!("	  --build-aab        Build a release App Bundle (.aab) for Play Store upload");
}
