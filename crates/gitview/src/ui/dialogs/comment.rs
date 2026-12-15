use std::{rc::Rc, sync::Arc};

use gitview_core::{Client, models::Comment};
use wordsmith::completion::{Completer, Detail, Pool, Search, Speech, Suggestion, Trigger};
use wx_utils::{
	dialog_padding,
	tasks::{background_blocking, spawn_for},
};
use wxdragon::{event::KeyboardEvent, prelude::*};

use crate::ui::{live, notice};

const COMMENT_SIZE: Size = Size { width: 500, height: 200 };
/// The first send button's ID. Each one after it takes the next.
const ID_SEND: i32 = ID_HIGHEST + 300;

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
	let mut text = initial.to_owned();
	spawn_for(&parent, async move {
		let mentions = Mentions::new(Arc::clone(&client), people).await;
		while let Some((_, body)) = show_comment_dialog(&parent, &ask, &text, &mentions) {
			let (client, repo, posted) = (Arc::clone(&client), repo.clone(), body.clone());
			match background_blocking(move || client.add_comment(&repo, number, &posted)).await {
				Ok(comment) => {
					done(comment);
					return;
				}
				Err(error) => {
					notice::error(&parent, error, "Could Not Post Comment");
					text = body;
				}
			}
		}
	});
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
	let dialog = Dialog::builder(parent, &ask.title).build();
	let panel = Panel::builder(&dialog).build();
	let padding = dialog_padding(&dialog);
	let label = StaticText::builder(&panel).with_label(ask.label).build();
	let text = TextCtrl::builder(&panel)
		.with_value(initial)
		.with_style(TextCtrlStyle::MultiLine)
		.with_size(COMMENT_SIZE)
		.build();
	// Shown under the text while there are suggestions. The focus stays in the text, which says
	// the one picked, so the list is only for clicking.
	let suggestions = ListBox::builder(&panel).build();
	let suggest_button = (!matches!(ask.suggestion, SuggestionButton::Hidden)).then(|| {
		let button = Button::builder(&panel).with_label("Insert su&ggestion").build();
		if let SuggestionButton::Inserts(block) = &ask.suggestion {
			let block = block.clone();
			button.on_click(move |_| insert_block(text, &block));
		} else {
			button.enable(false);
		}
		button
	});
	let send_id = |index: usize| ID_SEND + i32::try_from(index).unwrap_or_default();
	let send_buttons: Vec<Button> = ask
		.sends
		.iter()
		.enumerate()
		.map(|(index, label)| {
			let id = send_id(index);
			let button = Button::builder(&panel).with_id(id).with_label(label).build();
			button.on_click(move |_| dialog.end_modal(id));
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
	text.on_key_down(move |event| {
		if let WindowEventData::Keyboard(ref key) = event
			&& key.control_down()
			&& key.get_key_code() == Some(WXK_RETURN)
		{
			dialog.end_modal(ctrl_enter);
			return;
		}
		event.skip(true);
	});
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
		key.event.skip(!completer.handle_key(&key));
	});
	let content = BoxSizer::builder(Orientation::Vertical).build();
	content.add(&label, 0, SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
	content.add(&text, 1, SizerFlag::Expand | SizerFlag::All, padding);
	content.add(&suggestions, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, padding);
	let button_row = BoxSizer::builder(Orientation::Horizontal).build();
	if let Some(button) = &suggest_button {
		button_row.add(button, 0, SizerFlag::empty(), 0);
	}
	button_row.add_stretch_spacer(1);
	for button in send_buttons.iter().chain([&cancel_button]) {
		button_row.add(button, 0, SizerFlag::Left, padding);
	}
	content.add_sizer(&button_row, 0, SizerFlag::Expand | SizerFlag::All, padding);
	panel.set_sizer(content, true);
	let frame = BoxSizer::builder(Orientation::Vertical).build();
	frame.add(&panel, 1, SizerFlag::Expand, 0);
	dialog.set_sizer_and_fit(frame, true);
	dialog.centre();
	text.set_focus();
	text.set_insertion_point_end();
	let pressed = usize::try_from(dialog.show_modal() - ID_SEND).ok().filter(|&index| index < ask.sends.len());
	let result = pressed.map(|index| (index, text.get_value())).filter(|(_, body)| !body.trim().is_empty());
	timer.stop();
	dialog.destroy();
	result
}

/// Inserts `block` at the caret in `text` on lines of its own, and puts the focus back there.
fn insert_block(text: TextCtrl, block: &str) {
	let line_start = text.position_to_xy(text.get_insertion_point()).is_none_or(|(column, _)| column == 0);
	let lead = if line_start { "" } else { "\n" };
	text.write_text(&format!("{lead}{block}\n"));
	text.set_focus();
}
