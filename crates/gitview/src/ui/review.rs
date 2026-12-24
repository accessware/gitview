//! What the pull request review window shows: which threads sit on which line of a diff, the rows
//! of the files and comments lists, what the diff box shows, and where the caret's moves lead.

use gitview_core::{
	diff::{CommentRange, DiffLine, Side, comment_range},
	models::{ChangedFile, ReviewThread},
};

use super::text::{comment_count, count, file_line, local_time, post_label, post_text};

/// The threads on each line of a view, by their index in the review's threads.
pub type Placed = Vec<Vec<usize>>;

/// The first and last line of a selection running from `start` to `end`, each a (column, line)
/// pair. A selection ending at the start of a line, as Shift+Down leaves it, stops on the line
/// before.
pub fn selected_lines(start: (i64, i64), end: (i64, i64)) -> (usize, usize) {
	let line = |line: i64| usize::try_from(line).unwrap_or_default();
	let last = if end.1 > start.1 && end.0 == 0 { end.1 - 1 } else { end.1 };
	(line(start.1), line(last))
}

/// Which of `threads` on `path` sit on each of `lines`, a thread on the last line it covers.
/// Outdated threads are left out. A file-level thread, and one whose line isn't among `lines`,
/// sits on the first line, which a file without a patch still shows.
pub fn thread_lines(lines: &[DiffLine], threads: &[ReviewThread], path: &str) -> Placed {
	let mut placed = vec![Vec::new(); lines.len().max(1)];
	for (index, thread) in threads.iter().enumerate() {
		if thread.path == path && !thread.outdated {
			placed[line_of(lines, thread).unwrap_or(0)].push(index);
		}
	}
	placed
}

/// The line of `lines` `thread` sits on, when it has one there.
pub fn line_of(lines: &[DiffLine], thread: &ReviewThread) -> Option<usize> {
	let number = thread.line.filter(|_| !thread.file_level)?;
	lines.iter().position(|line| match thread.side {
		Side::Left => line.old == Some(number),
		Side::Right => line.new == Some(number),
	})
}

/// A row of the files list.
#[derive(Debug)]
pub struct FileRow {
	pub label: String,
	pub path: String,
	pub kind: RowKind,
}

impl FileRow {
	/// Whether any of `threads` the row shows is unresolved.
	pub fn has_open_threads(&self, threads: &[ReviewThread]) -> bool {
		let outdated = self.kind == RowKind::Outdated;
		threads.iter().any(|thread| thread.path == self.path && thread.outdated == outdated && !thread.resolved)
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
	/// A changed file, by its place among the files.
	File(usize),
	/// The outdated threads on a path.
	Outdated,
	/// The current threads on a path the files leave out.
	Unlisted,
}

/// The files list: each of `files` in GitHub's order, followed by a row for its outdated threads
/// when it has any. A path with threads that `files` leaves out gets a row for its current threads
/// and one for its outdated ones, where it sorts.
pub fn file_rows(files: &[ChangedFile], threads: &[ReviewThread]) -> Vec<FileRow> {
	let comments = |path: &str, outdated: bool| -> u64 {
		let on_path = threads.iter().filter(|thread| thread.path == path && thread.outdated == outdated);
		on_path.map(|thread| u64::try_from(thread.comments.len()).unwrap_or(u64::MAX)).sum()
	};
	let snippet_row = |path: &str, kind: RowKind| {
		let comments = comments(path, kind == RowKind::Outdated);
		let note = if kind == RowKind::Outdated { "outdated" } else { "not listed" };
		(comments > 0).then(|| FileRow {
			label: format!("{path} ({note}): {}", comment_count(comments)),
			path: path.to_owned(),
			kind,
		})
	};
	let alone_rows = |path: &str| [snippet_row(path, RowKind::Unlisted), snippet_row(path, RowKind::Outdated)];
	let mut alone: Vec<&str> = threads
		.iter()
		.filter(|thread| !files.iter().any(|file| file.filename == thread.path))
		.map(|thread| thread.path.as_str())
		.collect();
	alone.sort_unstable();
	alone.dedup();
	let mut alone = alone.into_iter().peekable();
	let mut rows = Vec::new();
	for (index, file) in files.iter().enumerate() {
		while let Some(path) = alone.next_if(|path| *path < file.filename.as_str()) {
			rows.extend(alone_rows(path).into_iter().flatten());
		}
		let mut label = file_line(file);
		let current = comments(&file.filename, false);
		if current > 0 {
			label = format!("{label}, {}", comment_count(current));
		}
		rows.push(FileRow { label, path: file.filename.clone(), kind: RowKind::File(index) });
		rows.extend(snippet_row(&file.filename, RowKind::Outdated));
	}
	rows.extend(alone.flat_map(alone_rows).flatten());
	rows
}

/// What the diff box shows for the threads on `path` that are `outdated` or current: each one's
/// snippet in turn, with every line of a snippet holding its thread.
pub fn snippets(threads: &[ReviewThread], path: &str, outdated: bool) -> (String, Placed) {
	let mut text = Vec::new();
	let mut placed = Vec::new();
	let shown = threads.iter().enumerate().filter(|(_, thread)| thread.outdated == outdated && thread.path == path);
	for (index, thread) in shown {
		for line in thread.diff_hunk.lines() {
			text.push(shown_line(line));
			placed.push(vec![index]);
		}
	}
	(text.join("\n"), placed)
}

/// What the diff box shows for `lines`, one line of the box for each.
pub fn diff_text(lines: &[DiffLine]) -> String {
	lines.iter().map(|line| shown_line(&line.text)).collect::<Vec<_>>().join("\n")
}

/// Whether `lines` still take a comment on `range`.
pub fn holds_range(lines: &[DiffLine], range: CommentRange) -> bool {
	let at = |side, number| lines.iter().position(|line| line.anchor() == Some((side, number)));
	let last = at(range.side, range.line);
	let first = match (range.start_side, range.start_line) {
		(Some(side), Some(number)) => at(side, number),
		_ => last,
	};
	first.zip(last).is_some_and(|(first, last)| comment_range(lines, first, last) == Some(range))
}

/// `line` with each carriage return in it shown as ␍.
fn shown_line(line: &str) -> String {
	line.replace('\r', "\u{240d}")
}

/// Whether moving the caret from line `from` to line `to` reaches an unresolved thread the line
/// it left didn't hold.
pub fn plays_sound(threads: &[ReviewThread], placed: &[Vec<usize>], from: usize, to: usize) -> bool {
	let before = placed.get(from);
	placed.get(to).is_some_and(|here| {
		here.iter().any(|&thread| !threads[thread].resolved && !before.is_some_and(|before| before.contains(&thread)))
	})
}

/// The next line after `from`, or before it, holding threads other than those on `from`. Going
/// back lands on the first line of a run holding the same threads, such as a snippet's start.
pub fn thread_line_after(placed: &[Vec<usize>], from: usize, forward: bool) -> Option<usize> {
	let here = placed.get(from);
	let differs = |line: &usize| !placed[*line].is_empty() && Some(&placed[*line]) != here;
	if forward {
		return (from + 1..placed.len()).find(differs);
	}
	let mut line = (0..from.min(placed.len())).rev().find(differs)?;
	while line > 0 && placed[line - 1] == placed[line] {
		line -= 1;
	}
	Some(line)
}

/// The comments list's rows for `thread`, one per comment. The first says when the thread is
/// resolved, the lines it covers when it covers more than one or sits `off_line`, and when it's on
/// the whole file. A comment not yet sent says so.
pub fn comment_rows(thread: &ReviewThread, off_line: bool) -> Vec<String> {
	let place = match (thread.start_line, thread.line) {
		_ if thread.file_level => "On the whole file. ".to_owned(),
		(Some(start), Some(end)) => format!("Lines {start} to {end}. "),
		(None, Some(line)) if off_line => format!("Line {line}. "),
		_ => String::new(),
	};
	let first = format!("{}{place}", if thread.resolved { "Resolved. " } else { "" });
	thread
		.comments
		.iter()
		.enumerate()
		.map(|(index, comment)| {
			let label = post_label(&comment.author, &local_time(&comment.created_at), None, &post_text(&comment.html));
			let pending = if comment.pending { "Pending. " } else { "" };
			let lead = if index == 0 { first.as_str() } else { "" };
			format!("{lead}{pending}{label}")
		})
		.collect()
}

/// Asks whether to discard a review holding `comments` pending comments.
pub fn discard_question(comments: u64) -> String {
	if comments == 0 {
		return "Discard your review?".to_owned();
	}
	format!("Discard your review and its {}?", count(comments, "pending comment", "pending comments"))
}

#[cfg(test)]
mod tests {
	use gitview_core::{
		diff::{Side, comment_range, parse_patch},
		models::{ChangedFile, ReviewComment, ReviewThread, ThreadActions},
	};

	use super::{
		FileRow, RowKind, comment_rows, diff_text, discard_question, file_rows, holds_range, plays_sound,
		selected_lines, snippets, thread_line_after, thread_lines,
	};

	const PATCH: &str = "@@ -10,3 +10,4 @@\n context\n-removed\n+added one\n+added two\n context end";

	fn comment(author: &str, text: &str, pending: bool) -> ReviewComment {
		ReviewComment {
			id: format!("{author}-{text}"),
			author: author.to_owned(),
			// An empty time reads as itself, so the rows don't depend on the time zone.
			created_at: String::new(),
			html: format!("<p>{text}</p>"),
			pending,
			mine: pending,
		}
	}

	fn thread(path: &str, line: Option<u32>, side: Side) -> ReviewThread {
		ReviewThread {
			id: format!("{path}:{line:?}"),
			path: path.to_owned(),
			line,
			side,
			start_line: None,
			resolved: false,
			outdated: false,
			file_level: false,
			can: ThreadActions::default(),
			diff_hunk: String::new(),
			comments: vec![comment("reviewer", "Looks off.", false)],
		}
	}

	fn file(path: &str) -> ChangedFile {
		ChangedFile {
			filename: path.to_owned(),
			status: "modified".to_owned(),
			additions: 1,
			deletions: 0,
			previous_filename: None,
			patch: Some(PATCH.to_owned()),
		}
	}

	#[test]
	fn a_selection_ending_at_a_line_start_leaves_that_line_out() {
		assert_eq!(selected_lines((4, 2), (4, 2)), (2, 2), "the caret alone");
		assert_eq!(selected_lines((0, 2), (0, 4)), (2, 3), "Shift+Down twice");
		assert_eq!(selected_lines((3, 2), (1, 4)), (2, 4), "ending inside a line");
		assert_eq!(selected_lines((0, 5), (0, 5)), (5, 5), "nothing selected at a line start");
	}

	#[test]
	fn threads_sit_on_their_last_line() {
		let lines = parse_patch(PATCH);
		let mut over_two = thread("a.rs", Some(11), Side::Right);
		over_two.start_line = Some(11);
		let threads = [
			thread("a.rs", Some(11), Side::Left),
			over_two,
			thread("a.rs", Some(13), Side::Right),
			thread("b.rs", Some(13), Side::Right),
			thread("a.rs", Some(10), Side::Left),
		];
		let placed = thread_lines(&lines, &threads, "a.rs");
		assert_eq!(placed, [vec![], vec![4], vec![0], vec![1], vec![], vec![2]]);
	}

	#[test]
	fn file_level_threads_sit_on_the_first_line() {
		let lines = parse_patch(PATCH);
		let mut whole = thread("a.rs", None, Side::Right);
		whole.file_level = true;
		assert_eq!(thread_lines(&lines, &[whole.clone()], "a.rs")[0], [0]);
		assert_eq!(thread_lines(&[], &[whole], "a.rs"), [vec![0]], "a file without a patch");
	}

	#[test]
	fn a_thread_whose_line_is_missing_sits_on_the_first_line() {
		let lines = parse_patch(PATCH);
		let placed =
			thread_lines(&lines, &[thread("a.rs", Some(99), Side::Right), thread("a.rs", None, Side::Right)], "a.rs");
		assert_eq!(placed[0], [0, 1]);
	}

	#[test]
	fn outdated_threads_are_kept_off_the_diff() {
		let lines = parse_patch(PATCH);
		let mut outdated = thread("a.rs", Some(13), Side::Right);
		outdated.outdated = true;
		assert!(thread_lines(&lines, &[outdated], "a.rs").iter().all(Vec::is_empty));
	}

	fn labels(rows: &[FileRow]) -> Vec<&str> {
		rows.iter().map(|row| row.label.as_str()).collect()
	}

	#[test]
	fn an_outdated_row_follows_its_file() {
		let mut outdated = thread("b.rs", Some(13), Side::Right);
		outdated.outdated = true;
		let threads = [thread("a.rs", Some(13), Side::Right), outdated.clone(), outdated];
		let rows = file_rows(&[file("a.rs"), file("b.rs"), file("c.rs")], &threads);
		assert_eq!(
			labels(&rows),
			[
				"Modified a.rs: 1 addition, 0 deletions, 1 comment",
				"Modified b.rs: 1 addition, 0 deletions",
				"b.rs (outdated): 2 comments",
				"Modified c.rs: 1 addition, 0 deletions",
			]
		);
		assert_eq!((rows[2].path.as_str(), rows[2].kind), ("b.rs", RowKind::Outdated));
		assert_eq!((rows[1].path.as_str(), rows[1].kind), ("b.rs", RowKind::File(1)));
	}

	#[test]
	fn an_outdated_row_of_a_file_no_longer_changed_sorts_alone() {
		let mut early = thread("a.rs", Some(1), Side::Right);
		early.outdated = true;
		let mut late = thread("z.rs", Some(1), Side::Right);
		late.outdated = true;
		let rows = file_rows(&[file("b.rs"), file("c.rs")], &[late, early]);
		assert_eq!(
			labels(&rows),
			[
				"a.rs (outdated): 1 comment",
				"Modified b.rs: 1 addition, 0 deletions",
				"Modified c.rs: 1 addition, 0 deletions",
				"z.rs (outdated): 1 comment",
			]
		);
	}

	#[test]
	fn outdated_snippets_map_every_line_to_their_thread() {
		let mut first = thread("a.rs", Some(11), Side::Right);
		first.outdated = true;
		first.diff_hunk = "@@ -1,2 +1,2 @@\n-a\n+b".to_owned();
		let mut second = first.clone();
		second.diff_hunk = "@@ -8,1 +8,1 @@\n+c".to_owned();
		let mut current = thread("a.rs", Some(13), Side::Right);
		current.diff_hunk = "@@ -9,1 +9,1 @@\n+d".to_owned();
		let threads = [first, current, second, thread("b.rs", Some(1), Side::Right)];
		let (text, placed) = snippets(&threads, "a.rs", true);
		assert_eq!(text, "@@ -1,2 +1,2 @@\n-a\n+b\n@@ -8,1 +8,1 @@\n+c");
		assert_eq!(placed, [vec![0], vec![0], vec![0], vec![2], vec![2]]);
		assert_eq!(snippets(&threads, "a.rs", false), ("@@ -9,1 +9,1 @@\n+d".to_owned(), vec![vec![1], vec![1]]));
	}

	#[test]
	fn current_threads_on_an_unlisted_file_get_a_row() {
		let mut outdated = thread("z.rs", Some(1), Side::Right);
		outdated.outdated = true;
		let threads = [thread("z.rs", Some(1), Side::Right), thread("a.rs", Some(2), Side::Right), outdated];
		let rows = file_rows(&[file("b.rs")], &threads);
		assert_eq!(
			labels(&rows),
			[
				"a.rs (not listed): 1 comment",
				"Modified b.rs: 1 addition, 0 deletions",
				"z.rs (not listed): 1 comment",
				"z.rs (outdated): 1 comment",
			]
		);
		assert_eq!((rows[0].path.as_str(), rows[0].kind), ("a.rs", RowKind::Unlisted));
	}

	#[test]
	fn a_lone_carriage_return_stays_on_its_line() {
		let lines = parse_patch("@@ -1,2 +1,2 @@\n+a\rb\n c\r\n d");
		assert_eq!(diff_text(&lines), "@@ -1,2 +1,2 @@\n+a\u{240d}b\n c\n d");
		let mut odd = thread("a.rs", Some(1), Side::Right);
		odd.outdated = true;
		odd.diff_hunk = "@@ -1 +1 @@\n+a\rb".to_owned();
		assert_eq!(snippets(&[odd], "a.rs", true).0, "@@ -1 +1 @@\n+a\u{240d}b");
	}

	#[test]
	fn the_sound_plays_on_a_new_line_with_an_unresolved_thread() {
		let threads = [thread("a.rs", Some(1), Side::Right), thread("a.rs", Some(2), Side::Right)];
		let placed = [vec![], vec![0], vec![0], vec![1]];
		assert!(plays_sound(&threads, &placed, 0, 1));
		assert!(!plays_sound(&threads, &placed, 1, 1), "the same line");
		assert!(!plays_sound(&threads, &placed, 1, 2), "the same thread, as in an outdated snippet");
		assert!(plays_sound(&threads, &placed, 2, 3), "the next thread");
		assert!(!plays_sound(&threads, &placed, 1, 0), "no thread");
	}

	#[test]
	fn a_resolved_line_is_silent() {
		let mut resolved = thread("a.rs", Some(1), Side::Right);
		resolved.resolved = true;
		assert!(!plays_sound(&[resolved], &[vec![], vec![0]], 0, 1));
	}

	#[test]
	fn next_and_previous_skip_lines_without_threads() {
		let placed = [vec![], vec![0], vec![], vec![1], vec![1], vec![], vec![2]];
		assert_eq!(thread_line_after(&placed, 0, true), Some(1));
		assert_eq!(thread_line_after(&placed, 1, true), Some(3));
		assert_eq!(thread_line_after(&placed, 3, true), Some(6), "past the rest of the same snippet");
		assert_eq!(thread_line_after(&placed, 6, false), Some(3), "to the start of the snippet before");
		assert_eq!(thread_line_after(&placed, 4, false), Some(1), "from inside a snippet");
		assert_eq!(thread_line_after(&placed, 2, false), Some(1));
	}

	#[test]
	fn there_is_no_next_after_the_last_thread() {
		let placed = [vec![], vec![0], vec![]];
		assert_eq!(thread_line_after(&placed, 1, true), None);
		assert_eq!(thread_line_after(&placed, 2, true), None);
		assert_eq!(thread_line_after(&placed, 1, false), None);
		assert_eq!(thread_line_after(&[], 0, true), None);
	}

	#[test]
	fn discarding_asks_with_the_number_of_comments() {
		assert_eq!(discard_question(0), "Discard your review?");
		assert_eq!(discard_question(1), "Discard your review and its 1 pending comment?");
		assert_eq!(discard_question(3), "Discard your review and its 3 pending comments?");
	}

	#[test]
	fn a_resolved_multi_line_thread_says_so_on_its_first_row() {
		let mut over_three = thread("a.rs", Some(14), Side::Right);
		over_three.start_line = Some(12);
		over_three.resolved = true;
		over_three.comments.push(comment("author", "Fixed.", false));
		assert_eq!(
			comment_rows(&over_three, false),
			["Resolved. Lines 12 to 14. reviewer commented on :\nLooks off.", "author commented on :\nFixed.",]
		);
	}

	#[test]
	fn a_pending_comment_says_so() {
		let mut answered = thread("a.rs", Some(14), Side::Right);
		answered.comments.push(comment("me", "Will do.", true));
		assert_eq!(
			comment_rows(&answered, false),
			["reviewer commented on :\nLooks off.", "Pending. me commented on :\nWill do.",]
		);
	}

	#[test]
	fn a_thread_off_its_line_names_the_line() {
		assert_eq!(
			comment_rows(&thread("a.rs", Some(99), Side::Right), true),
			["Line 99. reviewer commented on :\nLooks off."]
		);
		let mut whole = thread("a.rs", None, Side::Right);
		whole.file_level = true;
		assert_eq!(comment_rows(&whole, false), ["On the whole file. reviewer commented on :\nLooks off."]);
	}

	#[test]
	fn a_range_holds_while_its_lines_are_in_the_diff() {
		let lines = parse_patch(PATCH);
		let (both, last) = (comment_range(&lines, 2, 4).unwrap(), comment_range(&lines, 5, 5).unwrap());
		assert!(holds_range(&lines, both) && holds_range(&lines, last));
		let shorter = parse_patch("@@ -10,2 +10,2 @@\n context\n-removed\n+added one");
		assert!(!holds_range(&shorter, both), "its last line is gone");
		assert!(!holds_range(&shorter, last));
		let split = parse_patch("@@ -10,2 +10,1 @@\n context\n-removed\n@@ -20,0 +12,1 @@\n+added two");
		assert!(!holds_range(&split, both), "a hunk header between its lines");
	}

	#[test]
	fn a_row_is_open_while_one_of_its_threads_is_unresolved() {
		let mut resolved = thread("a.rs", Some(11), Side::Right);
		resolved.resolved = true;
		let mut outdated = thread("a.rs", Some(1), Side::Right);
		outdated.outdated = true;
		let threads = [resolved, outdated, thread("z.rs", Some(1), Side::Right)];
		let rows = file_rows(&[file("a.rs"), file("b.rs")], &threads);
		let open: Vec<(&str, bool)> =
			rows.iter().map(|row| (row.label.as_str(), row.has_open_threads(&threads))).collect();
		assert_eq!(
			open,
			[
				("Modified a.rs: 1 addition, 0 deletions, 1 comment", false),
				("a.rs (outdated): 1 comment", true),
				("Modified b.rs: 1 addition, 0 deletions", false),
				("z.rs (not listed): 1 comment", true),
			]
		);
	}
}
