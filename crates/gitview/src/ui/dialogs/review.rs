//! A pull request's changed files: each file's diff beside the review threads on its lines, and
//! the comments, replies and reviews written there.

use std::{cell::RefCell, mem::discriminant, rc::Rc, sync::Arc};

use gitview_core::{
	Client, Error,
	diff::{CommentRange, DiffLine, comment_range, parse_patch, suggestion},
	models::{ChangedFile, PullRequestReview, ReviewComment, ReviewEvent, ReviewThread},
};
use wx_utils::{
	confirm, dialog_padding,
	tasks::{background_blocking, spawn_for},
};
use wxdragon::prelude::*;

use super::{
	comment::{Ask, Mentions, SuggestionButton, show_comment_dialog},
	open_on_enter,
	page::show_page,
};
use crate::ui::{
	live, notice,
	review::{
		FileRow, Placed, RowKind, comment_rows, diff_text, discard_question, file_rows, holds_range, line_of,
		plays_sound, selected_lines, snippets, thread_line_after, thread_lines,
	},
	sounds::{play_file_sound, play_line_sound},
	text::{body_html, count, local_time},
};

const LIST_SIZE: Size = Size { width: 300, height: 450 };
const DIFF_SIZE: Size = Size { width: 600, height: 450 };
const SUMMARY_SIZE: Size = Size { width: 450, height: 150 };
const ID_DISCARD: i32 = ID_HIGHEST + 310;
const NO_DIFF: &str = "GitHub shows no diff for this file.";
const CHANGED: &str = "The pull request changed. The diff is updated.";

/// What the window shows, and what it shows it from.
struct State {
	client: Arc<Client>,
	repo: String,
	number: u64,
	files: Vec<ChangedFile>,
	/// Shared with the writes made from it.
	review: Arc<PullRequestReview>,
	rows: Vec<FileRow>,
	/// The shown file's patch, line by line. Empty for snippets and a file without a patch.
	lines: Vec<DiffLine>,
	/// The threads on each line of the diff box.
	placed: Placed,
	/// The diff box's caret line when last read.
	caret: usize,
	/// Whether a change is saving.
	busy: bool,
}

impl State {
	/// The row selected in the files list.
	fn row(&self, files: ListBox) -> Option<&FileRow> {
		self.rows.get(files.get_selection()? as usize)
	}

	/// The comments on the caret's line, each with its thread, in the comments list's order.
	fn comments(&self) -> impl Iterator<Item = (&ReviewThread, &ReviewComment)> {
		let threads = self.placed.get(self.caret).into_iter().flatten().map(|&index| &self.review.threads[index]);
		threads.flat_map(|thread| thread.comments.iter().map(move |comment| (thread, comment)))
	}

	/// The comment selected in the comments list, with its thread.
	fn selected(&self, comments: ListBox) -> Option<(&ReviewThread, &ReviewComment)> {
		self.comments().nth(comments.get_selection()? as usize)
	}

	/// Who wrote in the review, the most recent first.
	fn people(&self) -> Vec<String> {
		let mut comments: Vec<&ReviewComment> =
			self.review.threads.iter().flat_map(|thread| &thread.comments).collect();
		comments.sort_by(|a, b| b.created_at.cmp(&a.created_at));
		comments.into_iter().map(|comment| comment.author.clone()).collect()
	}

	/// The comment window titled `title`, with `sends` for its buttons and `label` for its text.
	/// While a review is pending, its one button and its label add the comment to the review.
	fn ask(&self, title: String, label: &'static str, sends: Vec<&'static str>, suggestion: SuggestionButton) -> Ask {
		let pending = self.review.pending.is_some();
		Ask {
			title,
			label: if pending { "&Comment (Ctrl+Enter adds it to your review):" } else { label },
			sends: if pending { vec!["Add &review comment"] } else { sends },
			suggestion,
		}
	}
}

/// The lines of a file a comment goes on.
struct Target {
	path: String,
	/// The lines, or `None` for the whole file.
	range: Option<CommentRange>,
	/// What Insert suggestion inserts, when the lines allow one.
	suggestion: Option<String>,
}

#[derive(Clone, Copy)]
struct Buttons {
	comment: Button,
	file: Button,
	reply: Button,
	resolve: Button,
	delete: Button,
	previous: Button,
	next: Button,
	submit: Button,
}

#[derive(Clone)]
struct Window {
	dialog: Dialog,
	files: ListBox,
	diff: TextCtrl,
	comments: ListBox,
	buttons: Buttons,
	live_region: StaticText,
	state: Rc<RefCell<State>>,
}

/// How the user chose to finish their review.
enum Submission {
	Send(ReviewEvent, String),
	/// Drops the pending review with this ID. The text is the summary typed so far.
	Discard(String, String),
}

/// Loads pull request `number` of `repo` (`owner/name`)'s changed files and review threads, and
/// shows them.
pub fn open_review<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	number: u64,
) {
	let (load_client, load_repo) = (Arc::clone(&client), repo.clone());
	let loaded = background_blocking(move || load(&load_client, &load_repo, number, None));
	spawn_for(&parent, async move {
		match loaded.await {
			Ok((review, files)) => {
				let files = files.unwrap_or_default();
				let rows = file_rows(&files, &review.threads);
				let review = Arc::new(review);
				let state = State {
					client,
					repo,
					number,
					files,
					review,
					rows,
					lines: Vec::new(),
					placed: Vec::new(),
					caret: 0,
					busy: false,
				};
				show_review_dialog(&parent, state);
			}
			Err(error) => notice::error(&parent, error, "Could Not Open Files"),
		}
	});
}

/// Pull request `number`'s review, with its changed files when the review's head isn't `head`.
/// The review is read again after the files until its head holds, so the files are at that head.
fn load(
	client: &Client,
	repo: &str,
	number: u64,
	head: Option<&str>,
) -> Result<(PullRequestReview, Option<Vec<ChangedFile>>), Error> {
	let mut review = client.pull_request_review(repo, number)?;
	if head == Some(review.head_sha.as_str()) {
		return Ok((review, None));
	}
	loop {
		let files = client.pull_request_files(repo, number)?;
		let again = client.pull_request_review(repo, number)?;
		if again.head_sha == review.head_sha {
			return Ok((again, Some(files)));
		}
		review = again;
	}
}

fn show_review_dialog(parent: &dyn WxWidget, state: State) {
	let dialog = Dialog::builder(parent, &format!("Files Changed in {}#{}", state.repo, state.number)).build();
	let padding = dialog_padding(&dialog);
	let files_label = StaticText::builder(&dialog).with_label("&Files:").build();
	let files = ListBox::builder(&dialog).with_size(LIST_SIZE).build();
	let diff_label = StaticText::builder(&dialog).with_label("&Diff:").build();
	let diff = TextCtrl::builder(&dialog)
		.with_style(TextCtrlStyle::MultiLine | TextCtrlStyle::ReadOnly | TextCtrlStyle::DontWrap)
		.with_size(DIFF_SIZE)
		.build();
	let comments_label = StaticText::builder(&dialog).with_label("Co&mments:").build();
	let comments = ListBox::builder(&dialog).with_size(LIST_SIZE).build();
	let button = |label: &str| Button::builder(&dialog).with_label(label).build();
	let buttons = Buttons {
		comment: button("&Comment..."),
		file: button("Comment on f&ile..."),
		reply: button("&Reply..."),
		resolve: button("Re&solve"),
		delete: button("Delet&e"),
		previous: button("&Previous comment"),
		next: button("&Next comment"),
		submit: button("Su&bmit review..."),
	};
	let close_button = Button::builder(&dialog).with_id(ID_CANCEL).with_label("Close").build();
	dialog.set_escape_id(ID_CANCEL);
	// Says when there's no comment further on. Made after the other controls, so no screen reader
	// takes it for one's label.
	let live_region = live::live_region(&dialog);
	let window = Window { dialog, files, diff, comments, buttons, live_region, state: Rc::new(RefCell::new(state)) };
	window.bind();
	let columns = BoxSizer::builder(Orientation::Horizontal).build();
	columns.add_sizer(&column(files_label, &files, padding), 1, SizerFlag::Expand, 0);
	columns.add_sizer(&column(diff_label, &diff, padding), 2, SizerFlag::Expand | SizerFlag::Left, padding);
	columns.add_sizer(&column(comments_label, &comments, padding), 1, SizerFlag::Expand | SizerFlag::Left, padding);
	let button_row = BoxSizer::builder(Orientation::Horizontal).build();
	let Buttons { comment, file, reply, resolve, delete, previous, next, submit } = buttons;
	button_row.add(&comment, 0, SizerFlag::empty(), 0);
	for button in [file, reply, resolve, delete, previous, next, submit] {
		button_row.add(&button, 0, SizerFlag::Left, padding);
	}
	button_row.add_stretch_spacer(1);
	button_row.add(&close_button, 0, SizerFlag::Left, padding);
	let content = BoxSizer::builder(Orientation::Vertical).build();
	content.add_sizer(&columns, 1, SizerFlag::Expand | SizerFlag::All, padding);
	content.add_sizer(
		&button_row,
		0,
		SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right | SizerFlag::Bottom,
		padding,
	);
	dialog.set_sizer_and_fit(content, true);
	dialog.centre();
	window.fill_files(None, None);
	window.show_row(0);
	files.set_focus();
	dialog.show_modal();
	dialog.destroy();
}

/// A label over its control, the control taking the room left.
fn column(label: StaticText, control: &impl WxWidget, padding: i32) -> BoxSizer {
	let column = BoxSizer::builder(Orientation::Vertical).build();
	column.add(&label, 0, SizerFlag::Bottom, padding);
	column.add(control, 1, SizerFlag::Expand, 0);
	column
}

impl Window {
	fn bind(&self) {
		let click = |button: Button, action: fn(&Self)| {
			let window = self.clone();
			button.on_click(move |_| action(&window));
		};
		click(self.buttons.comment, Self::comment);
		click(self.buttons.file, Self::comment_on_file);
		click(self.buttons.reply, Self::reply);
		click(self.buttons.resolve, Self::resolve);
		click(self.buttons.delete, Self::delete);
		click(self.buttons.previous, |window| window.jump(false));
		click(self.buttons.next, |window| window.jump(true));
		click(self.buttons.submit, Self::submit);
		let window = self.clone();
		self.files.on_selection_changed(move |_| window.select_row());
		let window = self.clone();
		self.comments.on_selection_changed(move |_| window.set_buttons(&window.state.borrow()));
		let window = self.clone();
		open_on_enter(self.dialog, self.comments, move || window.open_comment());
		let window = self.clone();
		self.comments.on_item_double_clicked(move |_| window.open_comment());
		let window = self.clone();
		self.diff.on_key_up(move |event| {
			window.read_caret();
			event.skip(true);
		});
		let window = self.clone();
		self.diff.on_mouse_left_up(move |event| {
			window.read_caret();
			event.skip(true);
		});
	}

	/// Fills the files list, selecting `path`'s row of the same kind as `kind`, or else its first
	/// row.
	fn fill_files(&self, path: Option<&str>, kind: Option<RowKind>) {
		let state = self.state.borrow();
		let labels: Vec<&str> = state.rows.iter().map(|row| row.label.as_str()).collect();
		self.files.set_items(&labels);
		let find = |same_kind: bool| {
			state.rows.iter().position(|row| {
				Some(row.path.as_str()) == path
					&& (!same_kind || kind.is_some_and(|kind| discriminant(&kind) == discriminant(&row.kind)))
			})
		};
		if !labels.is_empty() {
			let index = find(true).or_else(|| find(false)).unwrap_or(0);
			self.files.set_selection(u32::try_from(index).unwrap_or_default(), true);
		}
	}

	/// Shows the row just selected in the files list, after the sound when it has an unresolved
	/// thread.
	fn select_row(&self) {
		let open = {
			let state = self.state.borrow();
			state.row(self.files).is_some_and(|row| row.has_open_threads(&state.review.threads))
		};
		if open {
			play_file_sound();
		}
		self.show_row(0);
	}

	/// Shows the selected row of the files list in the diff box, with the caret on line `caret`.
	fn show_row(&self, caret: usize) {
		let mut state = self.state.borrow_mut();
		let state = &mut *state;
		let (text, lines, placed) = match state.row(self.files) {
			None => (String::new(), Vec::new(), Vec::new()),
			Some(FileRow { kind: RowKind::File(file), path, .. }) => {
				let patch = state.files.get(*file).and_then(|file| file.patch.as_deref());
				let lines = patch.map(parse_patch).unwrap_or_default();
				let text = if lines.is_empty() { NO_DIFF.to_owned() } else { diff_text(&lines) };
				let placed = thread_lines(&lines, &state.review.threads, path);
				(text, lines, placed)
			}
			Some(row) => {
				let (text, placed) = snippets(&state.review.threads, &row.path, row.kind == RowKind::Outdated);
				(text, Vec::new(), placed)
			}
		};
		state.caret = caret.min(placed.len().saturating_sub(1));
		state.lines = lines;
		state.placed = placed;
		self.diff.set_value(&text);
		self.put_caret(state.caret);
		self.fill_comments(state);
	}

	/// The line of the diff box at `position`.
	fn line_at(&self, position: i64) -> usize {
		self.diff.position_to_xy(position).and_then(|(_, line)| usize::try_from(line).ok()).unwrap_or_default()
	}

	/// Puts the diff box's caret at the start of `line`.
	fn put_caret(&self, line: usize) {
		self.diff.set_insertion_point(self.diff.xy_to_position(0, i64::try_from(line).unwrap_or_default()));
	}

	/// The first and last line of the diff box's selection.
	fn selection(&self) -> (usize, usize) {
		let (from, to) = self.diff.get_selection();
		let at = |position| self.diff.position_to_xy(position).unwrap_or_default();
		selected_lines(at(from), at(to))
	}

	/// Reads the caret's line in the diff box. On a new line, the comments list shows its threads,
	/// after the sound when it reaches an unresolved one.
	fn read_caret(&self) {
		let line = self.line_at(self.diff.get_insertion_point());
		let mut state = self.state.borrow_mut();
		if line == state.caret {
			self.set_buttons(&state);
			return;
		}
		if plays_sound(&state.review.threads, &state.placed, state.caret, line) {
			play_line_sound();
		}
		state.caret = line;
		self.fill_comments(&state);
	}

	/// Fills the comments list with the threads on the caret's line, and enables it when there
	/// are any.
	fn fill_comments(&self, state: &State) {
		let labels: Vec<String> = state
			.placed
			.get(state.caret)
			.into_iter()
			.flatten()
			.flat_map(|&index| {
				let thread = &state.review.threads[index];
				comment_rows(thread, !thread.outdated && line_of(&state.lines, thread).is_none())
			})
			.collect();
		let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
		self.comments.set_items(&labels);
		self.comments.enable(!labels.is_empty());
		if !labels.is_empty() {
			self.comments.set_selection(0, true);
		}
		self.set_buttons(state);
	}

	/// Enables the buttons for what the selected lines and the selected comment allow. While a
	/// change saves, the buttons that change the review stay unavailable.
	fn set_buttons(&self, state: &State) {
		let open = !state.busy;
		let (first, last) = self.selection();
		self.buttons.comment.enable(open && comment_range(&state.lines, first, last).is_some());
		let on_file = state.row(self.files).is_some_and(|row| matches!(row.kind, RowKind::File(_)));
		self.buttons.file.enable(open && on_file);
		let selected = state.selected(self.comments);
		let resolved = selected.is_some_and(|(thread, _)| thread.resolved);
		self.buttons.resolve.set_label(if resolved { "Unre&solve" } else { "Re&solve" });
		let selected = selected.filter(|_| open);
		self.buttons.reply.enable(selected.is_some_and(|(thread, _)| thread.can.reply));
		self.buttons.resolve.enable(
			selected.is_some_and(|(thread, _)| if thread.resolved { thread.can.unresolve } else { thread.can.resolve }),
		);
		self.buttons.delete.enable(selected.is_some_and(|(_, comment)| comment.mine && comment.pending));
		self.buttons.submit.enable(open);
	}

	/// Moves the caret to the next line with a thread, or the previous one, and puts the focus
	/// there. Past the last, it says so.
	fn jump(&self, forward: bool) {
		let from = self.line_at(self.diff.get_insertion_point());
		let to = thread_line_after(&self.state.borrow().placed, from, forward);
		let Some(line) = to else {
			live_region::announce(self.live_region, "No more comments in this file.");
			return;
		};
		self.put_caret(line);
		self.diff.set_focus();
		self.read_caret();
	}

	/// Shows the selected comment formatted.
	fn open_comment(&self) {
		let Some(comment) = self.state.borrow().selected(self.comments).map(|(_, comment)| comment.clone()) else {
			return;
		};
		let heading = format!("{} commented on {}", comment.author, local_time(&comment.created_at));
		let meta = if comment.pending { "Pending" } else { "" };
		show_page(&self.dialog, &heading, meta, &body_html(Some(&comment.html), None));
	}

	/// Asks for a comment on the selected lines and adds it.
	fn comment(&self) {
		let target = {
			let state = self.state.borrow();
			let (first, last) = self.selection();
			let path = state.row(self.files).map(|row| row.path.clone());
			let (Some(path), Some(range)) = (path, comment_range(&state.lines, first, last)) else {
				return;
			};
			Target { path, range: Some(range), suggestion: suggestion(&state.lines, first, last) }
		};
		self.write_comment(target, String::new());
	}

	/// Asks for a comment on the whole of the selected file and adds it.
	fn comment_on_file(&self) {
		let row = self.state.borrow().row(self.files).map(|row| (row.path.clone(), row.kind));
		let Some((path, RowKind::File(_))) = row else {
			return;
		};
		self.write_comment(Target { path, range: None, suggestion: None }, String::new());
	}

	/// Asks for a comment on `target`, starting from `text`, and adds it.
	fn write_comment(&self, target: Target, text: String) {
		let state = self.state.borrow();
		let (title, suggestion) = match target.range {
			Some(range) => {
				let lines = range
					.start_line
					.map_or_else(|| format!("line {}", range.line), |start| format!("lines {start} to {}", range.line));
				let suggestion =
					target.suggestion.clone().map_or(SuggestionButton::Disabled, SuggestionButton::Inserts);
				(format!("Comment on {}, {lines}", target.path), suggestion)
			}
			None => (format!("Comment on {}", target.path), SuggestionButton::Hidden),
		};
		// GitHub refuses a single comment while a review is pending, so then the window offers
		// only adding to the review.
		let ask = state.ask(
			title,
			"&Comment (Ctrl+Enter starts a review):",
			vec!["Add &single comment", "Start a &review"],
			suggestion,
		);
		let pending = state.review.pending.is_some();
		let (review, repo, number) = (Arc::clone(&state.review), state.repo.clone(), state.number);
		drop(state);
		let (path, range) = (target.path.clone(), target.range);
		let send = move |client: &Client, button: usize, body: &str| {
			let to_review = pending || button == 1;
			let sent = match (range, to_review) {
				(Some(range), true) => client.add_review_comment(&review, &path, range, body),
				(Some(range), false) => client.add_single_comment(&review, &path, range, body),
				(None, true) => client.add_review_file_comment(&review, &path, body),
				(None, false) => client.add_single_file_comment(&repo, number, &review, &path, body),
			};
			sent.map(|()| if to_review { "Comment added to your review." } else { "Comment posted." })
		};
		self.ask_and_send(ask, text, send, move |window, body| window.retry_comment(target, body));
	}

	/// Asks again for the comment `text` on `target`, warning first when the pull request no
	/// longer changes its file, or its diff no longer has its lines.
	fn retry_comment(&self, target: Target, text: String) {
		let gone = {
			let state = self.state.borrow();
			let file = state.files.iter().find(|file| file.filename == target.path);
			let lines = file.and_then(|file| file.patch.as_deref()).map(parse_patch).unwrap_or_default();
			match (file, target.range) {
				(None, _) => {
					Some((format!("The pull request changed. It no longer changes {}.", target.path), "File Gone"))
				}
				(Some(_), Some(range)) if !holds_range(&lines, range) => Some((
					format!("The pull request changed. Its diff of {} no longer has your lines.", target.path),
					"Lines Changed",
				)),
				_ => None,
			}
		};
		if let Some((message, title)) = gone {
			notice::warning(&self.dialog, message, title);
		}
		self.write_comment(target, text);
	}

	/// Asks for a reply to the selected comment's thread and adds it.
	fn reply(&self) {
		let selected =
			self.state.borrow().selected(self.comments).map(|(thread, _)| (thread.id.clone(), thread.path.clone()));
		let Some((id, path)) = selected else {
			return;
		};
		self.write_reply(id, path, String::new());
	}

	/// Asks for a reply to thread `id` on `path`, starting from `text`, and adds it. When it fails,
	/// the window comes back, after a warning when the thread is gone.
	fn write_reply(&self, id: String, path: String, text: String) {
		let state = self.state.borrow();
		let ask = state.ask(
			format!("Reply on {path}"),
			"&Comment (Ctrl+Enter replies):",
			vec!["&Reply"],
			SuggestionButton::Hidden,
		);
		let done = if state.review.pending.is_some() { "Reply added to your review." } else { "Reply posted." };
		let review = Arc::clone(&state.review);
		drop(state);
		let thread = id.clone();
		let send =
			move |client: &Client, _: usize, body: &str| client.reply_to_thread(&review, &thread, body).map(|()| done);
		self.ask_and_send(ask, text, send, move |window, body| {
			if !window.state.borrow().review.threads.iter().any(|thread| thread.id == id) {
				let message = "The pull request changed. The thread you replied to is gone.";
				notice::warning(&window.dialog, message, "Thread Gone");
			}
			window.write_reply(id, path, body);
		});
	}

	/// Resolves the selected comment's thread, or unresolves it.
	fn resolve(&self) {
		let Some((id, resolved)) =
			self.state.borrow().selected(self.comments).map(|(thread, _)| (thread.id.clone(), thread.resolved))
		else {
			return;
		};
		let done = if resolved { "Thread unresolved." } else { "Thread resolved." };
		let write = move |client: &Client| client.set_thread_resolved(&id, !resolved).map(|()| done);
		self.change("Could Not Change Review", write, |_| {});
	}

	/// Deletes the selected comment.
	fn delete(&self) {
		let Some(id) = self.state.borrow().selected(self.comments).map(|(_, comment)| comment.id.clone()) else {
			return;
		};
		let write = move |client: &Client| client.delete_review_comment(&id).map(|()| "Comment deleted.");
		self.change("Could Not Change Review", write, |_| {});
	}

	/// Asks how to finish the review, and sends or discards it.
	fn submit(&self) {
		self.finish_review("");
	}

	/// Asks how to finish the review, with `summary` to start its text, and sends or discards it.
	/// When that fails, the window comes back with the summary.
	fn finish_review(&self, summary: &str) {
		let review = Arc::clone(&self.state.borrow().review);
		let Some(choice) = show_submit_dialog(&self.dialog, &review, summary) else {
			return;
		};
		let (Submission::Send(_, summary) | Submission::Discard(_, summary)) = &choice;
		let summary = summary.clone();
		let write = move |client: &Client| match choice {
			Submission::Send(event, body) => client.submit_review(&review, event, &body).map(|()| "Review submitted."),
			Submission::Discard(id, _) => client.discard_review(&id).map(|()| "Review discarded."),
		};
		self.change("Could Not Submit Review", write, move |window| window.finish_review(&summary));
	}

	/// Asks for a comment with `ask`, starting from `text`, and saves it with `send`, which gets the
	/// index of the send button pressed. When saving fails, `retry` gets the text.
	fn ask_and_send<S>(&self, ask: Ask, text: String, send: S, retry: impl FnOnce(&Self, String) + 'static)
	where
		S: FnOnce(&Client, usize, &str) -> Result<&'static str, Error> + Send + 'static,
	{
		let (client, people) = {
			let state = self.state.borrow();
			(Arc::clone(&state.client), state.people())
		};
		let window = self.clone();
		spawn_for(&self.dialog, async move {
			let mentions = Mentions::new(client, people).await;
			let Some((button, body)) = show_comment_dialog(&window.dialog, &ask, &text, &mentions) else {
				return;
			};
			let posted = body.clone();
			let write = move |client: &Client| send(client, button, &posted);
			window.change("Could Not Post Comment", write, move |window| retry(window, body));
		});
	}

	/// Saves a change with `write` in the background, then loads the review again and says what
	/// `write` returns. Meanwhile the buttons that change the review are unavailable. When saving
	/// fails, the error shows under `title`, and `failed` runs once the review has loaded.
	fn change<W>(&self, title: &'static str, write: W, failed: impl FnOnce(&Self) + 'static)
	where
		W: FnOnce(&Client) -> Result<&'static str, Error> + Send + 'static,
	{
		self.set_busy();
		let client = Arc::clone(&self.state.borrow().client);
		let window = self.clone();
		spawn_for(&self.dialog, async move {
			match background_blocking(move || write(&client)).await {
				Ok(done) => window.reload(Some(done), |_| {}),
				Err(error) => {
					notice::error(&window.dialog, error, title);
					window.reload(None, failed);
				}
			}
		});
	}

	/// Makes the buttons that change the review unavailable, moving the focus from them to the
	/// diff box.
	fn set_busy(&self) {
		let Buttons { comment, file, reply, resolve, delete, submit, .. } = self.buttons;
		if [comment, file, reply, resolve, delete, submit].iter().any(Button::has_focus) {
			self.diff.set_focus();
		}
		let mut state = self.state.borrow_mut();
		state.busy = true;
		self.set_buttons(&state);
	}

	/// Loads the review again, and the files when the pull request changed, then shows them and
	/// says `done`. Then runs `then`.
	fn reload(&self, done: Option<&'static str>, then: impl FnOnce(&Self) + 'static) {
		let (client, repo, number, head) = {
			let state = self.state.borrow();
			(Arc::clone(&state.client), state.repo.clone(), state.number, state.review.head_sha.clone())
		};
		let window = self.clone();
		spawn_for(&self.dialog, async move {
			match background_blocking(move || load(&client, &repo, number, Some(head.as_str()))).await {
				Ok((review, files)) => window.show_review(review, files, done),
				Err(error) => {
					notice::error(&window.dialog, error, "Could Not Load Comments");
					let mut state = window.state.borrow_mut();
					state.busy = false;
					window.set_buttons(&state);
				}
			}
			then(&window);
		});
	}

	/// Shows `review`, and `files` when they changed, keeping the file, the caret's line and the
	/// selected comment. When the caret's line has no thread left, the focus goes to the diff box.
	/// Then says `done`, and that the pull request changed when it did.
	fn show_review(&self, review: PullRequestReview, files: Option<Vec<ChangedFile>>, done: Option<&str>) {
		let changed = files.is_some();
		let mut state = self.state.borrow_mut();
		let state_ref = &mut *state;
		let row = state_ref.row(self.files);
		let (path, kind) = (row.map(|row| row.path.clone()), row.map(|row| row.kind));
		let comment = state_ref.selected(self.comments).map(|(_, comment)| comment.id.clone());
		let caret = state_ref.caret;
		if let Some(files) = files {
			state_ref.files = files;
		}
		state_ref.review = Arc::new(review);
		state_ref.rows = file_rows(&state_ref.files, &state_ref.review.threads);
		state_ref.busy = false;
		drop(state);
		self.fill_files(path.as_deref(), kind);
		self.show_row(caret);
		let state = self.state.borrow();
		if let Some(row) = state.comments().position(|(_, shown)| Some(&shown.id) == comment.as_ref()) {
			self.comments.set_selection(u32::try_from(row).unwrap_or_default(), true);
			self.set_buttons(&state);
		}
		if state.comments().next().is_none() {
			self.diff.set_focus();
		}
		let message = match (done, changed) {
			(Some(done), true) => format!("{done} {CHANGED}"),
			(Some(done), false) => done.to_owned(),
			(None, true) => CHANGED.to_owned(),
			(None, false) => return,
		};
		live_region::announce(self.live_region, &message);
	}
}

/// Asks whether to send the review, and as what, with `summary` to start its text; or, while one
/// is pending, whether to discard it. `None` when the user cancels.
fn show_submit_dialog(parent: &dyn WxWidget, review: &PullRequestReview, summary: &str) -> Option<Submission> {
	let dialog = Dialog::builder(parent, "Submit Review").build();
	let padding = dialog_padding(&dialog);
	let label = review.pending.as_ref().map_or_else(
		|| "S&ummary:".to_owned(),
		|pending| format!("S&ummary ({}):", count(pending.comments, "pending comment", "pending comments")),
	);
	let label = StaticText::builder(&dialog).with_label(&label).build();
	let text = TextCtrl::builder(&dialog)
		.with_value(summary)
		.with_style(TextCtrlStyle::MultiLine)
		.with_size(SUMMARY_SIZE)
		.build();
	// GitHub lets people only comment on their own pull request.
	let verdict = (!review.viewer_is_author).then(|| {
		RadioBox::builder(&dialog, &["&Comment", "&Approve", "Request c&hanges"])
			.with_label("Verdict")
			.with_major_dimension(1)
			.with_style(RadioBoxStyle::SpecifyCols)
			.build()
	});
	let submit_button = Button::builder(&dialog).with_id(ID_OK).with_label("&Submit review").build();
	let discard = review.pending.as_ref().map(|pending| {
		let button = Button::builder(&dialog).with_id(ID_DISCARD).with_label("&Discard review").build();
		let question = discard_question(pending.comments);
		button.on_click(move |_| {
			if confirm(&dialog, &question, "Discard Review") {
				dialog.end_modal(ID_DISCARD);
			}
		});
		(button, pending.id.clone())
	});
	let cancel_button = Button::builder(&dialog).with_id(ID_CANCEL).with_label("Cancel").build();
	dialog.set_affirmative_id(ID_OK);
	dialog.set_escape_id(ID_CANCEL);
	submit_button.set_default();
	let button_row = BoxSizer::builder(Orientation::Horizontal).build();
	button_row.add(&submit_button, 0, SizerFlag::empty(), 0);
	if let Some((button, _)) = &discard {
		button_row.add(button, 0, SizerFlag::Left, padding);
	}
	button_row.add_stretch_spacer(1);
	button_row.add(&cancel_button, 0, SizerFlag::Left, padding);
	let content = BoxSizer::builder(Orientation::Vertical).build();
	content.add(&label, 0, SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
	content.add(&text, 1, SizerFlag::Expand | SizerFlag::All, padding);
	if let Some(verdict) = &verdict {
		content.add(verdict, 0, SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right, padding);
	}
	content.add_sizer(&button_row, 0, SizerFlag::Expand | SizerFlag::All, padding);
	dialog.set_sizer_and_fit(content, true);
	dialog.centre();
	text.set_focus();
	let chosen = match dialog.show_modal() {
		ID_OK => {
			let event = match verdict.map(|verdict| verdict.get_selection()) {
				Some(1) => ReviewEvent::Approve,
				Some(2) => ReviewEvent::RequestChanges,
				_ => ReviewEvent::Comment,
			};
			Some(Submission::Send(event, text.get_value()))
		}
		ID_DISCARD => discard.map(|(_, id)| Submission::Discard(id, text.get_value())),
		_ => None,
	};
	dialog.destroy();
	chosen
}
