//! What the mobile apps see of the core, through uniffi.
//!
//! The models stay as GitHub sends them;
//! here each is flattened into a record that reads well from Kotlin and Swift, and every list
//! GitHub pages through becomes a feed object that hands out one page at a time.

// Uniffi hands every argument over owned, and a binding has no use for must_use.
#![allow(clippy::needless_pass_by_value, clippy::must_use_candidate)]

use std::{
	path::Path,
	sync::{Arc, Mutex},
};

use crate::{
	Client, Cursor, Error, Page, auth,
	html_text::html_to_text,
	models::{self, IssueKind, IssueState, RepositoryKind, RepositoryOrder, SearchOrder, StarredOrder},
};

/// Why something asked of GitHub failed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum GitviewError {
	/// GitHub no longer accepts the saved sign-in, so the app should sign in again.
	#[error("GitHub no longer accepts the saved sign-in")]
	Unauthorized,
	/// What was asked for doesn't exist, or the sign-in can't see it.
	#[error("GitHub couldn't find that")]
	NotFound,
	/// The organization limits what third-party apps can see, and hasn't approved Gitview.
	#[error("{organization} only lets apps it has approved see this")]
	Restricted { organization: String },
	/// The sign-in lacks the `user` scope that editing the profile takes.
	#[error("the sign-in does not allow editing your profile")]
	NeedsProfileAccess,
	/// The sign-in lacks the `workflow` scope that merging changes to workflow files takes.
	#[error("the sign-in does not allow merging changes to workflow files")]
	NeedsWorkflowAccess,
	#[error("sign-in was cancelled")]
	Cancelled,
	#[error("the sign-in code expired, try again")]
	CodeExpired,
	#[error("sign-in was denied on GitHub")]
	AccessDenied,
	/// Anything else, with what went wrong as a sentence for the user.
	#[error("{reason}")]
	Other { reason: String },
}

impl From<Error> for GitviewError {
	fn from(error: Error) -> Self {
		if error.is_not_found() {
			return Self::NotFound;
		}
		match error {
			Error::Unauthorized => Self::Unauthorized,
			Error::Restricted(organization) => Self::Restricted { organization },
			Error::NeedsProfileAccess => Self::NeedsProfileAccess,
			Error::NeedsWorkflowAccess(_) => Self::NeedsWorkflowAccess,
			Error::Cancelled => Self::Cancelled,
			Error::CodeExpired => Self::CodeExpired,
			Error::AccessDenied => Self::AccessDenied,
			other => Self::Other { reason: other.to_string() },
		}
	}
}

/// The plain text of GitHub's HTML rendering of a body, as a screen reader should hear it.
#[uniffi::export]
#[must_use]
pub fn plain_text(html: String) -> String {
	html_to_text(&html)
}

// Sign-in

/// What the user enters on GitHub to sign Gitview in.
#[derive(uniffi::Record)]
pub struct DeviceCode {
	pub device_code: String,
	pub user_code: String,
	pub verification_uri: String,
	pub expires_in: u64,
	pub interval: u64,
}

impl From<auth::DeviceCode> for DeviceCode {
	fn from(code: auth::DeviceCode) -> Self {
		Self {
			device_code: code.device_code,
			user_code: code.user_code,
			verification_uri: code.verification_uri,
			expires_in: code.expires_in,
			interval: code.interval,
		}
	}
}

/// Asks GitHub for a code to sign in with.
#[uniffi::export]
pub fn request_device_code() -> Result<DeviceCode, GitviewError> {
	Ok(auth::request_device_code()?.into())
}

/// What GitHub says when asked whether the user has entered the code yet.
#[derive(uniffi::Enum)]
pub enum TokenPoll {
	/// They have, and this is the token it signs in with.
	Token { token: String },
	/// Not yet, or GitHub couldn't be reached to ask.
	Pending,
	/// Not yet, and asking this often is too often: wait 5 seconds longer between polls from now on.
	SlowDown,
}

/// Asks GitHub once whether the user has entered `code`. The app polls with this at the code's
/// interval, and again as soon as the user comes back to it, rather than waiting out the interval.
#[uniffi::export]
pub fn poll_token(code: DeviceCode) -> Result<TokenPoll, GitviewError> {
	let code = auth::DeviceCode {
		device_code: code.device_code,
		user_code: code.user_code,
		verification_uri: code.verification_uri,
		expires_in: code.expires_in,
		interval: code.interval,
	};
	Ok(match auth::poll_token(&code)? {
		auth::Poll::Token(token) => TokenPoll::Token { token },
		auth::Poll::Pending => TokenPoll::Pending,
		auth::Poll::SlowDown => TokenPoll::SlowDown,
	})
}
// Choices a view offers

#[derive(Clone, Copy, uniffi::Enum)]
pub enum RepositoryFilter {
	All,
	Owned,
	Public,
	Private,
}

impl From<RepositoryFilter> for RepositoryKind {
	fn from(filter: RepositoryFilter) -> Self {
		match filter {
			RepositoryFilter::All => Self::All,
			RepositoryFilter::Owned => Self::Owned,
			RepositoryFilter::Public => Self::Public,
			RepositoryFilter::Private => Self::Private,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum RepositorySort {
	Updated,
	Pushed,
	Created,
	Name,
}

impl From<RepositorySort> for RepositoryOrder {
	fn from(sort: RepositorySort) -> Self {
		match sort {
			RepositorySort::Updated => Self::Updated,
			RepositorySort::Pushed => Self::Pushed,
			RepositorySort::Created => Self::Created,
			RepositorySort::Name => Self::Name,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum StarredSort {
	Starred,
	Updated,
}

impl From<StarredSort> for StarredOrder {
	fn from(sort: StarredSort) -> Self {
		match sort {
			StarredSort::Starred => Self::Starred,
			StarredSort::Updated => Self::Updated,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum SearchSort {
	Updated,
	Opened,
	Comments,
}

impl From<SearchSort> for SearchOrder {
	fn from(sort: SearchSort) -> Self {
		match sort {
			SearchSort::Updated => Self::Updated,
			SearchSort::Opened => Self::Created,
			SearchSort::Comments => Self::Comments,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum StateFilter {
	Open,
	Closed,
	All,
}

impl From<StateFilter> for IssueState {
	fn from(filter: StateFilter) -> Self {
		match filter {
			StateFilter::Open => Self::Open,
			StateFilter::Closed => Self::Closed,
			StateFilter::All => Self::All,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum KindFilter {
	Both,
	Issues,
	PullRequests,
}

impl From<KindFilter> for IssueKind {
	fn from(filter: KindFilter) -> Self {
		match filter {
			KindFilter::Both => Self::Both,
			KindFilter::Issues => Self::Issues,
			KindFilter::PullRequests => Self::PullRequests,
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum CloseAs {
	Completed,
	NotPlanned,
	/// A duplicate of the issue with this number, in the same repository.
	Duplicate {
		number: u64,
	},
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum MergeMethod {
	Merge,
	Squash,
	Rebase,
}

impl From<MergeMethod> for models::MergeMethod {
	fn from(method: MergeMethod) -> Self {
		match method {
			MergeMethod::Merge => Self::Merge,
			MergeMethod::Squash => Self::Squash,
			MergeMethod::Rebase => Self::Rebase,
		}
	}
}

impl From<models::MergeMethod> for MergeMethod {
	fn from(method: models::MergeMethod) -> Self {
		match method {
			models::MergeMethod::Merge => Self::Merge,
			models::MergeMethod::Squash => Self::Squash,
			models::MergeMethod::Rebase => Self::Rebase,
		}
	}
}

// Records

#[derive(uniffi::Record)]
pub struct Person {
	pub login: String,
	pub name: Option<String>,
	pub organization: bool,
}

impl From<models::User> for Person {
	fn from(user: models::User) -> Self {
		Self { organization: user.is_organization(), login: user.login, name: user.name }
	}
}

#[derive(uniffi::Record)]
pub struct UserProfile {
	pub login: String,
	pub name: Option<String>,
	pub organization: bool,
	pub bio: Option<String>,
	pub company: Option<String>,
	pub location: Option<String>,
	pub blog: Option<String>,
	pub html_url: String,
	pub followers: u64,
	pub following: u64,
	pub public_repos: u64,
	pub created_at: String,
}

impl From<models::UserProfile> for UserProfile {
	fn from(user: models::UserProfile) -> Self {
		Self {
			organization: user.is_organization(),
			login: user.login,
			name: user.name,
			bio: user.bio,
			company: user.company,
			location: user.location,
			blog: user.blog,
			html_url: user.html_url,
			followers: user.followers,
			following: user.following,
			public_repos: user.public_repos,
			created_at: user.created_at,
		}
	}
}

/// The signed-in user's own profile, as Edit Profile shows and saves it.
#[derive(uniffi::Record)]
pub struct Profile {
	pub login: String,
	pub name: String,
	pub email: Option<String>,
	pub bio: String,
	pub blog: String,
	pub company: String,
	pub location: String,
	pub hireable: bool,
}

impl From<models::Profile> for Profile {
	fn from(profile: models::Profile) -> Self {
		Self {
			login: profile.login,
			name: profile.name.unwrap_or_default(),
			email: profile.email,
			bio: profile.bio.unwrap_or_default(),
			blog: profile.blog.unwrap_or_default(),
			company: profile.company.unwrap_or_default(),
			location: profile.location.unwrap_or_default(),
			hireable: profile.hireable.unwrap_or_default(),
		}
	}
}

#[derive(uniffi::Record)]
pub struct Repository {
	pub full_name: String,
	pub html_url: String,
	pub description: Option<String>,
	pub private: bool,
	pub fork: bool,
	pub archived: bool,
	pub default_branch: String,
	pub stars: u64,
	pub forks: u64,
	pub open_issues: u64,
	/// The language most of it is written in, when GitHub can tell.
	pub language: Option<String>,
}

impl From<models::Repository> for Repository {
	fn from(repository: models::Repository) -> Self {
		Self {
			full_name: repository.full_name,
			html_url: repository.html_url,
			description: repository.description,
			private: repository.private,
			fork: repository.fork,
			archived: repository.archived,
			default_branch: repository.default_branch,
			stars: repository.stargazers_count,
			forks: repository.forks_count,
			open_issues: repository.open_issues_count,
			language: repository.language,
		}
	}
}

/// An issue or a pull request.
#[derive(uniffi::Record)]
pub struct Issue {
	pub id: u64,
	pub number: u64,
	/// The `owner/name` it's in, when the list it came from says.
	pub repository: Option<String>,
	pub title: String,
	pub open: bool,
	pub pull_request: bool,
	pub merged: bool,
	/// How a closed one ended: `completed`, `not planned`, `duplicate`, `merged` or `closed`.
	/// Empty while it's open.
	pub ending: String,
	pub author: String,
	pub body_html: String,
	/// The markdown as written, for quoting in a reply.
	pub body: String,
	pub comments: u64,
	pub created_at: String,
	pub html_url: String,
}

impl From<models::Issue> for Issue {
	fn from(issue: models::Issue) -> Self {
		let ending = if issue.is_open() {
			String::new()
		} else if issue.is_pull_request() {
			if issue.is_merged() { "merged".to_owned() } else { "closed".to_owned() }
		} else {
			issue.state_reason.as_deref().unwrap_or("closed").replace('_', " ")
		};
		Self {
			id: issue.id,
			number: issue.number,
			repository: issue.repository().map(str::to_owned),
			open: issue.is_open(),
			pull_request: issue.is_pull_request(),
			merged: issue.is_merged(),
			ending,
			body_html: body_html(issue.body_html.as_deref(), issue.body.as_deref()),
			body: issue.body.unwrap_or_default().trim().to_owned(),
			title: issue.title,
			author: issue.user.login,
			comments: issue.comments,
			created_at: issue.created_at,
			html_url: issue.html_url,
		}
	}
}

#[derive(uniffi::Record)]
pub struct Comment {
	pub author: String,
	pub body_html: String,
	pub body: String,
	pub created_at: String,
	pub html_url: String,
}

impl From<models::Comment> for Comment {
	fn from(comment: models::Comment) -> Self {
		Self {
			body_html: body_html(comment.body_html.as_deref(), comment.body.as_deref()),
			body: comment.body.unwrap_or_default().trim().to_owned(),
			author: comment.user.login,
			created_at: comment.created_at,
			html_url: comment.html_url,
		}
	}
}

#[derive(uniffi::Record)]
pub struct Notification {
	pub id: String,
	pub unread: bool,
	/// Why the user got it, in words, such as `you were mentioned`.
	pub reason: String,
	pub title: String,
	/// What it's about, such as `Issue`, `PullRequest` or `Release`.
	pub kind: String,
	pub repository: String,
	/// The issue or pull request number, when it's about one.
	pub number: Option<u64>,
	pub pull_request: bool,
	/// Its page on GitHub, for an issue or pull request. Other kinds say where theirs is once
	/// [fetched](GitviewClient::subject).
	pub html_url: Option<String>,
	/// Where the API keeps what it's about.
	pub subject_url: Option<String>,
}

impl From<models::Notification> for Notification {
	fn from(notification: models::Notification) -> Self {
		Self {
			number: notification.issue_number(),
			pull_request: notification.is_pull_request(),
			html_url: notification.issue_url(),
			reason: notification.reason_text(),
			id: notification.id,
			unread: notification.unread,
			title: notification.subject.title,
			kind: notification.subject.kind,
			repository: notification.repository.full_name,
			subject_url: notification.subject.url,
		}
	}
}

/// What a notification points at when it is not an issue or a pull request, such as a release.
#[derive(uniffi::Record)]
pub struct Subject {
	pub heading: String,
	pub body_html: String,
	pub html_url: Option<String>,
}

#[derive(uniffi::Record)]
pub struct Commit {
	pub sha: String,
	pub short_sha: String,
	pub html_url: String,
	pub summary: String,
	pub description: String,
	/// The author's GitHub login, or their name from git when GitHub doesn't know them.
	pub author: String,
	pub author_name: String,
	pub author_login: Option<String>,
	pub committer_name: String,
	pub committer_login: Option<String>,
	pub committed_by_someone_else: bool,
	/// When the change was written, which a rebase keeps.
	pub date: String,
	/// When it was committed, which can be later, as when someone else applied it.
	pub committer_date: String,
	pub parents: Vec<String>,
	/// `passed`, `failed` or `running`, or `None` without checks.
	pub checks: Option<String>,
	pub verified: Option<bool>,
	pub verification_reason: Option<String>,
}

impl From<models::Commit> for Commit {
	fn from(commit: models::Commit) -> Self {
		let verification = commit.commit.verification.as_ref();
		Self {
			short_sha: commit.short_sha().to_owned(),
			summary: commit.summary().to_owned(),
			description: commit.description().to_owned(),
			author: commit.author_name().to_owned(),
			author_login: commit.author_login().map(str::to_owned),
			committer_login: commit.committer_login().map(str::to_owned),
			committed_by_someone_else: commit.committed_by_someone_else(),
			checks: commit.checks().map(str::to_owned),
			verified: verification.map(|verification| verification.verified),
			verification_reason: verification.map(|verification| verification.reason.clone()),
			parents: commit.parents.iter().map(|parent| parent.sha.clone()).collect(),
			author_name: commit.commit.author.name,
			committer_name: commit.commit.committer.name,
			date: commit.commit.author.date,
			committer_date: commit.commit.committer.date,
			sha: commit.sha,
			html_url: commit.html_url,
		}
	}
}

#[derive(uniffi::Record)]
pub struct ChangedFile {
	pub filename: String,
	pub status: String,
	pub additions: u64,
	pub deletions: u64,
	pub previous_filename: Option<String>,
	pub patch: Option<String>,
}

#[derive(uniffi::Record)]
pub struct CommitDetails {
	pub commit: Commit,
	pub additions: u64,
	pub deletions: u64,
	pub files: Vec<ChangedFile>,
}

impl From<models::CommitDetails> for CommitDetails {
	fn from(details: models::CommitDetails) -> Self {
		Self {
			commit: details.commit.into(),
			additions: details.stats.additions,
			deletions: details.stats.deletions,
			files: details
				.files
				.into_iter()
				.map(|file| ChangedFile {
					filename: file.filename,
					status: file.status,
					additions: file.additions,
					deletions: file.deletions,
					previous_filename: file.previous_filename,
					patch: file.patch,
				})
				.collect(),
		}
	}
}

#[derive(Clone, Copy, uniffi::Enum)]
pub enum CheckResult {
	Failed,
	Running,
	Waiting,
	Passed,
	Cancelled,
	Skipped,
	Neutral,
}

impl From<models::CheckResult> for CheckResult {
	fn from(result: models::CheckResult) -> Self {
		match result {
			models::CheckResult::Failed => Self::Failed,
			models::CheckResult::Running => Self::Running,
			models::CheckResult::Waiting => Self::Waiting,
			models::CheckResult::Passed => Self::Passed,
			models::CheckResult::Cancelled => Self::Cancelled,
			models::CheckResult::Skipped => Self::Skipped,
			models::CheckResult::Neutral => Self::Neutral,
		}
	}
}

/// One check on a commit, failures first in any list of them.
#[derive(uniffi::Record)]
pub struct Check {
	pub name: String,
	pub result: CheckResult,
	/// How it went, such as `failed` or `passed`.
	pub label: String,
	pub started: Option<String>,
	pub finished: Option<String>,
	pub url: Option<String>,
}

impl From<models::Check> for Check {
	fn from(check: models::Check) -> Self {
		Self {
			label: check.result.label().to_owned(),
			result: check.result.into(),
			name: check.name,
			started: check.started,
			finished: check.finished,
			url: check.url,
		}
	}
}

#[derive(uniffi::Record)]
pub struct PullRequestSummary {
	pub number: u64,
	pub title: String,
	/// `open`, `closed` or `merged`.
	pub state: String,
	pub url: String,
}

#[derive(uniffi::Record)]
pub struct CommitActivity {
	pub pull_requests: Vec<PullRequestSummary>,
	pub checks: Vec<Check>,
}

/// What merging a pull request takes and allows. Merging sends it back, so that only the commit
/// seen here is merged.
#[derive(uniffi::Record)]
pub struct MergeInfo {
	pub open: bool,
	pub allowed: bool,
	pub methods: Vec<MergeMethod>,
	pub emails: Vec<String>,
	pub title: String,
	pub id: String,
	pub head_owner: String,
	pub head_branch: String,
	pub head_sha: String,
	pub from_fork: bool,
}

impl From<models::MergeInfo> for MergeInfo {
	fn from(merge: models::MergeInfo) -> Self {
		Self {
			open: merge.open,
			allowed: merge.allowed,
			methods: merge.methods.into_iter().map(Into::into).collect(),
			emails: merge.emails,
			title: merge.title,
			id: merge.id,
			head_owner: merge.head_owner,
			head_branch: merge.head_branch,
			head_sha: merge.head_sha,
			from_fork: merge.from_fork,
		}
	}
}

impl From<MergeInfo> for models::MergeInfo {
	fn from(merge: MergeInfo) -> Self {
		Self {
			open: merge.open,
			allowed: merge.allowed,
			methods: merge.methods.into_iter().map(Into::into).collect(),
			emails: merge.emails,
			title: merge.title,
			id: merge.id,
			head_owner: merge.head_owner,
			head_branch: merge.head_branch,
			head_sha: merge.head_sha,
			from_fork: merge.from_fork,
		}
	}
}

#[derive(uniffi::Record)]
pub struct PullRequestStatus {
	pub draft: bool,
	/// `Approved`, `Changes requested` or `Review required`, when the repository asks for reviews.
	pub review: Option<String>,
	pub conflicts: bool,
	pub checks: Vec<Check>,
	pub merge: MergeInfo,
}

impl From<models::PullRequestStatus> for PullRequestStatus {
	fn from(status: models::PullRequestStatus) -> Self {
		Self {
			draft: status.draft,
			review: status.review.map(|review| review.label().to_owned()),
			conflicts: status.conflicts,
			checks: status.checks.into_iter().map(Into::into).collect(),
			merge: status.merge.into(),
		}
	}
}

#[derive(uniffi::Record)]
pub struct Asset {
	pub id: u64,
	pub name: String,
	pub size: u64,
	pub download_count: u64,
	/// Its address in the API, which [`GitviewClient::download`] takes.
	pub url: String,
}

#[derive(uniffi::Record)]
pub struct Release {
	pub id: u64,
	pub tag_name: String,
	/// Its title, or its tag when it has none.
	pub title: String,
	pub prerelease: bool,
	pub draft: bool,
	pub published_at: Option<String>,
	pub html_url: String,
	pub body_html: String,
	pub assets: Vec<Asset>,
	pub zipball_url: Option<String>,
	pub tarball_url: Option<String>,
}

impl From<models::Release> for Release {
	fn from(release: models::Release) -> Self {
		Self {
			title: release.title().to_owned(),
			body_html: body_html(release.body_html.as_deref(), release.body.as_deref()),
			id: release.id,
			tag_name: release.tag_name,
			prerelease: release.prerelease,
			draft: release.draft,
			published_at: release.published_at,
			html_url: release.html_url,
			assets: release
				.assets
				.into_iter()
				.map(|asset| Asset {
					id: asset.id,
					name: asset.name,
					size: asset.size,
					download_count: asset.download_count,
					url: asset.url,
				})
				.collect(),
			zipball_url: release.zipball_url,
			tarball_url: release.tarball_url,
		}
	}
}

/// GitHub's own rendering of a body when the request asked for it, the markdown as a paragraph
/// otherwise, or a line saying there is none.
fn body_html(html: Option<&str>, markdown: Option<&str>) -> String {
	if let Some(html) = html.map(str::trim).filter(|html| !html.is_empty()) {
		return html.to_owned();
	}
	markdown.map(str::trim).filter(|body| !body.is_empty()).map_or_else(
		|| "<p>No description.</p>".to_owned(),
		|body| {
			let escaped = body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
			format!("<p>{}</p>", escaped.replace('\n', "<br>"))
		},
	)
}

// Feeds

/// Hears how a download is going, and stops it by returning `false`.
#[uniffi::export(callback_interface)]
pub trait DownloadProgress: Send + Sync {
	fn progress(&self, downloaded: u64, total: Option<u64>) -> bool;
}

/// How a feed fetches its first page, again if that fails.
type First<T> = Box<dyn Fn(&Client) -> Result<Page<T>, Error> + Send>;

/// Where a feed is: not yet started, or on its way through GitHub's pages.
enum State<T> {
	First(First<T>),
	Next(Option<Cursor<T>>),
}

/// Fetches the page after `state`, moving it on. A failed page leaves it where it was, so asking
/// again retries.
#[expect(clippy::significant_drop_tightening, reason = "held while fetching, so two calls can't fetch the same page")]
fn advance<T: serde::de::DeserializeOwned>(client: &Client, state: &Mutex<State<T>>) -> Result<Vec<T>, Error> {
	let mut state = state.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
	let page = match std::mem::replace(&mut *state, State::Next(None)) {
		State::First(first) => {
			let page = first(client);
			if page.is_err() {
				*state = State::First(first);
			}
			page
		}
		State::Next(None) => return Ok(Vec::new()),
		State::Next(Some(cursor)) => {
			let page = client.next_page(&cursor);
			if page.is_err() {
				*state = State::Next(Some(cursor));
			}
			page
		}
	}?;
	*state = State::Next(page.next);
	Ok(page.items)
}

macro_rules! feed {
	($(#[$doc:meta])* $feed:ident, $model:ty, $record:ty) => {
		$(#[$doc])*
		#[derive(uniffi::Object)]
		pub struct $feed {
			client: Arc<Client>,
			state: Mutex<State<$model>>,
		}

		impl $feed {
			fn new(
				client: &Arc<Client>,
				first: impl Fn(&Client) -> Result<Page<$model>, Error> + Send + 'static,
			) -> Arc<Self> {
				Arc::new(Self { client: Arc::clone(client), state: Mutex::new(State::First(Box::new(first))) })
			}
		}

		#[uniffi::export]
		impl $feed {
			/// The next page: the first one the first time. Empty once the list has ended.
			pub fn next(&self) -> Result<Vec<$record>, GitviewError> {
				Ok(advance(&self.client, &self.state)?.into_iter().map(Into::into).collect())
			}

			/// Whether there may be more to fetch.
			pub fn has_more(&self) -> bool {
				!matches!(*self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner), State::Next(None))
			}
		}
	};
}

feed!(
	/// Notifications, a page at a time.
	NotificationFeed,
	models::Notification,
	Notification
);
feed!(
	/// Repositories, a page at a time.
	RepositoryFeed,
	models::Repository,
	Repository
);
feed!(
	/// Issues and pull requests together, a page at a time.
	IssueFeed,
	models::Issue,
	Issue
);
feed!(
	/// A branch's commits, newest first, a page at a time.
	CommitFeed,
	models::Commit,
	Commit
);
feed!(
	/// People and organizations, a page at a time.
	PersonFeed,
	models::User,
	Person
);
feed!(
	/// A repository's releases, newest first, a page at a time.
	ReleaseFeed,
	models::Release,
	Release
);

/// A signed-in connection to GitHub. Every call blocks, so call it off the main thread.
#[derive(uniffi::Object)]
pub struct GitviewClient(Arc<Client>);

#[uniffi::export]
impl GitviewClient {
	#[uniffi::constructor]
	#[must_use]
	pub fn new(token: String) -> Arc<Self> {
		Arc::new(Self(Arc::new(Client::new(token))))
	}

	/// The signed-in user's login.
	pub fn login(&self) -> Result<String, GitviewError> {
		Ok(self.0.login()?)
	}

	// The main window's views

	pub fn notifications(&self, all: bool) -> Arc<NotificationFeed> {
		NotificationFeed::new(&self.0, move |client| client.notifications(all))
	}

	pub fn repositories(&self, filter: RepositoryFilter, sort: RepositorySort) -> Arc<RepositoryFeed> {
		RepositoryFeed::new(&self.0, move |client| client.repositories(filter.into(), sort.into()))
	}

	pub fn starred(&self, sort: StarredSort) -> Arc<RepositoryFeed> {
		RepositoryFeed::new(&self.0, move |client| client.starred(sort.into()))
	}

	pub fn watched(&self) -> Arc<RepositoryFeed> {
		RepositoryFeed::new(&self.0, Client::watched)
	}

	pub fn assigned(&self, state: StateFilter, kind: KindFilter, sort: SearchSort) -> Arc<IssueFeed> {
		IssueFeed::new(&self.0, move |client| client.assigned(state.into(), kind.into(), sort.into()))
	}

	pub fn review_requests(&self, state: StateFilter, sort: SearchSort) -> Arc<IssueFeed> {
		IssueFeed::new(&self.0, move |client| client.review_requests(state.into(), sort.into()))
	}

	// Notifications

	pub fn subject(&self, url: String) -> Result<Subject, GitviewError> {
		let subject = self.0.subject(&url)?;
		Ok(Subject {
			heading: subject.heading().unwrap_or("Notification").to_owned(),
			body_html: body_html(subject.body_html.as_deref(), subject.body.as_deref()),
			html_url: subject.html_url,
		})
	}

	pub fn mark_notification_read(&self, id: String) -> Result<(), GitviewError> {
		Ok(self.0.mark_notification_read(&id)?)
	}

	pub fn mark_notification_done(&self, id: String) -> Result<(), GitviewError> {
		Ok(self.0.mark_notification_done(&id)?)
	}

	pub fn unsubscribe(&self, id: String) -> Result<(), GitviewError> {
		Ok(self.0.unsubscribe(&id)?)
	}

	// Repositories

	pub fn repository(&self, repo: String) -> Result<Repository, GitviewError> {
		Ok(self.0.repository(&repo)?.into())
	}

	pub fn set_starred(&self, repo: String, starred: bool) -> Result<(), GitviewError> {
		Ok(self.0.set_starred(&repo, starred)?)
	}

	pub fn set_watching(&self, repo: String, watching: bool) -> Result<(), GitviewError> {
		Ok(self.0.set_watching(&repo, watching)?)
	}

	pub fn branches(&self, repo: String) -> Result<Vec<String>, GitviewError> {
		Ok(self.0.branches(&repo)?.into_iter().map(|branch| branch.name).collect())
	}

	/// The commits on `branch`, or on the default branch when that's `None`.
	pub fn commits(&self, repo: String, branch: Option<String>) -> Arc<CommitFeed> {
		CommitFeed::new(&self.0, move |client| client.commits(&repo, branch.as_deref()))
	}

	pub fn commit(&self, repo: String, sha: String) -> Result<CommitDetails, GitviewError> {
		Ok(self.0.commit(&repo, &sha)?.into())
	}

	pub fn commit_activity(&self, repo: String, sha: String) -> Result<CommitActivity, GitviewError> {
		let activity = self.0.commit_activity(&repo, &sha)?;
		Ok(CommitActivity {
			pull_requests: activity
				.pull_requests
				.into_iter()
				.map(|pull| PullRequestSummary {
					number: pull.number,
					title: pull.title,
					state: pull.state.label().to_owned(),
					url: pull.url,
				})
				.collect(),
			checks: activity.checks.into_iter().map(Into::into).collect(),
		})
	}

	pub fn issues(&self, repo: String, state: StateFilter) -> Arc<IssueFeed> {
		IssueFeed::new(&self.0, move |client| client.issues(&repo, state.into()))
	}

	pub fn releases(&self, repo: String) -> Arc<ReleaseFeed> {
		ReleaseFeed::new(&self.0, move |client| client.releases(&repo))
	}

	pub fn release(&self, repo: String, id: u64) -> Result<Release, GitviewError> {
		Ok(self.0.release(&repo, id)?.into())
	}

	/// Downloads `url`, an asset's or a source archive's address in the API, to `path`. Returns
	/// whether it finished rather than being stopped.
	pub fn download(
		&self,
		url: String,
		path: String,
		progress: Box<dyn DownloadProgress>,
	) -> Result<bool, GitviewError> {
		Ok(self.0.download(&url, Path::new(&path), |downloaded, total| progress.progress(downloaded, total))?)
	}

	// Issues and pull requests

	pub fn issue(&self, repo: String, number: u64) -> Result<Issue, GitviewError> {
		Ok(self.0.issue(&repo, number)?.into())
	}

	pub fn comments(&self, repo: String, number: u64) -> Result<Vec<Comment>, GitviewError> {
		Ok(self.0.comments(&repo, number)?.into_iter().map(Into::into).collect())
	}

	pub fn add_comment(&self, repo: String, number: u64, body: String) -> Result<Comment, GitviewError> {
		Ok(self.0.add_comment(&repo, number, &body)?.into())
	}

	pub fn close_issue(&self, repo: String, number: u64, reason: CloseAs) -> Result<(), GitviewError> {
		let reason = match reason {
			CloseAs::Completed => models::CloseReason::Completed,
			CloseAs::NotPlanned => models::CloseReason::NotPlanned,
			// GitHub takes the duplicate's id, which the app only knows the number of.
			CloseAs::Duplicate { number } => models::CloseReason::Duplicate(self.0.issue(&repo, number)?.id),
		};
		Ok(self.0.close_issue(&repo, number, reason)?)
	}

	pub fn close_pull_request(&self, repo: String, number: u64) -> Result<(), GitviewError> {
		Ok(self.0.close_pull_request(&repo, number)?)
	}

	pub fn reopen(&self, repo: String, number: u64) -> Result<(), GitviewError> {
		Ok(self.0.reopen(&repo, number)?)
	}

	pub fn pull_request_status(&self, repo: String, number: u64) -> Result<PullRequestStatus, GitviewError> {
		Ok(self.0.pull_request_status(&repo, number)?.into())
	}

	/// Merges the pull request `merge` describes. The title, message and email are GitHub's own
	/// when `None`.
	pub fn merge_pull_request(
		&self,
		merge: MergeInfo,
		method: MergeMethod,
		title: Option<String>,
		message: Option<String>,
		email: Option<String>,
	) -> Result<(), GitviewError> {
		let commit = models::MergeCommit { title, message, email };
		Ok(self.0.merge_pull_request(&merge.into(), method.into(), &commit)?)
	}

	pub fn delete_branch(&self, repo: String, branch: String) -> Result<(), GitviewError> {
		Ok(self.0.delete_branch(&repo, &branch)?)
	}

	/// Up to 10 people whose login matches `query`, for suggesting mentions.
	pub fn search_users(&self, query: String) -> Result<Vec<Person>, GitviewError> {
		Ok(self.0.search_users(&query)?.into_iter().map(Into::into).collect())
	}

	// People

	pub fn user(&self, login: String) -> Result<UserProfile, GitviewError> {
		Ok(self.0.user(&login)?.into())
	}

	pub fn user_repositories(&self, login: String) -> Arc<RepositoryFeed> {
		RepositoryFeed::new(&self.0, move |client| client.user_repositories(&login))
	}

	pub fn user_starred(&self, login: String) -> Arc<RepositoryFeed> {
		RepositoryFeed::new(&self.0, move |client| client.user_starred(&login))
	}

	/// Who follows `login`, by the order GitHub can give for a person or an organization.
	pub fn followers(&self, login: String, organization: bool) -> Arc<PersonFeed> {
		PersonFeed::new(&self.0, move |client| {
			if organization { client.organization_followers(&login) } else { client.followers(&login) }
		})
	}

	pub fn following(&self, login: String) -> Arc<PersonFeed> {
		PersonFeed::new(&self.0, move |client| client.following(&login))
	}

	// The signed-in user's profile

	pub fn profile(&self) -> Result<Profile, GitviewError> {
		Ok(self.0.profile()?.into())
	}

	/// Saves `profile`. Its email is left as it was unless `change_email` is set.
	pub fn update_profile(&self, profile: Profile, change_email: bool) -> Result<Profile, GitviewError> {
		let update = models::ProfileUpdate {
			name: profile.name,
			email: if change_email { profile.email } else { None },
			bio: profile.bio,
			blog: profile.blog,
			company: profile.company,
			location: profile.location,
			hireable: profile.hireable,
		};
		Ok(self.0.update_profile(&update)?.into())
	}

	pub fn social_accounts(&self) -> Result<Vec<String>, GitviewError> {
		Ok(self.0.social_accounts()?.into_iter().map(|account| account.url).collect())
	}

	pub fn add_social_accounts(&self, urls: Vec<String>) -> Result<(), GitviewError> {
		Ok(self.0.add_social_accounts(&urls)?)
	}

	pub fn remove_social_accounts(&self, urls: Vec<String>) -> Result<(), GitviewError> {
		Ok(self.0.remove_social_accounts(&urls)?)
	}
}
