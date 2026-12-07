package dev.gitview.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class GitHubLinkTest {
	@Test
	fun ownerAndNameOpenTheRepository() {
		assertEquals(Route.Repository("accessware/gitview"), GitHubLink.parse(" accessware/gitview "))
	}

	@Test
	fun aLinkToAnythingInARepositoryOpensIt() {
		assertEquals(Route.Repository("accessware/gitview"), GitHubLink.parse("https://github.com/accessware/gitview"))
		assertEquals(
			Route.Repository("accessware/gitview"),
			GitHubLink.parse("https://github.com/accessware/gitview/tree/main/crates"),
		)
		assertEquals(Route.Repository("accessware/gitview"), GitHubLink.parse("github.com/accessware/gitview.git"))
	}

	@Test
	fun issueAndPullRequestLinksOpenTheirThread() {
		assertEquals(
			Route.Thread("accessware/gitview", 12uL),
			GitHubLink
				.parse("https://github.com/accessware/gitview/issues/12")
		)
		assertEquals(
			Route.Thread("accessware/gitview", 15uL),
			GitHubLink.parse("https://www.github.com/accessware/gitview/pull/15#issuecomment-1"),
		)
	}

	@Test
	fun anythingElseIsNotALink() {
		assertNull(GitHubLink.parse("gitview"))
		assertNull(GitHubLink.parse("https://example.com/accessware/gitview"))
		assertNull(GitHubLink.parse("https://github.com/settings"))
	}

	@Test
	fun aProfileLinkOpensTheUser() {
		assertEquals(Route.User("trypsynth"), GitHubLink.parse("https://github.com/trypsynth"))
		assertEquals("trypsynth", GitHubUser.parse("@trypsynth"))
		assertEquals("trypsynth", GitHubUser.parse("https://github.com/trypsynth/"))
		assertNull(GitHubUser.parse("accessware/gitview"))
	}
}
