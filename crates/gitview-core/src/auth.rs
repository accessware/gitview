use std::{
	sync::atomic::{AtomicBool, Ordering},
	thread,
	time::{Duration, Instant},
};

use serde::Deserialize;

use crate::Error;

pub const CLIENT_ID: &str = "Ov23liiwcN8PgLP9oscM";
// `user` covers editing the profile, including its email addresses and social accounts.
// `workflow` covers merging pull requests that change GitHub Actions workflow files.
const SCOPES: &str = "repo notifications read:org user workflow";
const DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const DEVICE_GRANT_TYPE: &str = "urn:ietf:params:oauth:grant-type:device_code";

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCode {
	pub device_code: String,
	pub user_code: String,
	pub verification_uri: String,
	pub expires_in: u64,
	pub interval: u64,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TokenResponse {
	Token { access_token: String },
	Error { error: String },
}

pub fn request_device_code() -> Result<DeviceCode, Error> {
	Ok(ureq::post(DEVICE_CODE_URL)
		.header("Accept", "application/json")
		.send_form([("client_id", CLIENT_ID), ("scope", SCOPES)])?
		.body_mut()
		.read_json()?)
}

/// Whether `error` is the network failing for a moment, such as a phone dropping its connection
/// while the user is away entering the code, or GitHub's servers failing for a moment, rather
/// than GitHub refusing.
const fn is_transient(error: &ureq::Error) -> bool {
	matches!(
		error,
		ureq::Error::Io(_)
			| ureq::Error::HostNotFound
			| ureq::Error::ConnectionFailed
			| ureq::Error::Timeout(_)
			| ureq::Error::StatusCode(500..=599)
	)
}

/// What GitHub says when asked whether the user has entered the code yet.
#[derive(Debug, PartialEq, Eq)]
pub enum Poll {
	/// They have, and this is the token it signs in with.
	Token(String),
	/// Not yet, or GitHub couldn't be reached to ask.
	Pending,
	/// Not yet, and asking this often is too often: wait [`SLOW_DOWN_PENALTY`] longer each time.
	SlowDown,
}

/// How much longer to wait between polls each time GitHub answers [`Poll::SlowDown`], as GitHub's
/// device flow docs ask.
pub const SLOW_DOWN_PENALTY: Duration = Duration::from_secs(5);

/// Asks GitHub once whether the user has entered the code yet. The network failing counts as not
/// yet, so a phone that drops its connection while the user is on GitHub's site keeps waiting.
pub fn poll_token(code: &DeviceCode) -> Result<Poll, Error> {
	let response = ureq::post(ACCESS_TOKEN_URL)
		.header("Accept", "application/json")
		.send_form([
			("client_id", CLIENT_ID),
			("device_code", code.device_code.as_str()),
			("grant_type", DEVICE_GRANT_TYPE),
		])
		.and_then(|mut response| response.body_mut().read_json::<TokenResponse>());
	let response = match response {
		Ok(response) => response,
		Err(error) if is_transient(&error) => {
			tracing::debug!(%error, "couldn't reach GitHub while waiting for sign-in");
			return Ok(Poll::Pending);
		}
		Err(error) => return Err(error.into()),
	};
	match response {
		TokenResponse::Token { access_token } => Ok(Poll::Token(access_token)),
		TokenResponse::Error { error } => match error.as_str() {
			"authorization_pending" => Ok(Poll::Pending),
			"slow_down" => Ok(Poll::SlowDown),
			"expired_token" => Err(Error::CodeExpired),
			"access_denied" => Err(Error::AccessDenied),
			_ => Err(Error::Auth(error)),
		},
	}
}

/// Blocks until the user enters the code on GitHub, denies it, the code expires, or `cancel` is set.
pub fn wait_for_token(code: &DeviceCode, cancel: &AtomicBool) -> Result<String, Error> {
	let mut interval = Duration::from_secs(code.interval);
	let expires = Instant::now() + Duration::from_secs(code.expires_in);
	loop {
		thread::sleep(interval);
		if cancel.load(Ordering::Relaxed) {
			return Err(Error::Cancelled);
		}
		match poll_token(code)? {
			Poll::Token(token) => return Ok(token),
			// GitHub says when a code expires, but not while it can't be reached.
			Poll::Pending if Instant::now() >= expires => return Err(Error::CodeExpired),
			Poll::Pending => {}
			Poll::SlowDown => interval += SLOW_DOWN_PENALTY,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::SCOPES;

	#[test]
	fn signing_in_asks_to_change_workflow_files() {
		assert!(SCOPES.split(' ').any(|scope| scope == "workflow"));
	}
}
