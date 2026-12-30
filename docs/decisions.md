# Decisions

A dated log of the decisions that shape Better Screenshoot. Add new ones at the end. When a decision changes, add a new entry and say which one it replaces; do not rewrite old entries.

"Date not recorded" means the decision is older than this log and no commit or note dates it.

## macOS only, Apple Silicon only

- **Date:** not recorded. The README says "Apple Silicon only" since 2026-12-16.
- **Decision:** The app is built and supported for macOS 12 (Monterey) or later, on Apple Silicon only. There is no Intel, Windows or Linux build.
- **Why:** The product relies on macOS itself: the menu bar, the system region selector, Vision for OCR, Screen Recording permissions and system capture shortcuts. One platform and one architecture keep testing and releases small.
- **Consequences:** Platform code for other systems is not a goal. The release workflow builds arm64 only, and the Homebrew cask points to that build. An Intel build would be a new decision.

## Local first, no telemetry

- **Date:** not recorded.
- **Decision:** Captures, history, tags and settings stay on the Mac. The app sends no telemetry and has no accounts or cloud.
- **Why:** Screenshots often hold private data. Keeping everything local is the main promise of the product.
- **Consequences:** OCR runs on device with macOS Vision. No feature may upload captures, including AI-based redaction or search. The only network calls are the update check and the update download, from the project's GitHub releases.

## Free and MIT, no paid plans for now

- **Date:** 2026-12-18
- **Decision:** The app is free and open source under the MIT License. There are no paid plans, licence keys or licence screens.
- **Why:** The open core plans (Community, Pro, Cloud, Team) described features that were never built. Showing them promised things the app does not do.
- **Consequences:** Nothing that is free today becomes paid. The README, PRODUCT.md and the app must not present plans or unbuilt features. Revisit only with a new entry here.

## One self-signed certificate, no Apple Developer account

- **Date:** 2026-12-17 (stable certificate from 0.9.2 on); Apple Developer declined 2026-12-18.
- **Decision:** Every release is signed with the same self-signed certificate. The project has no Apple Developer account and does not notarize.
- **Why:** macOS ties Screen Recording to the app's signature. Ad-hoc signatures change in every build, so users lost the permission after each update. A stable certificate keeps it. Moving to an Apple Developer certificate would be another identity change, and every user would grant Screen Recording again. It also costs 99 USD a year.
- **Consequences:** Gatekeeper still blocks a direct DMG download, so Homebrew is the recommended install and the DMG needs `xattr -cr`. The certificate must never be regenerated: a new one means a new identity and every user losing the permission once more. See [signing.md](signing.md). Revisit Apple Developer only if the cask migration fails or the app needs an audience outside Homebrew.

## The updater key never changes

- **Date:** key in use since release 0.3.2; rule confirmed 2026-12-18.
- **Decision:** In-app updates are verified with the updater key whose public key ID is `8E28BF6987E5F9CD`. It must never be regenerated. The private key is kept outside the repository.
- **Why:** Installed apps trust only this public key. With a new key, every installed copy would refuse all later updates and users would have to reinstall by hand.
- **Consequences:** Release scripts and the workflow stop when the signing key is not the one the app trusts. Never commit the private key or its password.

## Own Homebrew tap

- **Date:** 2026-07-02 (tap updated by the release workflow), 2026-12-18 (monorepo copy of the cask removed).
- **Decision:** The app is distributed through the project's own tap, `sriverogalan/homebrew-tap`: `brew install --cask sriverogalan/tap/better-screenshoot`. The cask lives only in that repository.
- **Why:** Homebrew removes the quarantine flag that blocks an app without Apple notarization. One copy of the cask avoids two versions drifting apart.
- **Consequences:** The release workflow sends an event to the tap, which updates itself. This repository holds no cask file.

## Branches and releases

- **Date:** not recorded. Release builds only from tags on `main` since 2026-12-18.
- **Decision:** `main` is production and `develop` is integration. Work goes on `feat/*`, `fix/*` and `chore/*` branches and merges through PRs. Releases are built only from `v*` tags on `main`, by GitHub Actions.
- **Why:** One path to a release keeps builds signed the same way and versions in sync.
- **Consequences:** Bump the version only in the root `package.json`; CI syncs the rest. `pnpm release:mac` is an emergency fallback. See [branching.md](branching.md).

## Global shortcuts need no Accessibility permission

- **Date:** 2026-12-18
- **Decision:** The app does not ask for the Accessibility permission for global shortcuts.
- **Why:** Global shortcuts work without it. Asking for a permission the app does not need adds friction and looks suspicious.
- **Consequences:** The app, README and PRODUCT.md mention only Screen Recording. A shortcut macOS refuses shows a warning on its row instead.

## The macOS region selector stays the default

- **Date:** 2026-12-17
- **Decision:** A region capture uses the built-in macOS selector. The app's own selector is used for scrolling capture and GIF recording, which need the region's coordinates.
- **Why:** The macOS selector works well, highlights windows and is what users know.
- **Consequences:** Features that need the region afterwards, such as repeating the last region, use the own selector as an option and do not replace the native one.

## Copy keeps the editor open, Save closes it

- **Date:** 2026-12-17
- **Decision:** In the editor, Copy copies the image with its annotations and leaves the editor open. Save saves to the history and closes the editor.
- **Why:** People often copy, paste, then keep editing. Save is the end of the task.
- **Consequences:** The editor tracks which edit is in the file and saves exactly what is on screen, also after copying and undoing.

## Edits to library captures are saved as new captures

- **Date:** 2026-12-18 (ships in 0.10.0)
- **Decision:** When you edit a capture that is already in the library, the result is saved as a new capture. The original file does not change.
- **Why:** Saving flattens the annotations into the image. Overwriting would lose the original for good.
- **Consequences:** Fresh captures are still updated in place. If annotations become re-editable later, this can be revisited.

## Captures show a floating thumbnail by default

- **Date:** 2026-12-22
- **Decision:** After a capture the app shows a floating thumbnail instead of opening the editor. This applies to new installs and to people who update. Settings > Capture brings the editor back.
- **Why:** The thumbnail does not interrupt what you are doing, and few people would find it if it were off.
- **Consequences:** The release notes must say that the editor no longer opens by itself and how to go back. If copying or saving fails, the editor still opens.

## The GitHub repository is called better-screenshot

- **Date:** 2026-12-23 (addresses updated in 0.10.2)
- **Decision:** The repository moved from `sriverogalan/better-screenshoot` to `sriverogalan/better-screenshot`, and every address points to the new name. The app, the cask, the bundle identifier, the CLI and the Raycast extension keep their names.
- **Why:** GitHub only redirects the old address while nobody uses that name.
- **Consequences:** Never create a repository with the old name. Copies of the app up to 0.10.1 look for updates at the old address and would stop finding them.

## In replace mode, the app's shortcuts win over the macOS ones

- **Date:** 2026-12-23
- **Decision:** When the user chose to replace the macOS captures and ⌘⇧3 or ⌘⇧4 is active again in macOS, the app turns them off at start without asking. In independent mode it only turns them back on if it has the backup that shows it turned them off.
- **Why:** macOS wins when both are active, so the app stopped capturing with its own shortcuts. A test copy in independent mode had turned them on for the installed app.
- **Consequences:** To get the macOS shortcuts back, change the capture mode in Settings; turning them on in System Settings lasts until the app next starts. They stay off while the app is closed.

## Merged branches are deleted, and the owner is the only author

- **Date:** 2026-12-28
- **Decision:** A branch is deleted as soon as its PR is merged, by GitHub on origin and by whoever works on it locally, agents included. Commits and PRs carry no AI co-author trailers or "Generated with" lines.
- **Why:** Merged branches piled up on origin. GitHub lists every co-author as a contributor, and the owner wants to be the only one.
- **Consequences:** Origin keeps only `main`, `develop` and open work. `.claude/settings.json` turns off Claude's attribution, and `AGENTS.md` states the rule for every agent.

## The GitHub repository goes back to better-screenshoot

- **Date:** 2026-12-28. Replaces "The GitHub repository is called better-screenshot".
- **Decision:** The repository is `sriverogalan/better-screenshoot` again, and every address points to it.
- **Why:** It matches the name of the app, the cask, the CLI and the Raycast extension. Copies of the app up to 0.10.1 already look for updates at this address.
- **Consequences:** Never create a repository called `better-screenshot`. Version 0.10.2 looks for updates at that address and depends on GitHub's redirect.

## Capture actions and settings never share the sidebar

- **Date:** 2026-12-28
- **Decision:** The main window's sidebar shows either the work (capture actions, History and one Settings row) or the settings pages with a Back row. History is not listed among the settings. Both live in the same window and swap without animation.
- **Why:** Five capture actions, History and six settings pages in one list made it hard to tell what takes a capture from what changes a preference. A separate settings window would have to load and be managed on its own.
- **Consequences:** New capture or library actions go in the library rail, and new preferences go in a settings page. The menu bar panel follows the same split. Capturing from the settings needs a global shortcut, the menu bar or going back to History.

## The app stays in the menu bar while you capture

- **Date:** 2026-12-28
- **Decision:** The Dock icon and the place in ⌘-Tab exist only while the library or the editor is open. The menu bar panel, the thumbnail and pinned captures never make the app active. The thumbnail and pinned captures stay in place on every Space of their display, and have the keyboard only until the user goes somewhere else.
- **Why:** The app was always an ordinary Dock app. Any action could bring the library to the front, or move it from its own Space to the one in use.
- **Consequences:** Show floating windows without `set_focus`, which activates the whole app; see `floating_window.rs`. A capture leaves a library on another Space alone. The library still opens for a normal start, its shortcut, a deep link and an error the user must read.

## Every editor shortcut can be changed

- **Date:** 2026-12-28
- **Decision:** Settings > Shortcuts has two lists, Global and Editor. Every editor action can get another shortcut or none, and a single key is allowed there. Esc stays fixed, and ⌘Q, ⌘W, ⌘H, ⌘M and ⌘, are refused.
- **Why:** The editor's keys were fixed and only visible in the editor itself.
- **Consequences:** The app saves only the shortcuts the user changed; the defaults live in `DEFAULT_EDITOR_SHORTCUTS`. Global and editor shortcuts cannot repeat, because a global one also fires in the editor. Editor shortcuts go by the letter typed and global ones by the position of the key. A new editor action must be added to that list and to the settings page.

## Pinned captures have their own resize handles

- **Date:** 2026-12-28
- **Decision:** A pin changes size from its edges and corners, its − and + buttons, a pinch, or +, − and 0. It keeps its shape, and 100% is the size it was pinned at. The window itself is not resizable for macOS. The close button is always visible; the size controls appear while the pointer is over the pin or the pin has the keyboard.
- **Why:** macOS lets a resizable window be maximized with a double click and tiled at the edge of the screen, where pins usually go. The close button only appeared on hover, and the webview does not follow the pointer while the user is in another app.
- **Consequences:** Do not rely on `:hover` to show something in a floating window; use `useWindowPointer`. The window of a very thin picture is wider than the picture, to fit the close button, so the page asks `resize_pin` for a scale and never works it out from the window.

## What can be clicked shows the hand

- **Date:** 2026-12-28
- **Decision:** Buttons, links, menus, selects and switches show the pointing hand, and disabled ones the arrow. Shapes in the editor show the move cursor, and the ends of an arrow the open hand.
- **Why:** The owner wants every clickable thing to look clickable. macOS apps usually keep the arrow over buttons; this app does not follow that.
- **Consequences:** The rule is in `styles.css`, so a real `<button>` needs nothing. In the thumbnail, pins, recording controls and menu bar panel the webview does not follow the pointer while another app is in front, so `pointer.rs` and `useWindowPointer` do it. A new floating window needs both. The call that lets a background app change the cursor is private, and is looked up by name: without it only the shape is lost.

## Annotation sizes do not depend on the height of the capture or the window

- **Date:** 2026-12-28
- **Decision:** A size in the style bar is the same number of image pixels in every capture of the same width on the same display, whatever its height or the window. There are four standard sizes for strokes, text and numbered steps, − and + for any other, and the last ones used come back. A capture opens whole, or at full width when whole it would be less than half that size.
- **Why:** Sizes followed the scale that fitted the capture in the window. In a scrolling capture of 1600 × 3900 the same text was almost three times larger than in one of 1600 × 4100, and changed with the window.
- **Consequences:** Never take sizes from the zoom or the window; see `pixelsPerPoint`. The last sizes are in the editor's `localStorage`, not in the settings file. Highlight has no thickness, because it never used it.

## PolyForm Shield instead of MIT

- **Date:** 2026-12-29
- **Decision:** The app changes from MIT to the PolyForm Shield License 1.0.0. It replaces the licence in "Free and MIT, no paid plans for now"; the rest of that entry stands: the app is free, there are no paid plans, and nothing that is free today becomes paid. The Raycast extension stays MIT.
- **Why:** The owner wants to be the only one who can sell the app, and may sell a paid part in the future. MIT lets anyone sell it. PolyForm Noncommercial would also stop people from using it at work. Raycast only accepts extensions under MIT.
- **Consequences:** Versions up to 0.11.1 stay under MIT, and anyone can still use that code under it. Do not call the app open source. A contribution must come with permission to license it under other terms, as the README says. The code of a paid part would need its own licence and a private repository, because anyone could build public code without the check. Do not set `licenseFile` in the Tauri config: it would show the licence when the DMG opens. Keep the two notice lines at the top of `LICENSE`.

## Text is read in tiles and picked over the capture

- **Date:** 2026-12-29
- **Decision:** Vision reads a capture in overlapping tiles of up to 1200 × 1600 px, margins apart, without language correction. "Select text" marks what was found over the capture and the user picks what to copy; nothing can be edited meanwhile. It replaces the button that copied all the text at once.
- **Why:** Vision shrinks what it is given, and lost a large part of the text of a 5K or dense Retina screen. Language correction changed code and addresses and did not help prose in our samples. Live Text, which Photos uses, was no better in a small sample, needs macOS 13, and would put a native view over the editor that has to follow its zoom.
- **Consequences:** Words are split only at spaces, so addresses stay whole. Columns are told apart from tables by the text on both sides of the space between them; see `ocr/layout.rs`. The tests draw full screens of text and fail under 95% of the words. The saved shortcut keeps its id, `copy_text`.

## A link that takes a capture does not open the library

- **Date:** 2026-12-29
- **Decision:** When a `betterscreenshoot://` link opens the app, its action runs as soon as the app is ready. A capture link leaves the library closed, also on the first start of a new version. Until the first setup is finished, a link that opens the app leads to the setup.
- **Why:** People who come from Raycast often have the app closed. The link was lost, and the library opened over what they wanted to capture.
- **Consequences:** macOS delivers that link before `setup`, so it is read from the plugin with `launch_action`, not from the listener. An event sent at start does not reach a page that is still loading: a route for the library waits in `StartRoute`.

## The app carries the licences of what it includes

- **Date:** 2026-12-29
- **Decision:** `THIRD-PARTY-NOTICES.txt` lists the font, icons and npm and Rust packages in the app, with their licence texts. It is generated with `pnpm notices` and goes inside the app.
- **Why:** Most of those licences allow free use only if their notice goes with every copy, and the app did not carry any.
- **Consequences:** CI fails when dependencies change and the file does not. A package without a licence text stops the script: take the text from its repository and add it to `scripts/third-party-licenses/`. Look at the licence of a new dependency before adding it: GPL and AGPL do not fit an app under PolyForm Shield.

## Integrations grow around the links, without a cloud

- **Date:** 2026-12-29
- **Decision:** After Raycast come AI agents (MCP), the macOS share menu and Stream Deck, mixed with new capture and editor features. The packages for launchers and devices are MIT; the app stays under PolyForm Shield. Links take no parameters.
- **Why:** Few people find the app, and each catalogue is another place to find it. Any web page can try to open a link, so a link must not carry file paths or addresses to answer to.
- **Consequences:** No direct uploads to Slack, Notion or Drive. No Alfred workflow for now: workflows need its paid Powerpack, and its Gallery is usually by invitation. Access for AI agents needs its own decision here and is off by default. Every launcher is checked against the actions in `deep_link.rs`. An Apple Developer account is left for later.

## Video comes later, edited with the user's own AI agent

- **Date:** 2026-12-29
- **Decision:** Recording stays GIF only for now. Video with an editor is a goal for later, and people will be able to connect their own AI agent to it. This replaces the roadmap rule against a video editor.
- **Why:** Captures, the editor and the integrations matter more today. An agent the user already has needs no servers or keys from us.
- **Consequences:** The MCP server is the base for it and comes first. The app does not call an AI service itself. AGENTS.md and PRODUCT.md keep saying "GIF only" until video ships.

## Scrolling captures follow the screen at 60 frames per second

- **Date:** 2026-12-29
- **Decision:** A scrolling capture reads the region from a ScreenCaptureKit stream, and stitches in another thread. Each part of the page that changed votes for how far it moved, and the comparison of whole rows only decides when the vote is not clear. The page is followed down and up, and each row is kept from the frame that showed it away from the edges. The user still scrolls: scrolling for them needs Accessibility, which the app does not ask for.
- **Why:** With a picture every 90 ms, a normal scroll in a short region moved further than the region between two pictures, and the app asked to go back up. A video, pictures that load late or a header that shrinks also made most frames fail.
- **Consequences:** ScreenCaptureKit exists from macOS 12.3 and the app runs on 12.0, so it is loaded at run time and never linked. Without it, the region is grabbed over and over. The system does not leave protected windows out of a stream, so the bar and the outline are left out by number. A stream sends nothing while the screen is still: do not wait for a frame to answer a button. `scroll_joins.rs` has the page types and speeds that must join exactly; its ignored tests report on many more.

## A scrolling capture can start from a window

- **Date:** 2026-12-29
- **Decision:** In the scrolling selector a click picks the window under the pointer and a drag picks a region. Of a window, only the part that scrolls is kept: what never changes above, below or beside it is cut off when the user finishes.
- **Why:** Drawing a region around a page is slow and easy to get wrong. macOS gives the frame of a window but not where the page starts inside it: that needs Accessibility, which the app does not ask for. Watching what moves works in any app.
- **Consequences:** A header, banner or side panel of the page that never moves is cut off as well, as if it were part of the browser; dragging a region keeps it. A side column is kept if anything in it changes, because cutting text is worse than keeping a panel. The region is what is on screen, so another window on top of the page is captured too.

## Copying text from the screen leaves no capture

- **Date:** 2026-12-29
- **Decision:** "Copy text" picks a region with the macOS selector, copies its text or QR code and saves nothing. A QR code that covers at least a tenth of the region is copied instead of the text; a smaller one, only when there is no text. The address in a code is never opened.
- **Why:** People who want the text do not want one more picture in their library. Whoever frames a code wants the code, and a small one in the corner of a page is not what they are reading. A code can lead anywhere, so opening it is up to the user.
- **Consequences:** A short message near the bottom of the screen says what was copied, because nothing else shows it. It lives in `notice.rs`, never takes the keyboard and clicks go through it; use it for other actions that leave nothing to see. The capture ends before the reading starts, because macOS can take half a minute the first time. The global action is `capture_text`; `copy_text` is the editor's.

## Repeating a region never repeats an old one

- **Date:** 2026-12-29
- **Decision:** "Repeat last region" captures at once the last region picked with the app's own selector. A setting uses that selector for every region capture; the macOS one stays the default. A capture with the macOS selector makes the app forget the region it knew, and with none to repeat the own selector opens.
- **Why:** The macOS selector returns an image, not a place. If an older region stayed, repeating after ⌘⇧X would silently capture the wrong place, and people who keep the default could never pick another one.
- **Consequences:** The region lives in memory, in `last_region.rs`, not in the settings: the settings window saves the whole object and would overwrite it. It is repeated only on the same screen at the same size. The capture delay does not apply, as in any region capture. Regions for a GIF, a scrolling page or copying text do not count.

## A capture that is shown nowhere is never lost

- **Date:** 2026-12-29
- **Decision:** A capture can be only copied and saved, without a thumbnail or the editor. A short message says which of the two happened. If the settings do neither, the thumbnail appears anyway; if copying or saving fails, the editor opens, as with the other choices.
- **Why:** People who capture many times in a row do not want a window each time. But a capture that is not shown, copied or saved would be gone without a word.
- **Consequences:** `shown_in` in `commands/capture.rs` decides it for stills, scrolling captures and GIFs. The thumbnail stays the default.

## The app is called Zashot

- **Date:** 2026-12-29. Replaces the name in every earlier entry.
- **Decision:** Better Screenshoot becomes Zashot, from "¡zas!" and "screenshot", in the app, the DMG, the cask, the Raycast extension and the documents. What installed copies depend on keeps the old name: the bundle identifier, the certificate, the updater key, the program inside the bundle, the `betterscreenshoot://` links, the database, the folder of the copies and the login item.
- **Why:** The old name read as a misspelling, a search for it showed guides and other apps, and it was easy to confuse with BetterShot, a similar and better known app. Few people had installed it, so changing it was cheap.
- **Consequences:** `scripts/app-name.test.mjs` fails if one of the kept names changes. The updater keeps the file it replaces, so the first start renames `Better Screenshoot.app` to `Zashot.app`; from the DMG it closes the old app and moves it to the Trash (`bundle_name.rs`). It only touches an app with the same identifier and no newer version. Since 0.13.1 it also renames the ones Homebrew installed, because most people update from the app and then could not find Zashot. `brew upgrade` and `brew uninstall` fail if the file they installed is gone, so the app changes Homebrew's record at the same time (`homebrew_record.rs`). If the record is not the expected one, the app keeps its old name. The tap renames the cask with `cask_renames.json`, and the release tells it the name of the app. Captures already in `Pictures/BetterScreenshoot` stay there. The Raycast extension keeps its address in the Store. Never reuse the old cask name.

## The GitHub repository is called zashot

- **Date:** 2026-12-29. Replaces "The GitHub repository goes back to better-screenshoot".
- **Decision:** The repository is `sriverogalan/zashot`, and every address points to it, the updater's included. The local folders, the npm and Cargo packages and the address in the Raycast Store keep the old name.
- **Why:** People look for the app by its name, and the videos and posts show this address.
- **Consequences:** Never create a repository called `better-screenshoot` or `better-screenshot`. Versions up to 0.12 look for updates at those addresses and depend on GitHub's redirect.

## The app says what is new after each update

- **Date:** 2026-12-30
- **Decision:** The first start after an update shows the changes in the library window, once, with those of every version the user skipped. Settings > Updates keeps the list. The text is the release notes, which now have a translation per language in `docs/release-notes/<language>/`. A first install shows nothing.
- **Why:** The notes only appeared before updating, cut to three lines and in English, so people did not find out about new features.
- **Consequences:** A version needs its notes in the six languages: `changelog.test.ts` fails without them. The notes travel inside the app, so reading them needs no network. Versions before 0.12.0 are not translated and are not listed. The version that ran before is in the `last-version` file of the data folder.

## Repeating a region is only a shortcut, off by default

- **Date:** 2026-12-30. Changes where "Repeating a region never repeats an old one" shows the action; the rest of that entry stands.
- **Decision:** "Repeat last region" is no longer in the menu bar panel, the library or the Raycast extension. It is a shortcut without a key, at the end of Settings > Shortcuts, for people who look for it.
- **Why:** Few people capture the same place many times a day, and with the macOS selector, the default, it cannot repeat the usual captures. It took room next to the actions everyone uses.
- **Consequences:** The `betterscreenshoot://capture-repeat` link stays, because 0.13.0 published it. Settings saved by 0.13.0 keep the shortcut it came with (⌘⇧⌥R): nothing tells it apart from one the user chose.

## A scrolling capture goes both ways

- **Date:** 2026-12-30. Adds to "Scrolling captures follow the screen at 60 frames per second".
- **Decision:** The page grows at whichever end the user scrolls to, so a capture can start at the bottom and go up, or in the middle and go both ways. There is no setting for it: the scroll says which way.
- **Why:** Chats and logs open at the end. The app followed the page up but threw away everything above the first frame, so starting at the bottom captured nothing more, without a word.
- **Consequences:** On repeated rows a move up can look like one down; then it is taken to go on the way it was going. When a page bounces at an end, macOS shows nothing beyond it for a moment, and those empty rows are left out unless the user stops there. The joining tests run every page up as well as down.

## In a window, the page is what moves as far as the scroll

- **Date:** 2026-12-30. Replaces how "A scrolling capture can start from a window" finds the part that scrolls.
- **Decision:** What goes exactly as far as the scroll is the page. What stays, or changes some other way all the time, is not, and is cut off: a badge or the section being read in a side panel, a tab that loads, a line count, a minimap, a translucent bar. A panel that goes up with the page before it sticks is kept whole.
- **Why:** Up to 0.13.2 any change made something part of the page, so one unread badge kept the whole side panel. In 104 drawn windows of 26 kinds, 36 were cut right before and 101 now. It was also tried on public websites, and on TextEdit, Preview, System Settings, Font Book, Tips, VS Code and Brave.
- **Consequences:** When it is not clear, it is kept, because cutting text is worse. So a minimap may stay in a very short scroll, and so may a live chat beside the page that moves when the page does. Between a panel without a border and the page, some empty paper is left.
