//! Desktop notifications, for what arrives on GitHub while Gitview runs.

use std::collections::HashMap;

use gitview_core::models::Notification;
#[cfg(not(windows))]
pub use message::show;
#[cfg(windows)]
pub use toast::show;

/// Tells what just arrived from what was there already, from one fetch to the next.
#[derive(Default)]
pub struct Arrivals {
	/// When the newest notification of the first fetch last changed. Nothing up to then is news,
	/// even when it's fetched later, as when those above it leave the inbox. `None` until the
	/// first fetch.
	since: Option<String>,
	/// When each notification was last changed, by its id. New activity in a thread brings back
	/// the same notification with a later time.
	seen: HashMap<String, String>,
}

impl Arrivals {
	/// The unread notifications in `fetched` that arrived or changed since the last fetch, in the
	/// same order. There are none the first time, when everything was there before Gitview looked.
	pub fn pick<'a>(&mut self, fetched: &'a [Notification]) -> Vec<&'a Notification> {
		// GitHub's times are all in UTC and of one length, so they compare as text.
		let Some(since) = &self.since else {
			self.since = Some(fetched.iter().map(|item| item.updated_at.clone()).max().unwrap_or_default());
			return Vec::new();
		};
		let mut arrived = Vec::new();
		for item in fetched.iter().filter(|item| item.updated_at > *since) {
			// Fetches can finish out of order, so an earlier time than the one seen isn't news.
			if self.seen.get(&item.id).is_some_and(|seen| *seen >= item.updated_at) {
				continue;
			}
			self.seen.insert(item.id.clone(), item.updated_at.clone());
			if item.unread {
				arrived.push(item);
			}
		}
		arrived
	}
}

#[cfg(windows)]
mod toast {
	use std::{sync::Once, thread};

	use tauri_winrt_notification::Toast;
	use windows_registry::CURRENT_USER;

	/// What Windows knows Gitview's notifications by. The installer's script has it too.
	const APP_ID: &str = "Accessware.Gitview";

	/// Shows a notification, and runs `on_click` on a thread of Windows' own if it's clicked, there
	/// or later in the notification center.
	pub fn show(title: String, body: String, on_click: impl Fn() + Send + 'static) {
		// Another process shows it, which the window shouldn't wait on.
		thread::spawn(move || {
			name_app();
			let toast = Toast::new(APP_ID).title(&title).text1(&body).on_activated(move |_| {
				on_click();
				Ok(())
			});
			if let Err(error) = toast.show() {
				tracing::warn!(%error, "couldn't show a desktop notification");
			}
		});
	}

	/// Tells Windows what to call the app the notifications are from, which for an app that isn't
	/// from the Store is only in the registry. Without it they're from the id.
	fn name_app() {
		static NAMED: Once = Once::new();
		NAMED.call_once(|| {
			let named = CURRENT_USER
				.create(format!(r"Software\Classes\AppUserModelId\{APP_ID}"))
				.and_then(|key| key.set_string("DisplayName", "Gitview"));
			if let Err(error) = named {
				tracing::warn!(%error, "couldn't name Gitview for its desktop notifications");
			}
		});
	}
}

#[cfg(not(windows))]
mod message {
	use std::cell::RefCell;

	use wxdragon::prelude::*;

	thread_local! {
		/// Kept until the next one, since dropping a notification takes it off the screen.
		static LAST: RefCell<Option<NotificationMessage>> = const { RefCell::new(None) };
	}

	/// Shows a notification, and runs `on_click` if it's clicked.
	pub fn show(title: String, body: String, on_click: impl Fn() + Send + 'static) {
		match NotificationMessage::builder().with_title(&title).with_message(&body).build() {
			Ok(message) => {
				message.on_click(move |_| on_click());
				message.show(TIMEOUT_AUTO);
				LAST.set(Some(message));
			}
			Err(error) => tracing::warn!(?error, "couldn't show a desktop notification"),
		}
	}
}

#[cfg(test)]
mod tests {
	use gitview_core::models::{Notification, NotificationRepository, NotificationSubject};

	use super::Arrivals;

	fn notification(id: &str, minute: u8, unread: bool) -> Notification {
		Notification {
			id: id.to_owned(),
			unread,
			reason: "mention".to_owned(),
			updated_at: format!("2026-12-31T12:{minute:02}:00Z"),
			subject: NotificationSubject { title: "It freezes".to_owned(), kind: "Issue".to_owned(), url: None },
			repository: NotificationRepository { full_name: "accessware/gitview".to_owned() },
		}
	}

	/// The ids of what `arrivals` picks, run together.
	fn pick(arrivals: &mut Arrivals, fetched: &[Notification]) -> String {
		arrivals.pick(fetched).into_iter().map(|item| item.id.as_str()).collect()
	}

	#[test]
	fn what_was_there_at_the_start_is_not_news() {
		let mut arrivals = Arrivals::default();
		assert_eq!(pick(&mut arrivals, &[notification("2", 2, true)]), "");
		// An older one the first fetch didn't reach.
		assert_eq!(pick(&mut arrivals, &[notification("2", 2, true), notification("1", 1, true)]), "");
	}

	#[test]
	fn each_arrival_is_news_once_and_again_when_its_thread_moves_on() {
		let mut arrivals = Arrivals::default();
		assert_eq!(pick(&mut arrivals, &[]), "");
		assert_eq!(pick(&mut arrivals, &[notification("1", 3, true)]), "1");
		assert_eq!(pick(&mut arrivals, &[notification("1", 3, true)]), "");
		assert_eq!(pick(&mut arrivals, &[notification("1", 5, true)]), "1");
		// A fetch that started earlier and finished later.
		assert_eq!(pick(&mut arrivals, &[notification("1", 3, true)]), "");
	}

	#[test]
	fn one_that_arrives_late_or_already_read_is_told_apart() {
		let mut arrivals = Arrivals::default();
		assert_eq!(pick(&mut arrivals, &[notification("1", 1, true)]), "");
		assert_eq!(pick(&mut arrivals, &[notification("3", 9, true)]), "3");
		// GitHub can deliver one after another that's newer.
		let fetched = [notification("3", 9, true), notification("2", 8, true), notification("4", 7, false)];
		assert_eq!(pick(&mut arrivals, &fetched), "2");
	}
}
