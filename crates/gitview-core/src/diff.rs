//! The lines of a file's diff, as GitHub sends it in a patch, and where on them a review comment
//! can go.

use serde::{Deserialize, Serialize};

/// The version of the file a line number counts in: the one before the change, or after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Side {
	Left,
	Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
	/// An `@@` line, starting a run of changed lines.
	Hunk,
	Context,
	Added,
	Removed,
	/// `\ No newline at end of file`.
	NoNewline,
}

/// One line of a patch, with its number before and after the change where it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
	pub kind: LineKind,
	pub old: Option<u32>,
	pub new: Option<u32>,
	/// The line as the patch has it, with its `+`, `-` or space.
	pub text: String,
}

impl DiffLine {
	/// Where a comment on this line goes: a removed line by its old number, any other by its new
	/// one. `None` for lines that can't take a comment.
	#[must_use]
	pub fn anchor(&self) -> Option<(Side, u32)> {
		match self.kind {
			LineKind::Removed => self.old.map(|old| (Side::Left, old)),
			LineKind::Context | LineKind::Added => self.new.map(|new| (Side::Right, new)),
			LineKind::Hunk | LineKind::NoNewline => None,
		}
	}
}

/// The lines of `patch`, numbered from each `@@` line's starting numbers.
#[must_use]
pub fn parse_patch(patch: &str) -> Vec<DiffLine> {
	let (mut old, mut new) = (0, 0);
	patch
		.lines()
		.map(|text| {
			let kind = match text.chars().next() {
				Some('@') if text.starts_with("@@") => {
					if let Some((from, to)) = hunk_starts(text) {
						(old, new) = (from, to);
					}
					LineKind::Hunk
				}
				Some('+') => LineKind::Added,
				Some('-') => LineKind::Removed,
				Some('\\') => LineKind::NoNewline,
				_ => LineKind::Context,
			};
			let numbered = |number: &mut u32, counts: bool| {
				counts.then(|| {
					let this = *number;
					*number += 1;
					this
				})
			};
			let old = numbered(&mut old, matches!(kind, LineKind::Context | LineKind::Removed));
			let new = numbered(&mut new, matches!(kind, LineKind::Context | LineKind::Added));
			DiffLine { kind, old, new, text: text.to_owned() }
		})
		.collect()
}

/// The lines a review comment covers, as GitHub takes them: its last line, and for more than one
/// line its first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentRange {
	pub line: u32,
	pub side: Side,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub start_line: Option<u32>,
	#[serde(skip_serializing_if = "Option::is_none")]
	pub start_side: Option<Side>,
}

/// Where a comment on `lines[first..=last]` goes, when every one of them can take one.
#[must_use]
pub fn comment_range(lines: &[DiffLine], first: usize, last: usize) -> Option<CommentRange> {
	let anchors = lines.get(first..=last)?.iter().map(DiffLine::anchor).collect::<Option<Vec<_>>>()?;
	let (&(start_side, start_line), &(side, line)) = (anchors.first()?, anchors.last()?);
	let several = first != last;
	Some(CommentRange {
		line,
		side,
		start_line: several.then_some(start_line),
		start_side: several.then_some(start_side),
	})
}

/// `lines[first..=last]` as they read after the change, in a suggestion block, when every one is
/// an added or unchanged line. The block's fence is longer than any run of backticks in the lines.
#[must_use]
pub fn suggestion(lines: &[DiffLine], first: usize, last: usize) -> Option<String> {
	let lines = lines.get(first..=last)?;
	if !lines.iter().all(|line| matches!(line.kind, LineKind::Added | LineKind::Context)) {
		return None;
	}
	let texts: Vec<&str> = lines.iter().map(|line| line.text.get(1..).unwrap_or_default()).collect();
	let longest = texts.iter().flat_map(|text| text.split(|ch| ch != '`')).map(str::len).max().unwrap_or(0);
	let fence = "`".repeat(longest.max(2) + 1);
	let mut block = format!("{fence}suggestion\n");
	for text in texts {
		block.push_str(text);
		block.push('\n');
	}
	block.push_str(&fence);
	Some(block)
}

/// The first old and new line numbers of an `@@ -10,3 +10,4 @@` line.
fn hunk_starts(header: &str) -> Option<(u32, u32)> {
	let mut ranges = header.strip_prefix("@@ ")?.split(' ');
	let start = |range: &str, sign: char| range.strip_prefix(sign)?.split(',').next()?.parse().ok();
	Some((start(ranges.next()?, '-')?, start(ranges.next()?, '+')?))
}

#[cfg(test)]
mod tests {
	use super::{CommentRange, DiffLine, LineKind, Side, comment_range, parse_patch, suggestion};

	const PATCH: &str = "@@ -10,3 +10,4 @@ fn main() {\n context\n-removed\n+added one\n+added two\n context end\n\
		@@ -40,2 +41,2 @@\n-old\n+new\n\\ No newline at end of file";

	fn line(kind: LineKind, old: Option<u32>, new: Option<u32>, text: &str) -> DiffLine {
		DiffLine { kind, old, new, text: text.to_owned() }
	}

	#[test]
	fn a_patch_numbers_each_line_by_side() {
		let lines = parse_patch(PATCH);
		assert_eq!(
			lines,
			[
				line(LineKind::Hunk, None, None, "@@ -10,3 +10,4 @@ fn main() {"),
				line(LineKind::Context, Some(10), Some(10), " context"),
				line(LineKind::Removed, Some(11), None, "-removed"),
				line(LineKind::Added, None, Some(11), "+added one"),
				line(LineKind::Added, None, Some(12), "+added two"),
				line(LineKind::Context, Some(12), Some(13), " context end"),
				line(LineKind::Hunk, None, None, "@@ -40,2 +41,2 @@"),
				line(LineKind::Removed, Some(40), None, "-old"),
				line(LineKind::Added, None, Some(41), "+new"),
				line(LineKind::NoNewline, None, None, "\\ No newline at end of file"),
			]
		);
		let anchors: Vec<_> = lines.iter().map(DiffLine::anchor).collect();
		assert_eq!(
			anchors,
			[
				None,
				Some((Side::Right, 10)),
				Some((Side::Left, 11)),
				Some((Side::Right, 11)),
				Some((Side::Right, 12)),
				Some((Side::Right, 13)),
				None,
				Some((Side::Left, 40)),
				Some((Side::Right, 41)),
				None,
			]
		);
	}

	#[test]
	fn a_selection_maps_to_start_and_end_sides() {
		let lines = parse_patch(PATCH);
		assert_eq!(
			comment_range(&lines, 1, 1),
			Some(CommentRange { line: 10, side: Side::Right, start_line: None, start_side: None })
		);
		assert_eq!(
			comment_range(&lines, 2, 3),
			Some(CommentRange { line: 11, side: Side::Right, start_line: Some(11), start_side: Some(Side::Left) })
		);
	}

	#[test]
	fn a_selection_holding_a_hunk_header_cannot_be_commented() {
		let lines = parse_patch(PATCH);
		assert_eq!(comment_range(&lines, 5, 7), None);
		assert_eq!(comment_range(&lines, 0, 0), None);
		assert_eq!(comment_range(&lines, 8, 9), None);
		assert_eq!(comment_range(&lines, 9, 20), None);
	}

	#[test]
	fn a_suggestion_strips_prefixes_and_wraps_the_lines() {
		let lines = parse_patch(PATCH);
		assert_eq!(suggestion(&lines, 3, 5).as_deref(), Some("```suggestion\nadded one\nadded two\ncontext end\n```"));
		assert_eq!(suggestion(&lines, 1, 1).as_deref(), Some("```suggestion\ncontext\n```"));
	}

	#[test]
	fn a_selection_with_a_removed_line_has_no_suggestion() {
		let lines = parse_patch(PATCH);
		assert_eq!(suggestion(&lines, 1, 3), None);
		assert_eq!(suggestion(&lines, 5, 6), None, "a hunk header");
		assert_eq!(suggestion(&lines, 8, 9), None, "the no newline line");
	}

	#[test]
	fn a_suggestion_fence_outruns_backticks_in_the_lines() {
		let lines = parse_patch("@@ -1,0 +1,4 @@\n+Example:\n+```\n+cargo run\n+```");
		assert_eq!(suggestion(&lines, 1, 4).as_deref(), Some("````suggestion\nExample:\n```\ncargo run\n```\n````"));
	}
}
