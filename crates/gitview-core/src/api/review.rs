//! A pull request's review threads, and writing to them: comments, replies, resolving, and
//! reviews.

use serde::{
	Deserialize, Serialize,
	de::{DeserializeOwned, IgnoredAny},
};

use super::{API_URL, Client, GraphList, GraphNodes, GraphResponse, Owner, owner_and_name};
use crate::{
	Error,
	diff::{CommentRange, Side},
	models::{ChangedFile, PendingReview, PullRequestReview, ReviewComment, ReviewEvent, ReviewThread, ThreadActions},
	page::Kind,
};

const ADD_REVIEW: &str = "mutation($input: AddPullRequestReviewInput!) { \
	addPullRequestReview(input: $input) { clientMutationId } }";
const START_REVIEW: &str = "mutation($input: AddPullRequestReviewInput!) { \
	addPullRequestReview(input: $input) { pullRequestReview { id } } }";
const ADD_THREAD: &str = "mutation($input: AddPullRequestReviewThreadInput!) { \
	addPullRequestReviewThread(input: $input) { clientMutationId } }";
const REPLY: &str = "mutation($input: AddPullRequestReviewThreadReplyInput!) { \
	addPullRequestReviewThreadReply(input: $input) { clientMutationId } }";
const RESOLVE: &str =
	"mutation($input: ResolveReviewThreadInput!) { resolveReviewThread(input: $input) { clientMutationId } }";
const UNRESOLVE: &str = "mutation($input: UnresolveReviewThreadInput!) { \
	unresolveReviewThread(input: $input) { clientMutationId } }";
const SUBMIT: &str = "mutation($input: SubmitPullRequestReviewInput!) { \
	submitPullRequestReview(input: $input) { clientMutationId } }";
const DELETE_COMMENT: &str = "mutation($input: DeletePullRequestReviewCommentInput!) { \
	deletePullRequestReviewComment(input: $input) { clientMutationId } }";
const DISCARD: &str = "mutation($input: DeletePullRequestReviewInput!) { \
	deletePullRequestReview(input: $input) { clientMutationId } }";

#[derive(Serialize)]
struct Input<I> {
	input: I,
}

/// A comment on lines of a file, as a review takes it.
#[derive(Clone, Copy, Serialize)]
struct DraftThread<'a> {
	path: &'a str,
	body: &'a str,
	#[serde(flatten)]
	range: CommentRange,
}

/// A new review: sent at once with `event`, or left pending without one.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddReview<'a> {
	pull_request_id: &'a str,
	#[serde(rename = "commitOID")]
	commit_oid: &'a str,
	#[serde(skip_serializing_if = "Option::is_none")]
	event: Option<ReviewEvent>,
	#[serde(skip_serializing_if = "Option::is_none")]
	body: Option<&'a str>,
	#[serde(skip_serializing_if = "Vec::is_empty")]
	threads: Vec<DraftThread<'a>>,
}

impl<'a> AddReview<'a> {
	/// A new review of `review`'s pull request at its newest commit.
	fn new(
		review: &'a PullRequestReview,
		event: Option<ReviewEvent>,
		body: Option<&'a str>,
		threads: Vec<DraftThread<'a>>,
	) -> Self {
		Self { pull_request_id: &review.id, commit_oid: &review.head_sha, event, body, threads }
	}
}

/// A comment added to a pending review.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AddThread<'a, T> {
	pull_request_review_id: &'a str,
	#[serde(flatten)]
	thread: T,
}

/// A comment on the whole of a file, as a pending review takes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileThread<'a> {
	path: &'a str,
	body: &'a str,
	subject_type: &'static str,
}

impl<'a> FileThread<'a> {
	const fn new(path: &'a str, body: &'a str) -> Self {
		Self { path, body, subject_type: "FILE" }
	}
}

/// A comment on the whole of a file at commit `commit_id`, posted at once.
#[derive(Serialize)]
struct FileComment<'a> {
	body: &'a str,
	commit_id: &'a str,
	path: &'a str,
	subject_type: &'static str,
}

impl<'a> FileComment<'a> {
	const fn new(commit_id: &'a str, path: &'a str, body: &'a str) -> Self {
		Self { body, commit_id, path, subject_type: "file" }
	}
}

/// What GitHub answers when a review starts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartedReview {
	add_pull_request_review: Option<StartedPayload>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StartedPayload {
	pull_request_review: Option<NodeId>,
}

#[derive(Deserialize)]
struct NodeId {
	id: String,
}

impl StartedReview {
	/// The started review's ID.
	fn id(self) -> Option<String> {
		self.add_pull_request_review?.pull_request_review.map(|review| review.id)
	}
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reply<'a> {
	pull_request_review_thread_id: &'a str,
	#[serde(skip_serializing_if = "Option::is_none")]
	pull_request_review_id: Option<&'a str>,
	body: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ThreadId<'a> {
	thread_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Submit<'a> {
	pull_request_review_id: &'a str,
	event: ReviewEvent,
	#[serde(skip_serializing_if = "Option::is_none")]
	body: Option<&'a str>,
}

#[derive(Serialize)]
struct CommentId<'a> {
	id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReviewId<'a> {
	pull_request_review_id: &'a str,
}

/// A pull request's review threads, a page at a time, with the signed-in user's pending review.
/// GitHub only shows a pending review to the one writing it. A thread brings at most a hundred
/// comments.
const REVIEW_QUERY: &str = "query($owner: String!, $name: String!, $number: Int!, $after: String) { \
	repository(owner: $owner, name: $name) { pullRequest(number: $number) { id headRefOid viewerDidAuthor \
	reviews(first: 1, states: [PENDING]) { nodes { id comments { totalCount } } } \
	reviewThreads(first: 100, after: $after) { pageInfo { hasNextPage endCursor } nodes { id path line startLine \
	diffSide isResolved isOutdated subjectType viewerCanReply viewerCanResolve viewerCanUnresolve \
	comments(first: 100) { nodes { id author { login } createdAt bodyHTML state viewerDidAuthor diffHunk } } } } \
	} } }";

#[derive(Serialize)]
struct ReviewVariables<'a> {
	owner: &'a str,
	name: &'a str,
	number: u64,
	after: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewData {
	repository: Option<ReviewRepository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewRepository {
	pull_request: Option<PullNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullNode {
	id: String,
	head_ref_oid: String,
	viewer_did_author: bool,
	reviews: GraphNodes<PendingNode>,
	review_threads: GraphList<Option<ThreadNode>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PendingNode {
	id: String,
	comments: Count,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
	total_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThreadNode {
	id: String,
	path: String,
	line: Option<u32>,
	start_line: Option<u32>,
	diff_side: Side,
	is_resolved: bool,
	is_outdated: bool,
	subject_type: String,
	#[serde(flatten)]
	can: ThreadActions,
	comments: GraphNodes<CommentNode>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentNode {
	id: String,
	author: Option<Owner>,
	created_at: String,
	#[serde(rename = "bodyHTML")]
	body_html: String,
	state: String,
	viewer_did_author: bool,
	diff_hunk: String,
}

impl From<ThreadNode> for ReviewThread {
	fn from(node: ThreadNode) -> Self {
		let comments: Vec<CommentNode> = node.comments.nodes.into_iter().flatten().collect();
		Self {
			id: node.id,
			path: node.path,
			line: node.line,
			side: node.diff_side,
			// GitHub gives a one-line thread a first line too: its only one.
			start_line: node.start_line.filter(|&start| node.line != Some(start)),
			resolved: node.is_resolved,
			outdated: node.is_outdated,
			file_level: node.subject_type == "FILE",
			can: node.can,
			diff_hunk: comments.first().map(|comment| comment.diff_hunk.clone()).unwrap_or_default(),
			comments: comments
				.into_iter()
				.map(|comment| ReviewComment {
					id: comment.id,
					// GitHub's own name for an account that was deleted.
					author: comment.author.map_or_else(|| "ghost".to_owned(), |author| author.login),
					created_at: comment.created_at,
					html: comment.body_html,
					pending: comment.state == "PENDING",
					mine: comment.viewer_did_author,
				})
				.collect(),
		}
	}
}

/// The review `first`, a pull request's first page of threads, describes, with the threads of the
/// pages after it.
fn review_from(first: PullNode, rest: Vec<ThreadNode>) -> PullRequestReview {
	let pending = first
		.reviews
		.nodes
		.into_iter()
		.flatten()
		.next()
		.map(|review| PendingReview { id: review.id, comments: review.comments.total_count });
	PullRequestReview {
		id: first.id,
		head_sha: first.head_ref_oid,
		viewer_is_author: first.viewer_did_author,
		pending,
		threads: first.review_threads.nodes.into_iter().flatten().chain(rest).map(ReviewThread::from).collect(),
	}
}

impl Client {
	/// Pull request `number` of `repo` (`owner/name`)'s review threads, every page of them, and the
	/// signed-in user's pending review.
	pub fn pull_request_review(&self, repo: &str, number: u64) -> Result<PullRequestReview, Error> {
		let (owner, name) = owner_and_name(repo)?;
		let page = |after: Option<&str>| -> Result<PullNode, Error> {
			let data: ReviewData =
				self.graphql(REVIEW_QUERY, ReviewVariables { owner, name, number, after }, "review threads")?;
			data.repository
				.and_then(|repository| repository.pull_request)
				.ok_or_else(|| Error::Graph(format!("GitHub has no pull request {repo}#{number}")))
		};
		let first = page(None)?;
		let mut rest = Vec::new();
		let info = &first.review_threads.page_info;
		let (mut more, mut after) = (info.has_next_page, info.end_cursor.clone());
		while more && let Some(cursor) = after.take() {
			let next = page(Some(&cursor))?.review_threads;
			rest.extend(next.nodes.into_iter().flatten());
			(more, after) = (next.page_info.has_next_page, next.page_info.end_cursor);
		}
		Ok(review_from(first, rest))
	}

	/// Every file pull request `number` of `repo` (`owner/name`) changes, with its patch where
	/// GitHub gives one.
	pub fn pull_request_files(&self, repo: &str, number: u64) -> Result<Vec<ChangedFile>, Error> {
		let mut page = self.fetch_page(&format!("/repos/{repo}/pulls/{number}/files?per_page=100"), Kind::Plain)?;
		self.load_pages(&mut page, usize::MAX)?;
		Ok(page.items)
	}

	/// Posts `body` on `range` of `path` at once, as a review of its own. GitHub refuses this while
	/// the signed-in user has a review pending.
	pub fn add_single_comment(
		&self,
		review: &PullRequestReview,
		path: &str,
		range: CommentRange,
		body: &str,
	) -> Result<(), Error> {
		let input = AddReview::new(review, Some(ReviewEvent::Comment), None, vec![DraftThread { path, body, range }]);
		self.mutate(ADD_REVIEW, input, "single comment")
	}

	/// Adds `body` on `range` of `path` to the signed-in user's pending review, starting one when
	/// there's none.
	pub fn add_review_comment(
		&self,
		review: &PullRequestReview,
		path: &str,
		range: CommentRange,
		body: &str,
	) -> Result<(), Error> {
		let thread = DraftThread { path, body, range };
		review.pending.as_ref().map_or_else(
			|| self.mutate(ADD_REVIEW, AddReview::new(review, None, None, vec![thread]), "new review"),
			|pending| {
				self.mutate(ADD_THREAD, AddThread { pull_request_review_id: &pending.id, thread }, "review comment")
			},
		)
	}

	/// Posts `body` on the whole of `path` in pull request `number` of `repo` (`owner/name`) at
	/// once, at `review`'s newest commit.
	pub fn add_single_file_comment(
		&self,
		repo: &str,
		number: u64,
		review: &PullRequestReview,
		path: &str,
		body: &str,
	) -> Result<(), Error> {
		tracing::info!(what = "single file comment", "changing a review");
		self.authorize(self.agent.post(format!("{API_URL}/repos/{repo}/pulls/{number}/comments")))
			.send_json(FileComment::new(&review.head_sha, path, body))?;
		Ok(())
	}

	/// Adds `body` on the whole of `path` to the signed-in user's pending review, starting one when
	/// there's none.
	pub fn add_review_file_comment(&self, review: &PullRequestReview, path: &str, body: &str) -> Result<(), Error> {
		let review_id = match &review.pending {
			Some(pending) => pending.id.clone(),
			None => self.start_review(review)?,
		};
		let input = AddThread { pull_request_review_id: &review_id, thread: FileThread::new(path, body) };
		self.mutate(ADD_THREAD, input, "review file comment")
	}

	/// Starts a pending review of `review`'s pull request at its newest commit, and returns its ID.
	fn start_review(&self, review: &PullRequestReview) -> Result<String, Error> {
		let input = AddReview::new(review, None, None, Vec::new());
		let started: StartedReview = self.mutate_for(START_REVIEW, input, "new review")?;
		started.id().ok_or_else(|| Error::Graph("GitHub started no review".to_owned()))
	}

	/// Replies `body` to thread `thread_id` of `review`, in its pending review when it has one.
	pub fn reply_to_thread(&self, review: &PullRequestReview, thread_id: &str, body: &str) -> Result<(), Error> {
		let input = Reply {
			pull_request_review_thread_id: thread_id,
			pull_request_review_id: review.pending.as_ref().map(|pending| pending.id.as_str()),
			body,
		};
		self.mutate(REPLY, input, "reply")
	}

	pub fn set_thread_resolved(&self, thread_id: &str, resolved: bool) -> Result<(), Error> {
		let (mutation, what) = if resolved { (RESOLVE, "resolve") } else { (UNRESOLVE, "unresolve") };
		self.mutate(mutation, ThreadId { thread_id }, what)
	}

	/// Sends the signed-in user's pending review, or a new one without comments, as `event`, with
	/// `body` as its summary when it isn't empty.
	pub fn submit_review(&self, review: &PullRequestReview, event: ReviewEvent, body: &str) -> Result<(), Error> {
		let body = Some(body.trim()).filter(|body| !body.is_empty());
		review.pending.as_ref().map_or_else(
			|| self.mutate(ADD_REVIEW, AddReview::new(review, Some(event), body, Vec::new()), "review"),
			|pending| self.mutate(SUBMIT, Submit { pull_request_review_id: &pending.id, event, body }, "submit review"),
		)
	}

	/// Deletes review comment `comment_id`, such as one in a pending review.
	pub fn delete_review_comment(&self, comment_id: &str) -> Result<(), Error> {
		self.mutate(DELETE_COMMENT, CommentId { id: comment_id }, "delete comment")
	}

	/// Deletes the pending review `review_id` with its comments.
	pub fn discard_review(&self, review_id: &str) -> Result<(), Error> {
		self.mutate(DISCARD, ReviewId { pull_request_review_id: review_id }, "discard review")
	}

	/// Runs `mutation` with `input`, failing with the first error GitHub gives. `what` names it in
	/// the log.
	fn mutate(&self, mutation: &str, input: impl Serialize, what: &str) -> Result<(), Error> {
		self.mutate_for::<IgnoredAny>(mutation, input, what).map(|_| ())
	}

	/// Runs `mutation` with `input`, and returns GitHub's answer, failing with the first error it
	/// gives. `what` names it in the log.
	fn mutate_for<D: DeserializeOwned>(&self, mutation: &str, input: impl Serialize, what: &str) -> Result<D, Error> {
		tracing::info!(what, "changing a review");
		let response: GraphResponse<D> = self.ask_graphql(mutation, Input { input }, what)?;
		match (response.errors.into_iter().next(), response.data) {
			(Some(error), _) => Err(Error::Graph(error.message)),
			(None, Some(data)) => Ok(data),
			(None, None) => Err(Error::Graph(format!("GitHub answered the {what} with nothing"))),
		}
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::{
		AddReview, AddThread, DraftThread, FileComment, FileThread, PullNode, Reply, ReviewEvent, StartedReview,
		Submit, review_from,
	};
	use crate::diff::{CommentRange, Side};

	#[test]
	fn review_writes_use_githubs_input_names() {
		let range = CommentRange { line: 14, side: Side::Right, start_line: Some(12), start_side: Some(Side::Left) };
		let thread = || DraftThread { path: "src/lib.rs", body: "Use a match.", range };
		let single = AddReview {
			pull_request_id: "PR_1",
			commit_oid: "abc123",
			event: Some(ReviewEvent::Comment),
			body: None,
			threads: vec![thread()],
		};
		assert_eq!(
			serde_json::to_value(single).unwrap(),
			json!({ "pullRequestId": "PR_1", "commitOID": "abc123", "event": "COMMENT", "threads": [
				{ "path": "src/lib.rs", "body": "Use a match.", "line": 14, "side": "RIGHT", "startLine": 12, "startSide": "LEFT" }
			] })
		);
		let added = AddThread { pull_request_review_id: "PRR_9", thread: thread() };
		assert_eq!(
			serde_json::to_value(added).unwrap(),
			json!({ "pullRequestReviewId": "PRR_9", "path": "src/lib.rs", "body": "Use a match.", "line": 14,
				"side": "RIGHT", "startLine": 12, "startSide": "LEFT" })
		);
		let reply = Reply { pull_request_review_thread_id: "T_1", pull_request_review_id: None, body: "Done." };
		assert_eq!(
			serde_json::to_value(reply).unwrap(),
			json!({ "pullRequestReviewThreadId": "T_1", "body": "Done." })
		);
		let pending_reply =
			Reply { pull_request_review_thread_id: "T_1", pull_request_review_id: Some("PRR_9"), body: "Done." };
		assert_eq!(
			serde_json::to_value(pending_reply).unwrap(),
			json!({ "pullRequestReviewThreadId": "T_1", "pullRequestReviewId": "PRR_9", "body": "Done." })
		);
		let submit =
			Submit { pull_request_review_id: "PRR_9", event: ReviewEvent::RequestChanges, body: Some("Nearly.") };
		assert_eq!(
			serde_json::to_value(submit).unwrap(),
			json!({ "pullRequestReviewId": "PRR_9", "event": "REQUEST_CHANGES", "body": "Nearly." })
		);
		let new_review = AddReview {
			pull_request_id: "PR_1",
			commit_oid: "abc123",
			event: Some(ReviewEvent::Approve),
			body: None,
			threads: Vec::new(),
		};
		assert_eq!(
			serde_json::to_value(new_review).unwrap(),
			json!({ "pullRequestId": "PR_1", "commitOID": "abc123", "event": "APPROVE" })
		);
	}

	#[test]
	fn file_comments_target_the_whole_file() {
		let thread = AddThread { pull_request_review_id: "PRR_9", thread: FileThread::new("README.md", "Fine.") };
		assert_eq!(
			serde_json::to_value(thread).unwrap(),
			json!({ "pullRequestReviewId": "PRR_9", "path": "README.md", "body": "Fine.", "subjectType": "FILE" })
		);
		assert_eq!(
			serde_json::to_value(FileComment::new("abc123", "README.md", "Fine.")).unwrap(),
			json!({ "body": "Fine.", "commit_id": "abc123", "path": "README.md", "subject_type": "file" })
		);
	}

	#[test]
	fn a_started_review_gives_its_id() {
		let started: StartedReview =
			serde_json::from_str(r#"{ "addPullRequestReview": { "pullRequestReview": { "id": "PRR_1" } } }"#).unwrap();
		assert_eq!(started.id().as_deref(), Some("PRR_1"));
		let refused: StartedReview = serde_json::from_str(r#"{ "addPullRequestReview": null }"#).unwrap();
		assert_eq!(refused.id(), None);
	}

	/// A page of a fictional pull request: a pending review, a thread over two lines, a resolved
	/// outdated one that GitHub still places, a file-level one, and one by a deleted account.
	const PULL: &str = r#"{
		"id": "PR_1", "headRefOid": "abc123", "viewerDidAuthor": false,
		"reviews": { "nodes": [ { "id": "PRR_9", "comments": { "totalCount": 2 } } ] },
		"reviewThreads": {
			"pageInfo": { "hasNextPage": false, "endCursor": null },
			"nodes": [
				{
					"id": "T_1", "path": "src/lib.rs", "line": 14, "startLine": 12,
					"diffSide": "RIGHT", "isResolved": false, "isOutdated": false,
					"subjectType": "LINE", "viewerCanReply": true, "viewerCanResolve": true, "viewerCanUnresolve": false,
					"comments": { "nodes": [
						{ "id": "C_1", "author": { "login": "reviewer" }, "createdAt": "2026-03-01T10:00:00Z",
						  "bodyHTML": "<p>Use a match.</p>",
						  "state": "SUBMITTED", "viewerDidAuthor": false, "diffHunk": "@@ -10,3 +10,5 @@\n-a\n+b" },
						{ "id": "C_2", "author": { "login": "me" }, "createdAt": "2026-03-02T10:00:00Z",
						  "bodyHTML": "<p>Done.</p>",
						  "state": "PENDING", "viewerDidAuthor": true, "diffHunk": "@@ -10,3 +10,5 @@\n-a\n+b" }
					] }
				},
				{
					"id": "T_2", "path": "src/lib.rs", "line": 30, "startLine": 30,
					"diffSide": "RIGHT", "isResolved": true, "isOutdated": true,
					"subjectType": "LINE", "viewerCanReply": true, "viewerCanResolve": false, "viewerCanUnresolve": true,
					"comments": { "nodes": [
						{ "id": "C_3", "author": null, "createdAt": "2026-03-03T10:00:00Z",
						  "bodyHTML": "<p>Typo.</p>",
						  "state": "SUBMITTED", "viewerDidAuthor": false, "diffHunk": "@@ -20,2 +20,2 @@\n+c" }
					] }
				},
				{
					"id": "T_3", "path": "README.md", "line": null, "startLine": null,
					"diffSide": "RIGHT", "isResolved": false, "isOutdated": false,
					"subjectType": "FILE", "viewerCanReply": false, "viewerCanResolve": false, "viewerCanUnresolve": false,
					"comments": { "nodes": [] }
				}
			]
		}
	}"#;

	#[test]
	fn a_review_reads_its_threads_and_pending_review() {
		let pull: PullNode = serde_json::from_str(PULL).unwrap();
		let review = review_from(pull, Vec::new());
		assert_eq!(review.id, "PR_1");
		assert_eq!(review.head_sha, "abc123");
		assert!(!review.viewer_is_author);
		let pending = review.pending.as_ref().unwrap();
		assert_eq!((pending.id.as_str(), pending.comments), ("PRR_9", 2));

		let [multi, outdated, file] = review.threads.as_slice() else { panic!("three threads: {:?}", review.threads) };
		assert_eq!((multi.id.as_str(), multi.path.as_str()), ("T_1", "src/lib.rs"));
		assert_eq!((multi.line, multi.side), (Some(14), Side::Right));
		assert_eq!(multi.start_line, Some(12));
		assert!(!multi.resolved && !multi.outdated && !multi.file_level);
		assert!(multi.can.reply && multi.can.resolve && !multi.can.unresolve);
		assert_eq!(multi.diff_hunk, "@@ -10,3 +10,5 @@\n-a\n+b");
		let [first, reply] = multi.comments.as_slice() else { panic!("two comments") };
		assert_eq!(
			(first.id.as_str(), first.author.as_str(), first.html.as_str()),
			("C_1", "reviewer", "<p>Use a match.</p>")
		);
		assert_eq!(first.created_at, "2026-03-01T10:00:00Z");
		assert!(!first.pending && !first.mine);
		assert!(reply.pending && reply.mine);

		assert_eq!((outdated.line, outdated.start_line), (Some(30), None), "one line");
		assert!(outdated.resolved && outdated.outdated && outdated.can.unresolve);
		assert_eq!(outdated.comments[0].author, "ghost", "a deleted account");

		assert!(file.file_level);
		assert_eq!((file.line, file.diff_hunk.as_str()), (None, ""));
	}
}
