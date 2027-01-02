# Gitview User Manual

[Gitview](https://github.com/accessware/gitview) is a native, keyboard-first GitHub client for Windows, made for screen reader users.

## System Requirements
- Windows 10 or 11, on x64 or Arm.
- A GitHub account.

## Installing
- `gitview_setup-x64.exe` installs Gitview. Use the `arm64` file on an Arm computer.
- `gitview-x64.zip` is a portable copy. Unzip it anywhere and run `gitview.exe`. It keeps its settings in its own folder.
- Gitview runs one copy at a time. Starting it again brings the running copy to the front.

## Signing In
- The first time Gitview starts, it asks you to sign in with GitHub.
- Gitview puts a sign-in code on the clipboard and opens GitHub in your browser. Paste the code there and approve Gitview. Gitview continues on its own when you do.
- Gitview keeps your sign-in in Windows Credential Manager, not in its settings file.
- To forget your sign-in, use `File -> Sign Out`.

## The Main Window
- The window has two lists: the views, then the items in the view you choose. `Tab` moves between them.
- `Enter` opens the selected item.
- The `Actions` menu has what you can do with the selected item. The context key and `Shift+F10` show the same menu on the item.
- Gitview loads more items when you reach the end of a list.
- Gitview refreshes the view on screen every minute. `F5` refreshes it now.

### Views
- Notifications: your GitHub notifications.
- Repositories: the repositories you own, work on, or reach through an organization.
- Starred: the repositories you starred.
- Watching: the repositories you watch.
- Assigned to me: the issues and pull requests assigned to you.
- Review requested: the pull requests waiting for your review.

To change the order of the views, select one and press `Shift+Up` or `Shift+Down`. To hide views, use the Views page of `File -> Settings...`.

### Filter and Sort
- The `Filter` menu chooses which items a view shows. Its choices change with the view:
  - Notifications: `Unread` or `All`.
  - Repositories: `All`, `Owned by me`, `Public`, or `Private`. `Hide forks` and `Hide archived` remove those from the list.
  - Assigned to me and Review requested: `Open`, `Closed`, or `All`.
  - Assigned to me also has `Both`, `Issues`, and `Pull requests`, to list only one kind. The two choices work together, so `Closed` and `Pull requests` lists your closed pull requests.
- The `Sort` menu chooses the order of a view, when GitHub can give it in more than one order:
  - Repositories: `Last updated`, `Last pushed`, `Date created`, or `Name`.
  - Starred: `Date starred` or `Last updated`.
  - Assigned to me and Review requested: `Last updated`, `Date opened`, or `Most commented`.
- Gitview remembers the filter and the order of each view.

### Item Actions
- Open, which is `Enter`.
- Comment, on an issue or pull request.
- Close, as completed, as not planned, or as a duplicate of another issue. A pull request closes without merging.
- Merge, on an open pull request.
- Reopen.
- Mark as read, Mark as done, and Unsubscribe, on a notification.
- New issue, star or unstar, and watch or unwatch, on a repository.
- Copy, which copies the item as the list says it.
- Copy link.
- Open in browser.

## Repositories
`Enter` on a repository opens it in a dialog. The Sections list chooses what the list beside it shows:
- Commits, from the branch chosen in `Branch`. `Enter` on a commit shows its message, its details, and the files it changed. The details are its full SHA, its author, its committer when that is someone else, its parents, whether its signature is verified, the pull requests it's in, and how many of its checks passed. A Checks section lists each check, failures first, with how long it took. A check's name opens its page in your browser.
- Issues and Pull requests that are open.
- Closed issues and Closed pull requests. Gitview loads these the first time you choose them.
- Releases, newest first. Gitview loads these the first time you choose them. `Enter` on a release lists its files, then its source code as a zip and a tar.gz. `Enter` or `Download...` on a file asks where to save it, then downloads it with a progress bar. `Release notes` shows what the release says.

`Enter` on an issue or pull request opens its thread.

`New issue...` opens an issue in the repository. See [Writing Issues](#writing-issues).

To open any repository, use `File -> Go to Repository...`. Type `owner/name`, a link to anything in the repository, or only a name for one of your own.

## Users
`File -> Go to User...` opens a user by username, `@mention`, or link to their profile. The dialog has these sections:
- Profile: the name, bio, company, location, website, followers, following, public repositories, and join date. `Enter` on the website opens it.
- Repositories.
- Starred.
- Followers, with the most recent first.
- Following, with the most recent first. The organizations they follow come after the people.

An organization has only Profile, Repositories, and Followers. If an organization limits what third-party apps can see, a list says so. An owner of the organization can approve Gitview in its settings, under third-party access.

`Enter` on a repository opens it. `Enter` on a person opens them.

In the repository and user dialogs, `Ctrl+C`, `Ctrl+Shift+C`, and `Ctrl+B` copy the selected row, copy its link, and open it in your browser. They use the keys you set for Copy, Copy link, and Open in browser.

The context key and `Shift+F10` show the same actions as a menu, with Open first. On a commit, Open is `View details`, and the menu also has `Copy SHA`, which copies the commit's full SHA.

## Threads
- A thread lists the issue or pull request first, then its comments, oldest first.
- The list's name says whether it's open, closed, or merged, and how many comments it has. For a pull request it also says whether it's a draft, its review, such as `Approved` or `Changes requested`, whether it has conflicts, and how many of its checks passed.
- On a pull request with checks, the `Checks...` button lists each check on its newest commit, failures first, with how long it took. A check's name opens its page in your browser.
- On an open pull request you can merge, the `Merge...` button merges it. `Merge...` in the `Actions` menu does the same from the main window. Choose the merge method the repository allows, and change the commit's title, message, and email if you want. You can also delete the branch afterwards, when it isn't in a fork. Gitview says why when a pull request can't merge, such as a draft, conflicts, or a check that has to pass first. It only merges the commits you saw, so a push after you opened the dialog stops the merge.
- `Enter` on a post shows it formatted.
- The context menu of a post has `Reply with quote...`, `Copy text`, `Copy link`, and `Open in browser`.
- The `Comment...` button adds a comment. `Ctrl+Enter` posts it.
- The `Edit...` button changes the selected post, and the context menu has it too. You can edit your own posts, and everyone's in a repository you can push to. Gitview gets the newest text before you edit it. `Ctrl+Enter` saves.
- In a comment, `@` suggests people to mention: the people in the thread first, then the people GitHub finds as you type. `Up` and `Down` choose one, `Enter` or `Tab` adds it, and `Escape` closes the list. `Ctrl+Space` shows the list again.

### Writing Issues
To open an issue, press `Ctrl+N` on a repository in the main window, or use the `New issue...` button in the repository's dialog.
- `Title` is required. `Enter` in it goes to the description.
- `Description` is optional. `@` suggests people to mention, as in a comment: the people with the most commits in the repository first, then the people GitHub finds as you type.
- `Create`, or `Ctrl+Enter` in either box, opens the issue.
- If GitHub refuses the issue, Gitview says why, and the window comes back with your text.

Editing the first post of a thread uses the same window, for an issue or a pull request.

### Reviewing a Pull Request
The `Files...` button on a pull request's thread shows its changed files and the review comments on them.
- The `Files` list (`Alt+F`) has a row for each changed file. A row says how the file changed and how many comments it has. A sound plays when you move to a row with an unresolved comment. It differs from the sound for lines.
- The `Diff` box (`Alt+D`) shows the chosen file's changes as GitHub gives them. Lines starting with `+` were added, and lines starting with `-` were removed. A line starting with `@@` starts a part of the file. When GitHub gives no changes, as for a binary file, the box says so. A carriage return inside a line shows as `␍`.
- A sound plays when the caret moves to a line with an unresolved comment.
- The `Comments` list (`Alt+M`) shows the comments on the caret's line. `Enter` on a comment shows it formatted. The list is unavailable on a line without comments. A thread's first comment says when the thread is resolved. When the thread covers more than one line, its first comment also says which lines. A comment on the whole file shows on the first line.
- `Previous comment` (`Alt+P`) and `Next comment` (`Alt+N`) move the caret to the previous or next line with comments, and put the focus in the `Diff` box. Past the last one, Gitview says there are no more comments in this file.
- `Comment...` (`Alt+C`) comments on the caret's line, or on the selected lines.
- `Comment on file...` (`Alt+I`) comments on the whole file. It works on a changed file's row.
- `Reply...` (`Alt+R`) replies to the chosen comment's thread.
- `Resolve` (`Alt+S`) resolves the chosen comment's thread. On a resolved thread, the button is `Unresolve`.
- `Delete` (`Alt+E`) deletes the chosen comment. It works on your own comments that your review hasn't sent yet.
- `Submit review...` (`Alt+B`) sends your review with a summary, as a comment, an approval, or a request for changes. On your own pull request you can only comment. While your review holds comments, `Discard review` drops it and its comments. Gitview asks first.

While a change saves, `Comment...`, `Comment on file...`, `Reply...`, `Resolve`, `Delete` and `Submit review...` are unavailable. If the focus was on one of them, it moves to the `Diff` box. After the change, Gitview loads the comments again. If the pull request changed in the meantime, the `Diff` box shows its new changes and Gitview says so.

The comment window:
- `Add single comment` posts the comment at once.
- `Start a review` starts your review with the comment. GitHub shows the comment to others when you submit the review.
- While you have a review going, the window only offers `Add review comment`, which adds the comment to your review. A reply then goes in your review too.
- `Ctrl+Enter` adds the comment to your review.
- `Insert suggestion` (`Alt+G`) inserts the selected lines as a suggested change, for you to edit. It is unavailable when the selection holds a removed line.
- When a comment or reply fails to send, the window comes back with your text. If the pull request changed and your file, lines or thread are gone from it, a warning says so first.

Comments in your review that you haven't sent yet start with "Pending".

When a file has changed since a comment was written, the comment is outdated. A file's outdated comments get their own row in the `Files` list, after the file's row. On that row, the `Diff` box shows each outdated comment's part of the file as it was. A file that the pull request no longer changes keeps its row of outdated comments, where its name sorts.

GitHub lists at most 3,000 changed files. Comments on a file past that limit get a row marked "not listed", where the file's name sorts. On that row, the `Diff` box shows each comment's part of the file.

## Your Profile
`File -> Edit Profile...` changes your public GitHub profile: name, bio, website, company, location, and whether you're available for hire.

## Settings
`File -> Settings...` has these pages:
- Views: the views the main window shows.
- Display: `Show oldest entries first` reverses the lists. Threads, and the followers and following of a user, keep their order. `Show desktop notifications` turns [desktop notifications](#desktop-notifications) on or off.
- Templates: what each kind of row says. See [Templates](#templates).
- Advanced: the update channel, whether to check for updates at startup, and how much Gitview writes to its log.

## Templates
A template sets what each kind of row says. A template is text with fields in double braces, such as `{{ title }}`, in [minijinja's syntax](https://docs.rs/minijinja/latest/minijinja/syntax/index.html). A part can depend on a field that is empty or false: `{% if description %}: {{ description }}{% endif %}`.

`Reset to default` restores a template. A template you didn't change follows the default, also when a later version of Gitview changes it. Gitview doesn't save a template with a mistake in it. If a template can't show a row, the row uses the default.

### Notifications
- `repository`: the repository it's in, such as `accessware/gitview`.
- `number`: the number of the issue or pull request, without the `#`. It's empty for anything else.
- `title`: what it's about, such as an issue's title.
- `kind`: what kind of thing it's about, such as `issue`, `pull request`, or `release`.
- `reason`: why you got it, such as `you were mentioned` or `your review requested`. It's `watching` when you got it only because you watch the repository.
- `unread`: whether you haven't read it.

Default, which doesn't mention `watching`: `{{ repository }}: {% if number %}#{{ number }} {% endif %}{{ title }}, {{ kind }}{% if reason != "watching" %}, {{ reason }}{% endif %}`

### Repositories
- `name`: its owner and name, such as `accessware/gitview`.
- `description`: what it says it's for, or nothing.
- `private`: whether it's private.
- `fork`: whether it's a fork.
- `archived`: whether it's archived, and so read-only.
- `language`: the language most of it is written in, or nothing.
- `stars`: how many people starred it.
- `forks`: how many forks it has.
- `open_issues`: how many issues and pull requests are open.

Default, which leaves out counts of zero: `{{ name }}{% if description %}: {{ description }}{% endif %}{% if private %}, private{% endif %}{% if fork %}, fork{% endif %}{% if archived %}, archived{% endif %}{% if language %}, {{ language }}{% endif %}{% if stars %}, {{ stars }} star{% if stars != 1 %}s{% endif %}{% endif %}{% if forks %}, {{ forks }} fork{% if forks != 1 %}s{% endif %}{% endif %}`

### Issues and Pull Requests
- `repository`: the repository it's in. It's empty in the repository's own dialog, where every row has the same one.
- `number`: its number, without the `#`.
- `title`: its title.
- `kind`: `issue` or `pull request`.
- `author`: who opened it.
- `comments`: how many comments it has, such as `1 comment` or `3 comments`.
- `state`: `open` or `closed`.
- `ending`: how a closed one ended: `completed`, `not planned`, `duplicate`, `merged`, or `closed`. It's empty while it's open.
- `time`: when it was opened.

Default: `{% if repository %}{{ repository }}: #{{ number }} {{ title }}, {{ kind }} by {% else %}#{{ number }} {{ title }}, by {% endif %}{{ author }}, {{ comments }}{% if ending %}, {{ ending }}{% endif %}`

### Commits
- `summary`: the first line of its message.
- `author`: the author's GitHub username, or their name from git when GitHub doesn't know them.
- `author_name`: the author's name from their git settings.
- `time`: when it was written.
- `sha`: its short ID, such as `de94f2a`.
- `checks`: how its checks went altogether: `passed`, `failed`, or `running`. It's empty when it has none.

Default, which only mentions checks that haven't passed: `{{ summary }}, by {{ author }}, {{ time }}, {{ sha }}{% if checks and checks != "passed" %}, checks {{ checks }}{% endif %}`

### People
- `login`: their username.
- `name`: the name on their profile, when the list gives it.
- `organization`: whether it's an organization and not a person.

Default: `{{ login }}{% if organization %}, organization{% endif %}`

### Posts in a Thread
- `author`: who wrote it.
- `time`: when it was written.
- `text`: what it says.
- `opening`: whether it's the post that opened the thread, and not a comment.
- `kind`: `issue` or `pull request`, for the post that opened the thread. It's empty for comments.

Default, with the text on its own line: `{% if opening %}{{ author }} opened this {{ kind }} on {{ time }}{% else %}{{ author }} commented on {{ time }}{% endif %}:` then `{{ text }}`

## Keyboard Shortcuts
To change a key, use `File -> Customize Keyboard Shortcuts...`. The Main window tab has the keys for the menus. The Global tab has the keys that work in any program.

### Default Shortcuts
- `Enter`: Open.
- `Ctrl+R`: Comment.
- `Delete`: Mark as done.
- `Ctrl+N`: New issue.
- `Ctrl+Shift+S`: Star or unstar.
- `Ctrl+Shift+W`: Watch or unwatch.
- `Ctrl+C`: Copy.
- `Ctrl+Shift+C`: Copy link.
- `Ctrl+B`: Open in browser.
- `Ctrl+G`: Go to repository.
- `Ctrl+U`: Go to user.
- `Shift+Up` and `Shift+Down`: Move the selected view up or down.
- `F5`: Refresh.
- `Ctrl+,`: Settings.
- `Ctrl+Shift+E`: Edit profile.
- `Ctrl+Alt+G`, in any program: Show or hide Gitview.

These have no key until you give them one: the close actions, Reopen, Merge, Mark as read, Unsubscribe, Customize keyboard shortcuts, Sign out, and Check for updates.

## Hiding and the Tray
- The global shortcut, `Ctrl+Alt+G` by default, hides Gitview when you're in it and brings it back from anywhere. A dialog that is open hides and comes back with it.
- Gitview has an icon in the notification area. Click it to bring Gitview to the front. Its menu has `Show/Hide` and `Exit`.
- To quit Gitview, use `File -> Exit` or `Exit` in the tray menu. Closing the window also quits.

## Desktop Notifications
While Gitview runs, also when it's hidden, it checks for new GitHub notifications once a minute and shows them as desktop notifications.
- A notification says where it's from, what it's about, and why you got it. Click it to open it in Gitview.
- When several arrive at once, one desktop notification says how many there are and names the first three. Click it to go to the Notifications view.
- If a dialog is open, a click only brings Gitview to the front.
- Notifications from before Gitview started don't show.
- To turn them off, use `Show desktop notifications` on the Display page of the settings.

## Updates
- Gitview checks for updates when it starts. `Help -> Check for Updates...` checks now.
- The update channel is on the Advanced page of the settings. `Releases` offers new versions. `Development builds` offers the build of every change. A release of Gitview starts on Releases, and a development build on Development builds.
- Gitview checks the signature of an update before it installs it. Then it restarts.

## Settings File and Log
- Gitview keeps its settings in `gitview.toml`. The Advanced page of the settings shows the folder.
- Gitview reads `gitview.toml` when it starts. Close Gitview before you edit the file.
- If Gitview can't understand `gitview.toml`, it tells you, keeps the file as `gitview.toml.bad`, and starts with the defaults.
- Gitview writes `gitview.log` in the same folder. It can help with a problem report. The Advanced page sets how much it records, or turns it off.

## Changelog

### Version 0.2.0
#### New
- Review pull requests. The `Files...` button on a pull request's thread shows its changes and review comments. You can comment on lines or whole files, suggest changes, reply, resolve threads, and submit your review.
- Merge pull requests, from their thread or the `Actions` menu. You choose the merge method, and the commit's title, message, and email.
- Open issues with `Ctrl+N` on a repository, or with `New issue...` in its dialog.
- Edit issues, pull requests, and comments with the `Edit...` button in a thread.
- Desktop notifications show new GitHub notifications, also when Gitview is hidden. Click one to open it. You can turn them off on the Display page of the settings.
- Type `@` in a comment or an issue to get suggestions of people to mention.
- Repositories have a Releases section. You can read the notes of each release and download its files.
- A pull request's thread says whether it's a draft, its review, whether it has conflicts, and how its checks went. The `Checks...` button lists the checks.
- A commit's details have its full SHA, committer, parents, signature, pull requests, and checks. Commit lists say when checks failed or are still running.
- Assigned to me can list only issues or only pull requests, from the `Filter` menu.
- The rows in the repository and user dialogs have a context menu, with `Copy SHA` on commits.
- `Ctrl+Shift+S` stars or unstars a repository, and `Ctrl+Shift+W` watches or unwatches it.

#### Changed
- Notifications say why you got them in plain words, such as `your review requested`, and give the number of the issue or pull request.
- Repositories say their language, stars, and forks.
- If you changed the template for notifications, check it. `kind` is now lowercase, and `reason` has new values. See [Templates](#templates).
- When GitHub refuses a comment, Gitview says why.
- Gitview says that it starred, watched, closed, or marked something as soon as GitHub confirms it. It no longer waits for the lists to load again.
- When an action takes the selected item out of the list, such as unwatching a repository in Watching, Gitview says which item you're on now.

#### Fixed
- Gitview no longer freezes when you open a repository with many branches.
- Gitview starts on the first view in your order, not always on Notifications.
- Holding down the hotkey that shows or hides Gitview no longer does it over and over.
- Signing out no longer resets your sort, filter, and list order until you restart.
- A mistake in the settings file, or a crash while saving it, no longer loses your settings.
- Screen readers can read Gitview's version with their version command.

### Version 0.1.0
- The first release of Gitview, a GitHub client for Windows.
