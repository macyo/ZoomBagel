# Working on ZoomBagel

Before feature or release work, read [the release guide](docs/RELEASING.md).
Check the working tree, fetch both platform branches when online, and check the
[open differences](https://github.com/macyo/ZoomBagel/issues?q=is%3Aissue+is%3Aopen+label%3Aparity).
On a Mac, start with open `macos` issues. On Windows, start with `windows`.
Report any stale or unavailable evidence. Preserve local changes.

For each change, explain the user impact, affected platforms, test results and
whether to ship now or batch. Recommend a version when preparing a release.
Use one issue for shared behavior, link both implementations and record missing
native tests. Keep the issue open while either platform still needs work.
Keep public notes free of personal files, local paths, recordings and secrets.

Target the correct base branch explicitly. Never merge one entire platform
branch over the other. Keep workflow instructions consistent on both branches.
Build and test locally when possible. Distinguish source changes, uploaded
packages, certification and verified live releases in every handoff.
