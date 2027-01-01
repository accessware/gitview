//! Opening an issue, and editing what's already in a thread: an issue or pull request's title and
//! description, or a comment.

use std::sync::Arc;

use gitview_core::{
	Client,
	models::{Comment, Issue},
};
use wx_utils::tasks::{background_blocking, spawn_for};
use wxdragon::prelude::*;

use super::comment::{Ask, Draft, Mentions, SuggestionButton, write_until_sent};
use crate::ui::notice;

const COULD_NOT_EDIT: &str = "Could Not Edit";

/// Asks for an issue's title and description and opens it in `repo` (`owner/name`), then hands the
/// new issue to `done`. Typing `@` suggests the people who contribute to the repository, and then
/// whoever GitHub finds.
pub fn new_issue<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	done: impl FnOnce(Issue) + 'static,
) {
	let contributors = {
		let (client, repo) = (Arc::clone(&client), repo.clone());
		background_blocking(move || client.contributors(&repo))
	};
	spawn_for(&parent, async move {
		// Without them, as in an empty repository, the suggestions are whoever GitHub finds.
		let people = contributors
			.await
			.inspect_err(|error| tracing::debug!(%error, "couldn't load contributors to suggest"))
			.unwrap_or_default();
		let people = people.into_iter().map(|user| user.login).collect();
		let mentions = Mentions::new(Arc::clone(&client), people).await;
		let ask = ask(format!("New Issue in {repo}"), "&Description (Ctrl+Enter creates the issue):", "C&reate");
		let draft = Draft { title: Some(String::new()), body: String::new() };
		let send = move |client: &Client, draft: &Draft| {
			client.create_issue(&repo, draft.title.as_deref().unwrap_or_default(), &draft.body)
		};
		if let Some(issue) =
			write_until_sent(&parent, &client, &ask, draft, &mentions, "Could Not Create Issue", send).await
		{
			done(issue);
		}
	});
}

/// Edits the title and description of issue or pull request `number` in `repo` (`owner/name`),
/// then hands it to `done` as GitHub has it. Typing `@` suggests `people` first.
pub fn edit_issue<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	number: u64,
	people: Vec<String>,
	done: impl FnOnce(Issue) + 'static,
) {
	// Read afresh, so a change made since the thread was opened isn't undone.
	let current = {
		let (client, repo) = (Arc::clone(&client), repo.clone());
		background_blocking(move || client.issue(&repo, number))
	};
	spawn_for(&parent, async move {
		let issue = match current.await {
			Ok(issue) => issue,
			Err(error) => {
				notice::error(&parent, error, COULD_NOT_EDIT);
				return;
			}
		};
		let mentions = Mentions::new(Arc::clone(&client), people).await;
		let kind = if issue.is_pull_request() { "Pull Request" } else { "Issue" };
		let ask = ask(format!("Edit {kind} #{number}"), "&Description (Ctrl+Enter saves):", "&Save");
		let draft = Draft { title: Some(issue.title), body: issue.body.unwrap_or_default() };
		let send = move |client: &Client, draft: &Draft| {
			client.edit_issue(&repo, number, draft.title.as_deref().unwrap_or_default(), &draft.body)
		};
		if let Some(issue) = write_until_sent(&parent, &client, &ask, draft, &mentions, COULD_NOT_EDIT, send).await {
			done(issue);
		}
	});
}

/// Edits comment `id` on issue or pull request `number` in `repo` (`owner/name`), then hands it to
/// `done` as GitHub has it. Typing `@` suggests `people` first.
pub fn edit_comment<P: WxWidget + WxEvtHandler + Copy + 'static>(
	parent: P,
	client: Arc<Client>,
	repo: String,
	number: u64,
	id: u64,
	people: Vec<String>,
	done: impl FnOnce(Comment) + 'static,
) {
	// Read afresh, as for an issue.
	let current = {
		let (client, repo) = (Arc::clone(&client), repo.clone());
		background_blocking(move || client.comment(&repo, id))
	};
	spawn_for(&parent, async move {
		let comment = match current.await {
			Ok(comment) => comment,
			Err(error) => {
				notice::error(&parent, error, COULD_NOT_EDIT);
				return;
			}
		};
		let mentions = Mentions::new(Arc::clone(&client), people).await;
		let ask = ask(format!("Edit Comment on #{number}"), "&Comment (Ctrl+Enter saves):", "&Save");
		let draft = Draft { title: None, body: comment.body.unwrap_or_default() };
		let send = move |client: &Client, draft: &Draft| client.edit_comment(&repo, id, &draft.body);
		if let Some(comment) = write_until_sent(&parent, &client, &ask, draft, &mentions, COULD_NOT_EDIT, send).await {
			done(comment);
		}
	});
}

/// A writing window with one button to send.
fn ask(title: String, label: &'static str, send: &'static str) -> Ask {
	Ask { title, label, sends: vec![send], suggestion: SuggestionButton::Hidden }
}
