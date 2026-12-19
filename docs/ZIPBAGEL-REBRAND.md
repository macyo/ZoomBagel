# ZoomBagel → ZipBagel

**Release plan · 19 December 2026 · planning only**

**Launch assumption — zero existing users.** Treat ZipBagel as a fresh launch. Keep the purple ring, icon, local recording workflow and free pricing. No automatic settings import, old-app replacement code, customer migration campaign or upgrade test matrix. Protect the developer's own files, keep existing Store and signing identities, and forward old web traffic to **https://www.zipbagel.com**.

## 1. Start here

1. Both agents can read this plan immediately. In the app repo run `git fetch origin codex/zipbagel-plan` then `git show FETCH_HEAD:docs/ZIPBAGEL-REBRAND.md`. Run the [Windows kickoff prompt](#windows-kickoff) first for issue coordination. The [Mac agent](#mac-kickoff) can start its baseline review independently.
2. Check the new name in [Partner Center](https://partner.microsoft.com/dashboard) using [the Store procedure](#3-windows-and-the-microsoft-store). Domain ownership doesn't reserve an app name. Complete trademark clearance for the intended markets before committing to a public launch. If the Store name is unavailable, pause the public rename across all three surfaces.
3. Once the issue contains the plan commit and the name is reserved, run the [Mac prompt](#mac-kickoff). Windows and macOS can now proceed in parallel. The Windows agent also owns the separate website preview. No waiting for one platform to merge the other's changes.
4. Run the [native acceptance tests](#6-acceptance-tests) and review the preview. Submit Windows with a manual publication hold. Stage the signed Mac release as a draft. Use the [cutover checklist](#7-coordinated-cutover) only after reviewing the candidates.

### What we know and what to refresh

| Surface | Observed baseline | Proposed release if still available |
| --- | --- | --- |
| Windows | `macyo/ZoomBagel` → `windows` at `5fa6c5e`, MSIX 1.0.6.0, Cargo 0.1.6. Separate `codex/windows-taskbar-icons` uses MSIX 1.0.7.0. | MSIX **1.0.8.0**, Cargo **0.1.8** |
| macOS | Same repo → `macos` at `3feaa8c`. Latest published GitHub release `macos-0.1.7`, Apple Silicon. | **0.1.8**, tag `macos-0.1.8` |
| Website | [macyo/zoombagel-site](https://github.com/macyo/zoombagel-site) → `main` at `cda6d79`. Production deploys through Vercel. | Record the production commit and deployment URL |

These are repository observations, not proof of the currently installed or certified versions. The release guide's Mac baseline predates 0.1.7. Verify live releases, pending submissions, reserved versions, DNS, mail and certificate access again on release day. Use the next unused higher patch if needed, always ending the Store version in `.0`. Patch scope is appropriate for a compatible rename without new features. Do not force version alignment by lowering or reusing a version.

## 2. One shared release workflow

- [ ] Read `AGENTS.md`, [the release guide](RELEASING.md), and each target branch's current instructions. Run `git status -sb`, `git remote -v`, `git fetch origin windows macos`, `gh issue list --state open --label parity` and the native queue with `--label windows` or `--label macos`. Search all issue states and open PRs for ZipBagel. Check both branch tips and Actions results. Report stale evidence. At planning time #1 and #2 were separate Mac microphone issues. Leave those out of this release.
- [ ] Preserve local edits, especially the untracked marketing plan and the Windows icon work. Start with clean worktrees from remote tips. Review whether the icon PR has landed. Merge it separately through its own review if intended, then refresh the Windows base. Do not silently ship its changes or overwrite its package.
- [ ] Use one shared app issue titled **Launch ZipBagel across Windows, macOS and the website** with `parity`, `windows`, `macos` and website checkboxes. Windows creates it only if absent. Link all three draft PRs, test results and release milestones in the issue. Use `Refs #N` in app PRs and `Refs macyo/ZoomBagel#N` on the site. Avoid auto-closing keywords.
- [ ] Use `codex/zipbagel-windows` → `windows`, `codex/zipbagel-macos` → `macos`, `codex/zipbagel-site` → site `main`. Always specify PR bases. No whole-branch merges between platforms. Share this plan from the dedicated documentation commit. Read the other implementation with `git show` and port native behavior intentionally. Keep workflow documents aligned.
- [ ] Search tracked text and filenames case-insensitively for ZoomBagel, the old domain and legacy Ploom/Zoomzoop/ZoomBerry names. Classify matches before editing. Refresh current docs, packaging, UI, startup and error dialogs, help, links, Store assets and tests. Leave history, licenses, immutable release assets and compatibility identifiers intact. Keep personal paths, recordings, credentials and support case details out of public notes.
- [ ] Update Unreleased on both branches. After review, freeze each candidate, bump both version entries in Cargo.toml and the corresponding Cargo.lock entry once, update release notes, then test the exact candidate. Check both Actions builds for each app revision. A green cross-build cannot replace native tests.

### What to rename

- Use ZipBagel throughout the public interface, installer labels, output filenames (`zipbagel-`), docs, thumbnails and packaging. Default new recordings to Videos/ZipBagel or Movies/ZipBagel.
- Use fresh ZipBagel settings, scratch and recovery paths. Update tests and cleanup together. Do not scan or clean up the old ZoomBagel paths. Back up the developer's preferences privately if needed. Reconfigure the test machines by hand.
- Keep the Store identity, Mac signing IDs and working historical links. Internal executable names may stay where they simplify packaging. If renamed, update every path and test the packaged executable. Do not delay launch for cosmetic internal renames.

## 3. Windows and the Microsoft Store

**Use the existing Store product [9PHNHJ6Q0S36](https://apps.microsoft.com/detail/9PHNHJ6Q0S36).** Microsoft supports reserving another name on a published MSIX app. A new product would create a separate install path.

1. **Reserve first.** In Partner Center open Apps and games → ZoomBagel → Product management → Manage app names → Reserve more names. Enter `ZipBagel`, choose **Check availability**, then **Reserve product name** if available. Verify both names appear on the same product. Keep the old reservation for now. The dashboard may still show the original name. Do not delete it just to change the dashboard label.
2. **Record the baseline.** Compare Product identity with `packaging/windows/AppxManifest.xml` and the installed Store package. Save the current listing, locales, screenshots, price, market settings, active package versions and privacy/support URLs privately. Check for any in-progress submission before starting another.
3. **Edit the package.** Set `Properties/DisplayName` and `uap:VisualElements/@DisplayName` to ZipBagel. Preserve `Identity/@Name = MarcusHolland.ZoomBagel`, publisher certificate subject, PublisherDisplayName, `Application/@Id = ZoomBagel`, architecture, capabilities and existing executable mapping. Keep the package family unchanged. Update the visible Rust title independently of internal app identifiers. Check the packaging script still finds the binary and stages FFmpeg, tile and unplated icons correctly.
4. **Build and test.** Run `cargo test --locked` and `./scripts/package-store.ps1` on x64 Windows with the SDK and vendored FFmpeg. Inspect the packaged manifest and resources. Record SHA-256 with `Get-FileHash -Algorithm SHA256 <path-to-msix>`. The submission MSIX is unsigned. Test a trusted test copy in a clean profile or a Store flight. Keep the original submission bytes separate and test the official download once live.
5. **Prepare the update.** Existing product → Product release → **Start update**. Under Packages upload the exact tested MSIX. Check every offered architecture and market. Under **Store listings**, open each language, choose **ZipBagel** in **Product name**, and update descriptions, keywords, screenshots, captions, release notes and links. Keep the current working URLs until their replacements are verified. Keep pricing free. Review privacy, age rating and capability disclosures against actual behavior.
6. **Control publication.** In Submission options → Publishing hold options choose **Don't publish this submission until I select Publish now**. Confirm the selection before **Submit for certification**. Record the submission ID privately and distinguish uploaded, submitted, certified and published. A manual hold lets us coordinate with the Mac and website. If unavailable, agree timing before submission.
7. **Verify after launch.** Check the unchanged Store link, clean install, Start menu, taskbar, Settings, microphone/camera access, single app entry and settings after relaunch. Confirm the same Store ID is attached to Microsoft Advertising. Recheck the visible name and separate advertising review status. Keep ads off until a separate budget and launch review.

Microsoft references — [Rename an existing MSIX app](https://learn.microsoft.com/en-us/windows/uwp/publish/manage-app-names), [manifest requirements](https://learn.microsoft.com/en-us/windows/apps/publish/store-readiness-checklist), [package identity](https://learn.microsoft.com/windows/apps/desktop/modernize/package-identity-overview), [update submission](https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/publish-update-to-your-app-on-store), [manual publishing](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/manage-submission-options).

## 4. macOS release

1. Use the native Mac checkout and its `docs/SIGNING.md`. Check the last shipped DMG, GitHub release assets, version, signing team and entitlements. Preserve `com.macyo.zoombagel`, signing identifiers for helpers, the Developer ID team and existing Keychain profile. Keep the same privacy entitlements and update user-visible permission descriptions.
2. Update product packaging, Finder name, menus, dialogs, onboarding, `Info.plist`, DMG volume, layout, icon labels, installer instructions and output files. Check `scripts/package-macos.sh` and `src/installer.rs` together. The latter currently matches the literal app/executable path and installer marker. Confirm the packaged executable path and marker still match the detection code.
3. Target a clean install of `/Applications/ZipBagel.app`. On the developer Mac, quit any old test copy and keep it outside Applications if needed. Do not overwrite unrelated apps. Check drag-and-drop, the built-in installer, cancellation, reinstallation over ZipBagel itself, Dock icon and permission prompts. No ZoomBagel migration logic is needed.
4. Run `cargo test --locked`, the native tests below and the repository's local DMG build. For distribution use `./scripts/package-macos.sh --notarize` with the local signing identity and notary profile as documented. CI/ad-hoc builds are for testing. Verify nested FFmpeg, hardened runtime, Developer ID, notarization acceptance, DMG stapling and Gatekeeper. Test a quarantined download on a clean Mac.
5. Prepare a draft GitHub release pinned to the approved Mac commit. Use the actual Apple Silicon DMG and matching SHA-256 sidecar. Keep prior tags and their files intact. Send the Windows/site agent the exact case-sensitive final asset names, intended public URLs, digest, signing results and clean-install evidence. Recheck the downloaded public files after publication.

## 5. Website, redirects and mail

1. Work in the **separate site repo**. Check `origin/main`, site instructions, current production deployment and rollback target. Save current DNS and mail records privately. Keep the existing Vercel project, data stores, download counts and environment variables. Production follows `main`, so prepare a preview branch first.
2. Add both new domain variants to that project and use the exact DNS values supplied by Vercel in Namecheap. Verify ownership, HTTPS and both hosts. Do not remove existing mail records. Choose the new www host as canonical to match the site's current pattern. Do not redirect old traffic until the new destination works.
3. Update `index.html`, `forever-free.html`, metadata, share links and copied text in `community.js`, support addresses, current docs, titles, alt text, brand lockups, SVG and PNG assets, screenshots and social previews. Retain the purple bagel mark. Replace Jessica's spoken name, visible app UI, logo, closing URL, poster and captions. Regenerate both tutorial cuts privately. Deploy only verified, privacy-edited web assets. If media is late, use an updated screenshot temporarily.
4. Keep the Windows link on the same Store ID. Point Mac links to the **actual published** DMG and checksum from the Mac handoff. Preserve existing GitHub repo names and historical URLs during cutover. In `api/downloads.js` keep the real GitHub API path and history, even when the visible name changes. Defer any repository rename to a separate change.
5. Follow `newsletter/SETUP.md`. Provision and test `hello@zipbagel.com` before showing it. Keep `hello@zoombagel.com` receiving through forwarding. Verify Resend DNS, sender and scoped credentials separately from web hosting. Update `newsletter/Code.gs`, its deployed Apps Script version, `api/newsletter.js`, confirmation and unsubscribe flows. Preserve existing lists, tokens, opt-outs and webhook secrets. Use controlled test addresses only. Check whether signup is live or manual before changing it.
6. Test redirects temporarily first. For ordinary web traffic, make each of `zoombagel.com`, `www.zoombagel.com` and `zipbagel.com` redirect directly to `https://www.zipbagel.com` with the same path and query. Verify HTTP and HTTPS, deep links, campaign tags and anchors. Keep old newsletter API paths functional for existing links and POSTs. If a domain-wide rule breaks these, serve both domains on the project and use host-specific routing that exempts the API. Avoid loops and forwarding private tokens to analytics. See [Vercel domain redirects](https://vercel.com/docs/domains/working-with-domains/deploying-and-redirecting).
7. Run `node --test tests/*.test.js` and `python -m unittest` from the site repo. Add checks for canonical links, both download targets, old/new confirmation and unsubscribe links, working mail, and redirects. Check desktop and narrow layouts, keyboard playback, audio, captions, no autoplay, no broken assets and no original personal footage. Test a real old URL such as `https://www.zoombagel.com/forever-free.html?utm_source=legacy` and `https://zoombagel.com/#download`.
8. After live validation, make web redirects permanent (308), update canonical metadata, sitemap and search properties where applicable. Keep old domain auto-renewal, HTTPS, redirection and email forwarding active long-term. A web redirect alone does not forward email.

## 6. Acceptance tests

Record **pass / fail / untested**, OS, version, candidate commit and date separately on Windows and Mac. Use a clean profile, then quit and relaunch to check persistence.

- [ ] Launch once, no duplicate windows or console. Correct name, icon, settings, new save directory and playback of a new MP4. No prompts before they're needed. Denial, retry and relaunch work.
- [ ] Record full screen and a window. Cancel countdown, then complete a recording. Drag the circle to every edge. Check clipping, duplicate camera, control panel exclusion, ring settings, camera off, microphone meter, audio sync, speed and output quality.
- [ ] Verify bundled FFmpeg on a machine without system FFmpeg, failed-export recovery, cleanup after success and no changes to unrelated test files. Test the public production build with normal capture exclusions.
- [ ] Audit remaining old names. Each should be an intentional technical identifier, historical link, migration message or compatibility path. Keep the instructor-only screenshot build out of distributions.

## 7. Coordinated cutover

1. Review the three PRs, native results, exact artifacts and preview. Do not ship a docs-only release. Keep the website PR unmerged until the launch window. Record a green, tested fallback for each surface.
2. With Windows certified and held, Mac release staged and new domain working, approve the window. Publish the Mac release and verify its public checksum. Select **Publish now** in Partner Center and wait for the public Store page and clean install. If propagation is slow, keep working links and explain the temporary name difference.
3. Deploy the approved website with verified live links, test the production page, then enable old-domain forwarding. Use ZipBagel as the public name from day one. Check both old and new entry points on clean devices.
4. Record commit, version, artifact digest, publication date, Store ID or release URL, website deployment and observed results. Remove each platform label only after native acceptance. Close the shared issue once both apps and web checks pass or document an approved exception. Review broken links, support mail, installs and downloads after 24 hours and again after a week.
5. If something fails, halt remaining rollout. Before publication use the Store hold and keep GitHub drafts unpublished. After publication, submit a higher-version corrected MSIX using the same identity. Restore the last verified Mac link and preserve previous signed artifacts. Roll Vercel back to the known-good deployment and undo temporary redirects as needed. Keep the new host working for cached permanent redirects. Never overwrite release tags or delete user files.

### Handoff format

Copy this into the shared issue after each stage. Public evidence must be sanitized.

~~~text
Surface / base / PR / commit:
User-visible change and compatibility exceptions:
Version / milestone / release artifact / SHA-256:
Native tests and CI (passed, failed, still needed):
State (source, built, uploaded, submitted, certified, published, live verified):
Verified links or pending dependencies:
Next action / owner / recommended ship or hold:
~~~

## 8. Copy-and-paste prompts

### Windows kickoff

~~~text
Coordinate the ZipBagel rebrand from Windows. Read AGENTS.md, docs/RELEASING.md and my local docs/ZIPBAGEL-REBRAND.md first. Follow that plan, including the Microsoft Store rename procedure. Work through testable candidates and website preview, then stop for release review. Do not submit for certification, launch ads, publish packages, merge production website changes or change live DNS/mail yet.

Preserve the current Windows icon branch, local docs and untracked work. Refresh both platform branches, check Windows and parity issues, PRs, CI and releases. Find or create the single shared issue named “Launch ZipBagel across Windows, macOS and the website” and link all work. Start codex/zipbagel-windows from origin/windows in an isolated worktree. Run git fetch origin codex/zipbagel-plan and record git rev-parse FETCH_HEAD as the shared plan SHA. Read git show FETCH_HEAD:docs/ZIPBAGEL-REBRAND.md and copy only that file into the clean worktree using git restore --source=<plan-SHA> -- docs/ZIPBAGEL-REBRAND.md unless already present. Preserve newer edits. Put the shared plan SHA, GitHub file link and Store reservation status in the issue for the Mac agent. Never publish personal files or credentials.

Check and reserve ZipBagel on the existing Partner Center product 9PHNHJ6Q0S36, keeping both reservations. Verify the actual release and submission versions and resolve the pending icon PR status. Preserve the package and application identities. There are zero existing users. Use fresh ZipBagel paths without migration logic and leave personal test files untouched. Prepare, test and hash the Windows candidate and open a draft PR explicitly targeting windows. Report any missing clean-install or native tests.

Also prepare the site in the separate macyo/zoombagel-site repo from origin/main on codex/zipbagel-site. Open a draft PR targeting main and verify its preview. Plan old-domain and email forwarding to zipbagel.com. Coordinate the Mac download and checksum with the Mac agent through the issue. Do not guess links or claim the preview is live. Return the issue URL, Mac handoff readiness, candidate versions, PRs, test results, dependencies and next release decision.
~~~

### Mac kickoff

~~~text
Implement the macOS part of the ZipBagel rebrand in macyo/ZoomBagel. Read AGENTS.md and docs/RELEASING.md. Preserve local work. Run git fetch origin windows macos and then git fetch origin codex/zipbagel-plan. Record git rev-parse FETCH_HEAD as the plan SHA and read git show FETCH_HEAD:docs/ZIPBAGEL-REBRAND.md before fetching anything else. Check the macos and parity queues, open PRs, CI, releases and the shared issue "Launch ZipBagel across Windows, macOS and the website". Do not create a duplicate. If the issue or Store reservation is pending, complete the baseline review and report what remains before starting the rename. Otherwise use the confirmed plan revision in the issue.

Use an isolated codex/zipbagel-macos worktree from origin/macos. Bring over only the shared plan document from the referenced commit and keep workflow guidance aligned. Never merge the Windows branch. Review its implementation if available. Follow the Mac checklist and docs/SIGNING.md. Keep com.macyo.zoombagel, the signing team and entitlements. There are zero existing users. Use fresh ZipBagel settings and recording paths. Leave old test files alone. Update installer detection for ZipBagel.app and test cancellation and reinstallation. Skip automatic migration. Refresh the actual version before using the proposed 0.1.8.

Run locked tests, native clean-install and relaunch tests, build and verify the Developer ID signed and notarized Apple Silicon DMG, and prepare the checksum and draft release. Open a draft PR explicitly targeting macos. Update the shared issue with Refs, exact asset names, intended download and checksum URLs for the website agent, commit, test evidence and blockers. Keep the issue open while any platform or website work remains. Stop at release review. Do not publish a release, change the production website or expose signing credentials or personal media.
~~~

### Windows launch coordination after review

~~~text
Resume the shared ZipBagel issue. Re-read docs/ZIPBAGEL-REBRAND.md, refresh both native handoffs, review candidate hashes and the site preview, and report any missing acceptance checks. Use the existing Partner Center submission with a manual publishing hold. Confirm the exact versions and release timing with me before submitting or publishing. Coordinate the Mac release with its owner, verify both real downloads, then deploy the site and activate the tested redirects in the agreed window. Keep paid campaigns off. Document actual live results and rollback options in the issue.
~~~
