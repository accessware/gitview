use std::{cell::RefCell, fmt::Write, rc::Rc, sync::Arc};

use gitview_core::{
	Client,
	models::{Comment, Issue, PullRequestStatus},
};
use wx_utils::{
	dialog_padding,
	tasks::{background_blocking, spawn_for},
};
use wxdragon::{
	clipboard::Clipboard,
	prelude::*,
	utils::{BrowserLaunchFlags, launch_default_browser},
};

use super::{
	comment::post_comment,
	issue::{edit_comment, edit_issue},
	merge::merge_pull_request,
	open_on_enter,
	page::show_page,
	review::open_review,
};
use crate::ui::{
	live, notice,
	text::{body_html, checks_html, checks_summary, comment_count, local_time, post_label, post_text},
};

const THREAD_SIZE: Size = Size { width: 700, height: 450 };
const ID_OPEN_POST: i32 = ID_HIGHEST + 200;
const ID_REPLY: i32 = ID_HIGHEST + 201;
const ID_COPY_TEXT: i32 = ID_HIGHEST + 202;
const ID_COPY_LINK: i32 = ID_HIGHEST + 203;
const ID_OPEN_IN_BROWSER: i32 = ID_HIGHEST + 204;
const ID_EDIT: i32 = ID_HIGHEST + 205;

/// What a post is on GitHub, which decides how it's edited.
#[derive(Clone, Copy)]
enum PostKind {
	/// The issue or pull request itself: its title and description.
	Opening,
	/// The comment with this id.
	Comment(u64),
}

/// Which posts the signed-in user may edit.
#[derive(Default)]
struct Editing {
	/// Their login, when it's known.
	me: Option<String>,
	/// Whether they can push to the repository, which lets them edit everyone's.
	everyone: bool,
}

impl Editing {
	/// Asks GitHub. What it doesn't say, the user is taken not to be allowed.
	fn load(client: &Client, repo: &str) -> Self {
		let everyone = client
			.repository(repo)
			.inspect_err(|error| tracing::warn!(%error, "couldn't load what the user may edit"))
			.is_ok_and(|repository| repository.can_push());
		Self { me: client.login().ok(), everyone }
	}

	fn allows(&self, author: &str) -> bool {
		self.everyone || self.me.as_deref().is_some_and(|me| me.eq_ignore_ascii_case(author))
	}
}

/// One entry in the thread: the issue's own description, or a comment on it.
#[derive(Clone)]
struct Post {
	kind: PostKind,
	author: String,
	/// What the list shows: who wrote it and when, then the whole text, line breaks and all.
	label: String,
	heading: String,
	/// The line under the heading, empty when the heading already says it all.
	meta: String,
	html: String,
	/// The markdown as written, for quoting in a reply.
	markdown: String,
	url: String,
}

impl Post {
	fn of_issue(issue: &Issue) -> Self {
		let kind = if issue.is_pull_request() { "pull request" } else { "issue" };
		let (author, time) = (issue.user.login.as_str(), local_time(&issue.created_at));
		let html = body_html(issue.body_html.as_deref(), issue.body.as_deref());
		Self {
			kind: PostKind::Opening,
			author: author.to_owned(),
			label: post_label(author, &time, Some(kind), &post_text(&html)),
			heading: format!("{} #{}", issue.title, issue.number),
			meta: format!("{author} opened this {kind} on {time}"),
			html,
			markdown: issue.body.as_deref().unwrap_or_default().trim().to_owned(),
			url: issue.html_url.clone(),
		}
	}

	fn of_comment(comment: &Comment) -> Self {
		let (author, time) = (comment.user.login.as_str(), local_time(&comment.created_at));
		let html = body_html(comment.body_html.as_deref(), comment.body.as_deref());
		Self {
			kind: PostKind::Comment(comment.id),
			author: author.to_owned(),
			label: post_label(author, &time, None, &post_text(&html)),
			heading: format!("{author} commented on {time}"),
			meta: String::new(),
			html,
			markdown: comment.body.as_deref().unwrap_or_default().trim().to_owned(),
			url: comment.html_url.clone(),
		}
	}

	/// The markdown with each line quoted, then a blank line to start the reply on.
	fn quote(&self) -> String {
		let mut quote = String::new();
		for line in self.markdown.lines() {
			quote.push_str("> ");
			quote.push_str(line);
			quote.push('\n');
		}
		quote.push('\n');
		quote
	}

	/// The text without the line saying who wrote it.
	fn text(&self) -> &str {
		self.label.split_once('\n').map_or(self.label.as_str(), |(_, text)| text)
	}
}

/// An open thread: its posts, and what can be done with the selected one.
#[derive(Clone)]
struct Thread {
	dialog: Dialog,
	list: ListBox,
	edit_button: Button,
	live_region: StaticText,
	client: Arc<Client>,
	repo: String,
	number: u64,
	/// In the order `list` shows them. Posts only ever join at the end.
	posts: Rc<RefCell<Vec<Post>>>,
	/// Who to suggest after "@": the people who commented, the most recent first, then who opened it.
	people: Rc<[String]>,
	editing: Rc<Editing>,
}

impl Thread {
	/// A copy of the selected post, since replying opens a dialog, and a comment finishing
	/// meanwhile adds to the list.
	fn selected_post(&self) -> Option<Post> {
		self.list.get_selection().and_then(|index| self.posts.borrow().get(index as usize).cloned())
	}

	/// Shows the selected post formatted.
	fn open_post(&self) {
		if let Some(post) = self.selected_post() {
			show_page(&self.dialog, &post.heading, &post.meta, &post.html);
		}
	}

	/// Whether there's a selected post that the user may edit.
	fn may_edit(&self) -> bool {
		self.selected_post().is_some_and(|post| self.editing.allows(&post.author))
	}

	fn update_edit_button(&self) {
		self.edit_button.enable(self.may_edit());
	}

	/// Asks for a comment, starting from `initial`, and adds it once it's posted.
	fn reply(&self, initial: &str) {
		let thread = self.clone();
		let (client, repo, people) = (Arc::clone(&self.client), self.repo.clone(), self.people.to_vec());
		post_comment(self.dialog, client, repo, self.number, initial, people, move |comment| {
			let post = Post::of_comment(&comment);
			// The newest post goes at the end of the conversation.
			thread.list.append(&post.label);
			thread.posts.borrow_mut().push(post);
			thread.list.set_selection(thread.list.get_count() - 1, true);
			thread.update_edit_button();
			thread.list.set_focus();
		});
	}

	/// Edits the selected post, and shows it as it then is.
	fn edit(&self) {
		let (Some(index), Some(post)) = (self.list.get_selection(), self.selected_post()) else {
			return;
		};
		let thread = self.clone();
		let (client, repo, people) = (Arc::clone(&self.client), self.repo.clone(), self.people.to_vec());
		match post.kind {
			PostKind::Opening => edit_issue(self.dialog, client, repo, self.number, people, move |issue| {
				thread.dialog.set_label(&thread_title(&thread.repo, &issue));
				thread.show_edited(index, Post::of_issue(&issue));
			}),
			PostKind::Comment(id) => {
				edit_comment(self.dialog, client, repo, self.number, id, people, move |comment| {
					thread.show_edited(index, Post::of_comment(&comment));
				});
			}
		}
	}

	/// Puts `post`, just saved, in place of the one at `index`.
	fn show_edited(&self, index: u32, post: Post) {
		self.list.set_string(index, &post.label);
		if let Some(edited) = self.posts.borrow_mut().get_mut(index as usize) {
			*edited = post;
		}
		self.list.set_selection(index, true);
		self.update_edit_button();
		self.list.set_focus();
		live_region::announce(self.live_region, "Saved.");
	}
}

/// What a thread's window is called.
fn thread_title(repo: &str, issue: &Issue) -> String {
	format!("{repo}#{}: {}", issue.number, issue.title)
}

/// Loads issue or pull request `number` in `repo` (`owner/name`) and shows its thread.
pub fn open_issue<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	number: u64,
) {
	// All start now, so they travel side by side.
	let (issue_client, issue_repo) = (Arc::clone(&client), repo.clone());
	let issue = background_blocking(move || issue_client.issue(&issue_repo, number));
	let (comments_client, comments_repo) = (Arc::clone(&client), repo.clone());
	let comments = background_blocking(move || comments_client.comments(&comments_repo, number));
	let (editing_client, editing_repo) = (Arc::clone(&client), repo.clone());
	let editing = background_blocking(move || Editing::load(&editing_client, &editing_repo));
	spawn_for(&parent, async move {
		let issue = match issue.await {
			Ok(issue) => issue,
			Err(error) => {
				notice::error(&parent, error, "Could Not Open Issue");
				return;
			}
		};
		// A pull request's review and checks, asked for while the comments are still coming.
		let status = issue.is_pull_request().then(|| {
			let (client, repo) = (Arc::clone(&client), repo.clone());
			background_blocking(move || client.pull_request_status(&repo, number))
		});
		let comments = match comments.await {
			Ok(comments) => comments,
			Err(error) => {
				notice::error(&parent, error, "Could Not Open Issue");
				return;
			}
		};
		// Without it, as when an organization keeps third-party apps out, the thread goes without.
		let status = match status {
			Some(status) => status
				.await
				.inspect_err(|error| tracing::warn!(%error, "couldn't load a pull request's review and checks"))
				.ok(),
			None => None,
		};
		show_thread_dialog(&parent, client, repo, &issue, &comments, status.as_ref(), editing.await);
	});
}

fn show_thread_dialog(
	parent: &dyn WxWidget,
	client: Arc<Client>,
	repo: String,
	issue: &Issue,
	comments: &[Comment],
	status: Option<&PullRequestStatus>,
	editing: Editing,
) {
	let number = issue.number;
	let dialog = Dialog::builder(parent, &thread_title(&repo, issue)).build();
	let padding = dialog_padding(&dialog);
	let summary = thread_summary(issue, status);
	let label = StaticText::builder(&dialog).with_label(&format!("&Thread. {summary}")).build();
	let list = ListBox::builder(&dialog).with_size(THREAD_SIZE).build();
	// Speaks what copying did. Made after the list, so no screen reader takes it for its label.
	let live_region = live::live_region(&dialog);
	// A thread reads as a conversation, oldest first, whichever way the lists run.
	let posts: Vec<Post> =
		std::iter::once(Post::of_issue(issue)).chain(comments.iter().map(Post::of_comment)).collect();
	for post in &posts {
		list.append(&post.label);
	}
	list.set_selection(0, true);
	let comment_button = Button::builder(&dialog).with_label("&Comment...").build();
	let edit_button = Button::builder(&dialog).with_label("&Edit...").build();
	let files_button = issue.is_pull_request().then(|| files_button(dialog, Arc::clone(&client), repo.clone(), number));
	// Only for an open pull request the user may merge, which the status says.
	let mergeable = issue.is_open() && status.is_some_and(|status| status.merge.open && status.merge.allowed);
	let merge_button = mergeable.then(|| Button::builder(&dialog).with_label("&Merge...").build());
	let merge_target = (Arc::clone(&client), repo.clone());
	// A pull request's checks, each with its link, on a page of their own.
	let checks = status.map(|status| status.checks.clone()).filter(|checks| !checks.is_empty());
	let checks_button = checks.map(|checks| {
		let button = Button::builder(&dialog).with_label("Chec&ks...").build();
		let heading = format!("Checks on #{number}");
		button.on_click(move |_| show_page(&dialog, &heading, &checks_summary(&checks), &checks_html(&checks)));
		button
	});
	let close_button = Button::builder(&dialog).with_id(ID_CANCEL).with_label("Close").build();
	dialog.set_escape_id(ID_CANCEL);
	let people = comments.iter().rev().map(|comment| &comment.user.login).chain([&issue.user.login]).cloned().collect();
	let thread = Thread {
		dialog,
		list,
		edit_button,
		live_region,
		client,
		repo,
		number,
		posts: Rc::new(RefCell::new(posts)),
		people,
		editing: Rc::new(editing),
	};
	bind_posts(&thread, comment_button);
	let button_row = BoxSizer::builder(Orientation::Horizontal).build();
	button_row.add(&comment_button, 0, SizerFlag::empty(), 0);
	button_row.add(&edit_button, 0, SizerFlag::Left, padding);
	if let Some(files_button) = &files_button {
		button_row.add(files_button, 0, SizerFlag::Left, padding);
	}
	if let Some(merge_button) = merge_button {
		button_row.add(&merge_button, 0, SizerFlag::Left, padding);
		let (client, repo) = merge_target;
		let comments = comment_count(issue.comments);
		merge_button.on_click(move |_| {
			merge_pull_request(dialog, Arc::clone(&client), repo.clone(), number, {
				let comments = comments.clone();
				move || {
					// The thread now reads as merged, and has nothing left to merge.
					label.set_label(&format!("&Thread. Pull request merged, {comments}."));
					merge_button.show(false);
					dialog.layout();
					list.set_focus();
					live_region::announce(live_region, "Pull request merged.");
				}
			});
		});
	}
	if let Some(checks_button) = &checks_button {
		button_row.add(checks_button, 0, SizerFlag::Left, padding);
	}
	button_row.add_stretch_spacer(1);
	button_row.add(&close_button, 0, SizerFlag::empty(), 0);
	let content = BoxSizer::builder(Orientation::Vertical).build();
	content.add(&label, 0, SizerFlag::Left | SizerFlag::Right | SizerFlag::Top, padding);
	content.add(&list, 1, SizerFlag::Expand | SizerFlag::All, padding);
	content.add_sizer(
		&button_row,
		0,
		SizerFlag::Expand | SizerFlag::Left | SizerFlag::Right | SizerFlag::Bottom,
		padding,
	);
	dialog.set_sizer_and_fit(content, true);
	dialog.centre();
	list.set_focus();
	dialog.show_modal();
	dialog.destroy();
}

/// The button that shows pull request `number`'s changed files, with the review threads on them.
fn files_button(dialog: Dialog, client: Arc<Client>, repo: String, number: u64) -> Button {
	let button = Button::builder(&dialog).with_label("&Files...").build();
	button.on_click(move |_| open_review(dialog, Arc::clone(&client), repo.clone(), number));
	button
}

/// What the thread's label says about it: its kind, state, and comments, and for a pull request
/// whether it's a draft, its review, whether it conflicts, and its checks, each only when there's
/// something to say.
fn thread_summary(issue: &Issue, status: Option<&PullRequestStatus>) -> String {
	let kind = if issue.is_pull_request() { "Pull request" } else { "Issue" };
	let draft = if status.is_some_and(|status| status.draft) { ", draft" } else { "" };
	// GitHub calls a merged pull request closed, which undersells it.
	let state = if issue.is_merged() { "merged" } else { issue.state.as_str() };
	let mut summary = format!("{kind} {state}{draft}, {}.", comment_count(issue.comments));
	let Some(status) = status else {
		return summary;
	};
	if let Some(review) = status.review {
		// Writing to a String can't fail.
		let _ = write!(summary, " {}.", review.label());
	}
	if status.conflicts && issue.is_open() {
		summary.push_str(" Has conflicts.");
	}
	if !status.checks.is_empty() {
		let _ = write!(summary, " Checks: {}.", checks_summary(&status.checks));
	}
	summary
}

/// Puts what can be done with a thread's posts on its keys, its buttons, and its context menu.
fn bind_posts(thread: &Thread, comment_button: Button) {
	let Thread { dialog, list, edit_button, .. } = *thread;
	// Enter or a double-click on a post shows it formatted.
	let opened = thread.clone();
	open_on_enter(dialog, list, move || opened.open_post());
	let opened = thread.clone();
	list.on_item_double_clicked(move |_| opened.open_post());
	// Edit is only for a post the user may edit.
	thread.update_edit_button();
	let moved = thread.clone();
	list.on_selection_changed(move |_| moved.update_edit_button());
	let commented = thread.clone();
	comment_button.on_click(move |_| commented.reply(""));
	let edited = thread.clone();
	edit_button.on_click(move |_| edited.edit());
	bind_post_menu(thread.clone());
}

/// The context menu on a post, and what its choices do.
fn bind_post_menu(thread: Thread) {
	let (list, live_region) = (thread.list, thread.live_region);
	let shown = thread.clone();
	// ListBox has no menu event methods of its own, so the events are bound directly.
	list.bind_internal(EventType::CONTEXT_MENU, move |_| {
		let mut menu = Menu::builder().build();
		menu.append(ID_OPEN_POST, "&Open\tEnter", "Show this post formatted", ItemKind::Normal);
		menu.append(ID_REPLY, "&Reply with quote...", "Comment, quoting this post", ItemKind::Normal);
		if shown.may_edit() {
			menu.append(ID_EDIT, "&Edit...", "Change what this post says", ItemKind::Normal);
		}
		menu.append_separator();
		menu.append(ID_COPY_TEXT, "Copy &text", "Copy this post's text", ItemKind::Normal);
		menu.append(ID_COPY_LINK, "Copy &link", "Copy the link to this post", ItemKind::Normal);
		menu.append(ID_OPEN_IN_BROWSER, "Open in &browser", "Show this post on GitHub", ItemKind::Normal);
		list.popup_menu(&mut menu, None);
		menu.destroy_menu();
	});
	list.bind_internal(EventType::MENU, move |event| {
		let id = event.get_id();
		let Some(post) = thread.selected_post() else {
			return;
		};
		let copy = |text: &str, done: &str| {
			let message = if Clipboard::get().set_text(text) { done } else { "Gitview couldn't copy that." };
			live_region::announce(live_region, message);
		};
		match id {
			ID_OPEN_POST => thread.open_post(),
			ID_REPLY => thread.reply(&post.quote()),
			ID_EDIT => thread.edit(),
			ID_COPY_TEXT => copy(post.text(), "Text copied."),
			ID_COPY_LINK => copy(&post.url, "Link copied."),
			ID_OPEN_IN_BROWSER => {
				live_region::announce(live_region, "Opening post in browser.");
				launch_default_browser(&post.url, BrowserLaunchFlags::Default);
			}
			_ => event.skip(true),
		}
	});
}

#[cfg(test)]
mod tests {
	use super::Editing;

	#[test]
	fn people_edit_their_own_posts_and_those_who_can_push_edit_everyones() {
		let own = Editing { me: Some("trypsynth".to_owned()), everyone: false };
		assert!(own.allows("trypsynth") && own.allows("Trypsynth"));
		assert!(!own.allows("hexxbyte"));
		assert!(Editing { me: None, everyone: true }.allows("hexxbyte"));
		assert!(!Editing::default().allows("hexxbyte"));
	}
}
