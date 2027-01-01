use std::{rc::Rc, sync::Arc};

use gitview_core::{Client, Error, models::Comment};
use wordsmith::completion::{Completer, Detail, Pool, Search, Speech, Suggestion, Trigger};
use wx_utils::{
	dialog_padding, show_error,
	tasks::{background_blocking, spawn_for},
};
use wxdragon::{event::KeyboardEvent, prelude::*};

use super::is_plain_enter_key;
use crate::ui::{live, notice};

const COMMENT_SIZE: Size = Size { width: 500, height: 200 };
/// The first send button's ID. Each one after it takes the next.
const ID_SEND: i32 = ID_HIGHEST + 300;

/// What's written in a comment window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
	/// An issue's title. `None` for a comment, which has none, and its window no field for one.
	pub title: Option<String>,
	pub body: String,
}

impl Draft {
	/// Whether there's enough to send. An issue needs only its title, which the window asks for.
	fn is_ready(&self) -> bool {
		self.title.as_ref().map_or_else(|| !self.body.trim().is_empty(), |title| !title.trim().is_empty())
	}
}

/// What a comment window asks for.
pub struct Ask {
	pub title: String,
	/// The text box's label, which says what Ctrl+Enter does.
	pub label: &'static str,
	/// The buttons that send the comment. Ctrl+Enter presses the last.
	pub sends: Vec<&'static str>,
	pub suggestion: SuggestionButton,
}

/// Whether a comment window has Insert suggestion, and what it inserts.
pub enum SuggestionButton {
	Hidden,
	/// Shown, but unavailable for the lines commented on.
	Disabled,
	Inserts(String),
}

/// `@` and a login, as GitHub mentions someone.
const MENTION: Trigger = Trigger {
	sigil: '@',
	name: "Mention",
	verb: "mentioned",
	// A login is letters, digits and hyphens.
	is_query_char: |ch| ch.is_ascii_alphanumeric() || ch == '-',
	repeats: false,
	detail: Detail::Name,
};

/// Asks for a comment on issue `number` in `repo` (`owner/name`) and posts it, then hands the
/// posted comment to `done`. `initial` starts the text off, such as a quote being replied to.
/// Typing `@` suggests `people`, those in the thread with the most recent first, and then
/// whoever GitHub finds. When posting fails, the dialog comes back with the text still in it.
pub fn post_comment<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	number: u64,
	initial: &str,
	people: Vec<String>,
	done: impl FnOnce(Comment) + 'static,
) {
	let ask = Ask {
		title: format!("Comment on #{number}"),
		label: "&Comment (Ctrl+Enter posts):",
		sends: vec!["&Post"],
		suggestion: SuggestionButton::Hidden,
	};
	let draft = Draft { title: None, body: initial.to_owned() };
	spawn_for(&parent, async move {
		let mentions = Mentions::new(Arc::clone(&client), people).await;
		let send = move |client: &Client, draft: &Draft| client.add_comment(&repo, number, &draft.body);
		if let Some(comment) =
			write_until_sent(&parent, &client, &ask, draft, &mentions, "Could Not Post Comment", send).await
		{
			done(comment);
		}
	});
}

/// Shows the window `ask` describes, starting from `draft`, and sends what's written with `send`.
/// When that fails, the error shows under `failed`, and the window comes back with everything still
/// in it. Returns what `send` does, or `None` when the user cancels.
#[expect(clippy::future_not_send, reason = "it runs on the UI thread, where the windows live")]
pub async fn write_until_sent<T: Send + 'static>(
	parent: &dyn WxWidget,
	client: &Arc<Client>,
	ask: &Ask,
	mut draft: Draft,
	mentions: &Mentions,
	failed: &str,
	send: impl Fn(&Client, &Draft) -> Result<T, Error> + Send + Sync + 'static,
) -> Option<T> {
	let send = Arc::new(send);
	loop {
		(_, draft) = show_writing_dialog(parent, ask, &draft, mentions)?;
		let (client, send, written) = (Arc::clone(client), Arc::clone(&send), draft.clone());
		match background_blocking(move || send(&client, &written)).await {
			Ok(made) => return Some(made),
			Err(error) => notice::error(parent, error, failed),
		}
	}
}

/// Who the comment box suggests after `@`.
pub struct Mentions {
	/// The logins in the thread, best first.
	people: Vec<String>,
	/// The signed-in user's login, when it's known, to leave out.
	me: Option<String>,
	client: Arc<Client>,
}

impl Mentions {
	/// Suggests `people`, best first, and then whoever GitHub finds.
	pub async fn new(client: Arc<Client>, people: Vec<String>) -> Self {
		// Asked for once, so the signed-in user is never suggested to themselves. Without it,
		// they just might be.
		let me = {
			let client = Arc::clone(&client);
			background_blocking(move || client.login()).await.ok()
		};
		Self { people, me, client }
	}

	fn is_me(me: Option<&str>, login: &str) -> bool {
		me.is_some_and(|me| me.eq_ignore_ascii_case(login))
	}

	/// The people in the thread, each once.
	fn at_hand(&self) -> Vec<Suggestion> {
		let mut pool = Pool::default();
		for login in self.people.iter().filter(|login| !Self::is_me(self.me.as_deref(), login)) {
			pool.add(Suggestion::new(login.clone(), ""));
		}
		pool.into_vec()
	}

	/// Asks GitHub for whoever else matches what's typed. A failed search finds nobody, which
	/// leaves the people in the thread.
	fn search(&self) -> Search {
		let (client, me) = (Arc::clone(&self.client), self.me.clone());
		Arc::new(move |_, query| {
			client
				.search_users(query)
				.unwrap_or_default()
				.into_iter()
				.filter(|user| !Self::is_me(me.as_deref(), &user.login))
				.map(|user| Suggestion::new(user.login, user.name.unwrap_or_default()))
				.collect()
		})
	}
}

/// Asks for a comment with `ask`, starting from `initial`. Returns the index of the send button
/// pressed and the comment text, or `None` when the user cancels or leaves it blank.
pub fn show_comment_dialog(
	parent: &dyn WxWidget,
	ask: &Ask,
	initial: &str,
	mentions: &Mentions,
) -> Option<(usize, String)> {
	let draft = Draft { title: None, body: initial.to_owned() };
	show_writing_dialog(parent, ask, &draft, mentions).map(|(button, draft)| (button, draft.body))
}

/// Asks for a comment with `ask`, or for an issue when `initial` has a title, starting from
/// `initial`. Returns the index of the send button pressed and what was written, or `None` when the
/// user cancels or leaves a comment blank. An issue can go without a description, but the window
/// stays up until it has a title.
fn show_writing_dialog(
	parent: &dyn WxWidget,
	ask: &Ask,
	initial: &Draft,
	mentions: &Mentions,
) -> Option<(usize, Draft)> {
	let dialog = Dialog::builder(parent, &ask.title).build();
	let panel = Panel::builder(&dialog).build();
	let padding = dialog_padding(&dialog);
	let title = initial.title.as_deref().map(|title| {
		let label = StaticText::builder(&panel).with_label("&Title:").build();
		(label, TextCtrl::builder(&panel).with_value(title).build())
	});
	let title_field = title.as_ref().map(|(_, field)| *field);
	let label = StaticText::builder(&panel).with_label(ask.label).build();
	let text = TextCtrl::builder(&panel)
		.with_value(&initial.body)
		.with_style(TextCtrlStyle::MultiLine)
		.with_size(COMMENT_SIZE)
		.build();
	// Shown under the text while there are suggestions. The focus stays in the text, which says
	// the one picked, so the list is only for clicking.
	let suggestions = ListBox::builder(&panel).build();
	let suggest_button = suggestion_button(panel, &ask.suggestion, text);
	let submit = move |id: i32| {
		if let Some(field) = title_field
			&& field.get_value().trim().is_empty()
		{
			show_error(&dialog, "An issue needs a title.", "Title Missing");
			field.set_focus();
			return;
		}
		dialog.end_modal(id);
	};
	let send_id = |index: usize| ID_SEND + i32::try_from(index).unwrap_or_default();
	let send_buttons: Vec<Button> = ask
		.sends
		.iter()
		.enumerate()
		.map(|(index, label)| {
			let id = send_id(index);
			let button = Button::builder(&panel).with_id(id).with_label(label).build();
			button.on_click(move |_| submit(id));
			button
		})
		.collect();
	let ctrl_enter = send_id(ask.sends.len().saturating_sub(1));
	if let Some(last) = send_buttons.last() {
		last.set_default();
	}
	let cancel_button = Button::builder(&panel).with_id(ID_CANCEL).with_label("Cancel").build();
	dialog.set_escape_id(ID_CANCEL);
	// Speaks the suggestions. Made after the other controls, so no screen reader takes it for
	// one's label.
	let live_region = live::live_region(&panel);
	for field in [Some(text), title_field].into_iter().flatten() {
		on_ctrl_enter(field, move || submit(ctrl_enter));
	}
	let speak = Rc::new(move |message: &str, _: Speech| live_region::announce(live_region, message));
	let (completer, timer) = Completer::new(
		&dialog,
		panel,
		text,
		suggestions,
		vec![(MENTION, mentions.at_hand())],
		Some(mentions.search()),
		speak,
	);
	let changed = completer.clone();
	text.on_text_changed(move |_| changed.refresh());
	// Enter, Tab and Escape never reach a text box in a dialog, so the completer sees them here
	// first, and Escape closes the suggestions before the dialog.
	dialog.bind_internal(EventType::CHAR_HOOK, move |event| {
		let key = KeyboardEvent::new(event);
		// Enter in the title goes on to the description, rather than sending an issue without one.
		let leaves_title = title_field.is_some_and(|field| field.has_focus()) && is_plain_enter_key(&key);
		if leaves_title {
			text.set_focus();
		}
		key.event.skip(!leaves_title && !completer.handle_key(&key));
	});
	let content = BoxSizer::builder(Orientation::Vertical).build();
	if let Some((title_label, field)) = &title {
		content.add(title_label, 0, SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
		content.add(field, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
	}
	content.add(&label, 0, SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
	content.add(&text, 1, SizerFlag::Expand | SizerFlag::All, padding);
	content.add(&suggestions, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, padding);
	let button_row = button_row(suggest_button, &send_buttons, cancel_button, padding);
	content.add_sizer(&button_row, 0, SizerFlag::Expand | SizerFlag::All, padding);
	panel.set_sizer(content, true);
	let frame = BoxSizer::builder(Orientation::Vertical).build();
	frame.add(&panel, 1, SizerFlag::Expand, 0);
	dialog.set_sizer_and_fit(frame, true);
	dialog.centre();
	text.set_insertion_point_end();
	let first = title_field.unwrap_or(text);
	first.set_focus();
	first.set_insertion_point_end();
	let pressed = usize::try_from(dialog.show_modal() - ID_SEND).ok().filter(|&index| index < ask.sends.len());
	let result = pressed
		.map(|index| {
			let title = title_field.map(|field| field.get_value().trim().to_owned());
			(index, Draft { title, body: text.get_value() })
		})
		.filter(|(_, draft)| draft.is_ready());
	timer.stop();
	dialog.destroy();
	result
}

/// The window's buttons: the suggestion on the left, and the ones that close it on the right.
fn button_row(suggestion: Option<Button>, sends: &[Button], cancel: Button, padding: i32) -> BoxSizer {
	let row = BoxSizer::builder(Orientation::Horizontal).build();
	if let Some(button) = &suggestion {
		row.add(button, 0, SizerFlag::empty(), 0);
	}
	row.add_stretch_spacer(1);
	for button in sends.iter().chain([&cancel]) {
		row.add(button, 0, SizerFlag::Left, padding);
	}
	row
}

/// The button that puts a suggested change in `text`, when the window has one.
fn suggestion_button(panel: Panel, suggestion: &SuggestionButton, text: TextCtrl) -> Option<Button> {
	if matches!(suggestion, SuggestionButton::Hidden) {
		return None;
	}
	let button = Button::builder(&panel).with_label("Insert su&ggestion").build();
	if let SuggestionButton::Inserts(block) = suggestion {
		let block = block.clone();
		button.on_click(move |_| insert_block(text, &block));
	} else {
		button.enable(false);
	}
	Some(button)
}

/// Runs `press` when Ctrl+Enter is pressed in `field`.
fn on_ctrl_enter(field: TextCtrl, press: impl Fn() + 'static) {
	field.on_key_down(move |event| {
		if let WindowEventData::Keyboard(ref key) = event
			&& key.control_down()
			&& key.get_key_code() == Some(WXK_RETURN)
		{
			press();
			return;
		}
		event.skip(true);
	});
}

/// Inserts `block` at the caret in `text` on lines of its own, and puts the focus back there.
fn insert_block(text: TextCtrl, block: &str) {
	let line_start = text.position_to_xy(text.get_insertion_point()).is_none_or(|(column, _)| column == 0);
	let lead = if line_start { "" } else { "\n" };
	text.write_text(&format!("{lead}{block}\n"));
	text.set_focus();
}

#[cfg(test)]
mod tests {
	use super::Draft;

	#[test]
	fn a_comment_needs_text_and_an_issue_needs_only_a_title() {
		let ready = |title: Option<&str>, body: &str| {
			Draft { title: title.map(str::to_owned), body: body.to_owned() }.is_ready()
		};
		assert!(ready(None, "Done."));
		assert!(!ready(None, " \n"));
		assert!(ready(Some("It freezes"), ""));
		assert!(!ready(Some(" "), "When I open it."));
	}
}
