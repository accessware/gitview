package dev.gitview.android.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.gitview.Asset
import uniffi.gitview.ChangedFile
import uniffi.gitview.Check
import uniffi.gitview.CheckResult
import uniffi.gitview.Commit
import uniffi.gitview.Release

class PagesTest {
	// An empty date reads as itself, so the lines don't depend on the time zone.
	private fun commit(
		sha: String,
		authorName: String,
		authorLogin: String?,
		committerName: String,
		committerLogin: String?,
		parents: List<String>,
		verified: Boolean?,
		reason: String?,
	) = Commit(
		sha, sha.take(7), "", "", "", authorLogin ?: authorName, authorName, authorLogin, committerName, committerLogin,
		authorName != committerName, "", "", parents, null, verified, reason,
	)

	@Test
	fun aCommitOfYourOwnListsItsShaAuthorAndParent() {
		val commit = commit(
			"37fe18585bb0d23f01282c32b484c36ba6a37cec", "Quin Gillespie", "trypsynth", "Quin Gillespie", "trypsynth",
			listOf("6b55bc7fff91dcb76e32abb482e55b61009729ff"), false, "unsigned",
		)
		assertEquals(
			listOf("SHA: 37fe18585bb0d23f01282c32b484c36ba6a37cec", "Author: Quin Gillespie (trypsynth), ", "Parent: 6b55bc7"),
			commitDetails(commit),
		)
	}

	@Test
	fun aMergeOnGitHubListsItsCommitterParentsAndSignature() {
		val commit = commit(
			"82e24d1", "Allen Dang", "AllenDang", "GitHub", "web-flow", listOf("2772402aaaa", "4e73e06bbbb"), true, "valid",
		)
		assertEquals(
			listOf(
				"SHA: 82e24d1",
				"Author: Allen Dang (AllenDang), ",
				"Committer: GitHub (web-flow), ",
				"Parents: 2772402, 4e73e06. A merge commit.",
				"Signature: verified",
			),
			commitDetails(commit),
		)
	}

	private fun file(status: String, previous: String?, additions: ULong, deletions: ULong) =
		ChangedFile("src/main.rs", status, additions, deletions, previous, null)

	@Test
	fun aFileLineSaysWhatHappenedAndHowMuch() {
		assertEquals("Modified src/main.rs: 3 additions, 1 deletion", fileLine(file("modified", null, 3uL, 1uL)))
		assertEquals("Added src/main.rs: 1 addition, 0 deletions", fileLine(file("added", null, 1uL, 0uL)))
		assertEquals("Deleted src/main.rs: 0 additions, 9 deletions", fileLine(file("removed", null, 0uL, 9uL)))
		assertEquals(
			"Renamed src/old.rs to src/main.rs: 0 additions, 0 deletions",
			fileLine(file("renamed", "src/old.rs", 0uL, 0uL)),
		)
		assertEquals("Changed src/main.rs: 2 additions, 2 deletions", fileLine(file("changed", null, 2uL, 2uL)))
	}

	private fun check(result: CheckResult, label: String) = Check("", result, label, null, null, null)

	@Test
	fun checksAreCountedFailuresFirst() {
		val checks = listOf(
			check(CheckResult.PASSED, "passed"),
			check(CheckResult.FAILED, "failed"),
			check(CheckResult.PASSED, "passed"),
			check(CheckResult.RUNNING, "running"),
		)
		assertEquals("1 failed, 1 running, 2 passed", checksSummary(checks))
		assertEquals("", checksSummary(emptyList()))
	}

	@Test
	fun aDurationReadsInSecondsThenMinutes() {
		assertEquals("45 seconds", duration("2026-11-24T00:17:00Z", "2026-11-24T00:17:45Z"))
		assertEquals("3 minutes", duration("2026-11-24T00:17:00Z", "2026-11-24T00:20:20Z"))
		assertEquals("1 minute", duration("2026-11-24T00:17:00Z", "2026-11-24T00:18:00Z"))
		assertNull(duration("not a time", "2026-11-24T00:18:00Z"))
	}

	@Test
	fun checksListTheirNamesLinksAndDurations() {
		val checks = listOf(
			Check("a<b", CheckResult.PASSED, "passed", "2026-11-24T00:17:00Z", "2026-11-24T00:17:45Z", "https://x/?a=1&b=2"),
			Check("c", CheckResult.FAILED, "failed", null, null, null),
		)
		assertEquals(
			"<ul><li><a href=\"https://x/?a=1&amp;b=2\">a&lt;b</a>: passed, 45 seconds</li><li>c: failed</li></ul>",
			checksHtml(checks),
		)
	}

	@Test
	fun sizesReadInTheLargestFittingUnit() {
		assertEquals("0 bytes", fileSize(0uL))
		assertEquals("1 byte", fileSize(1uL))
		assertEquals("309 bytes", fileSize(309uL))
		assertEquals("1.0 KB", fileSize(1024uL))
		assertEquals("12.4 KB", fileSize(12698uL))
		assertEquals("4.9 MB", fileSize(5_138_022uL))
	}

	@Test
	fun textIsEscapedAndParagraphsBreakLines() {
		assertEquals("&amp;&lt;&gt;&quot;", escapeHtml("&<>\""))
		assertEquals("<p>a &lt;b&gt;<br>c</p>", paragraph("a <b>\nc"))
	}

	private fun release(title: String, tag: String, assets: List<Asset>) = Release(
		1uL, tag, title, false, false, null, "", "", assets, "https://api/zip", null,
	)

	@Test
	fun aReleaseLabelNamesItsTagOnlyWhenTheTitleDiffers() {
		assertEquals("v1.0, 0 assets", releaseLabel(release("v1.0", "v1.0", emptyList())))
		val label = releaseLabel(release("First", "v1.0", emptyList()).copy(prerelease = true, draft = true))
		assertEquals("First, tag v1.0, pre-release, draft, 0 assets", label)
		assertTrue(releaseLabel(release("v1.0", "v1.0", emptyList()).copy(publishedAt = "nope")).contains(", nope, "))
	}

	@Test
	fun downloadsListAssetsThenSourceArchivesNamedAsGitHubNamesThem() {
		val asset = Asset(2uL, "app.apk", 2048uL, 1uL, "https://api/asset")
		val files = downloads("accessware/gitview", release("v1", "release/1", listOf(asset)))
		assertEquals(
			listOf(
				Download("app.apk, 2.0 KB, 1 download", "app.apk", "https://api/asset"),
				Download("Source code (zip)", "gitview-release-1.zip", "https://api/zip"),
			),
			files,
		)
	}
}
