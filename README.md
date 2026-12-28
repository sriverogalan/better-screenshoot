<p align="center">
  <img src="docs/assets/icon.png" width="128" height="128" alt="Better Screenshoot icon">
</p>

<h1 align="center">Better Screenshoot</h1>

<p align="center">
  <strong>Screenshots with a built-in editor, global shortcuts, and history.</strong><br>
  macOS only · lives in the menu bar · annotate and share in seconds.
</p>

<p align="center">
  <a href="https://github.com/sriverogalan/better-screenshoot/releases/latest"><img src="https://img.shields.io/github/v/release/sriverogalan/better-screenshoot?style=flat-square&label=version&color=0A84FF" alt="Latest version"></a>
  <a href="#install"><img src="https://img.shields.io/badge/macOS-12%2B-black?style=flat-square" alt="macOS 12+"></a>
  <a href="#install"><img src="https://img.shields.io/badge/Homebrew-cask-0A84FF?style=flat-square" alt="Homebrew"></a>
  <a href="https://github.com/sriverogalan/better-screenshoot/issues/new/choose"><img src="https://img.shields.io/badge/Feedback-open%20an%20issue-success?style=flat-square" alt="Feedback"></a>
</p>

<p align="center">
  <img src="docs/assets/hero.png" alt="Better Screenshoot menu bar panel and editor with an annotated example capture" width="920">
</p>

---

## Demo (macOS)

<p align="center">
  <img src="docs/assets/demo.webp" alt="Demo: capture a region, mark it up, capture a scrolling page, record a GIF, copy text, pin a capture, use a delay, search the history, change theme, language and shortcuts" width="920">
</p>

<details>
<summary>Full quality video with sound</summary>

[Watch demo.mp4 (one minute, 1080p)](docs/assets/demo.mp4)

</details>

## Install

```sh
brew install --cask sriverogalan/tap/better-screenshoot
```

Uninstall:

```sh
brew uninstall --cask better-screenshoot
```

> **Requirements:** macOS 12.0 (Monterey) or later · **Apple Silicon only** (no Intel build yet) · **Screen Recording** permission (the app walks you through it on first launch).

<details>
<summary>Installing from the DMG instead</summary>

The releases are not signed with an Apple Developer certificate, so macOS blocks a
direct download. After dragging the app to Applications, run this once:

```sh
xattr -cr "/Applications/Better Screenshoot.app"
```

Homebrew does this for you, which is why it is the recommended path.
</details>

## How to use

1. **Install** with Homebrew and open Better Screenshoot (it lives in the menu bar).
2. **Capture** a region or the full screen from the menu bar panel or with a global shortcut.
3. **Use the thumbnail** that appears in the corner: drag it into another app, or click **Edit** to annotate it (arrows, shapes, text, highlight, blur). In the editor, **Copy** keeps it open, **Save** saves the capture to your history and closes the editor. Edits to a capture from your history are saved as a new capture.
4. Files land in your save folder under dated subfolders (`YYYY-MM-DD`). Browse them in **History**.

## Features

| | |
|---|---|
| **Fast capture** | Region, full screen, or a single window from the menu bar or global shortcuts. |
| **Capture delay** | Wait 3, 5 or 10 seconds before the shot, to capture menus and hover states. |
| **Clean desktop** | Optionally leave desktop icons out of full screen captures. macOS only; your desktop does not change. |
| **Copy text (OCR)** | Extract the text from any capture and paste it. Runs on device with macOS Vision. |
| **Scrolling capture** | Select the content, scroll the page, press **Done**, and get one tall image. Fixed headers appear once. |
| **GIF recording** | Select a region, press **Record**, then **Stop**. Up to one minute, saved to your history. |
| **Floating thumbnail** | Each capture appears in a corner: drag it into another app, copy, edit or pin it. Prefer the editor? Choose it in Settings > Capture. |
| **Pin on screen** | Float a capture above every window as a reference while you work. |
| **Instant editor** | Arrows, rectangles, numbered steps, text, highlight, freehand, pixelate or blur, and precise crop. |
| **Organized library** | Saves into your folder with `YYYY-MM-DD` subfolders. |
| **History** | Reopen past captures anytime. Search by name, date or tag, keep favourites, and tag what matters. |
| **Your shortcuts** | Remap hotkeys, and optionally replace macOS system captures. |

## Screenshots

<p align="center">
  <img src="docs/assets/screenshot-menubar.png" alt="Menu bar panel" width="280">
  &nbsp;
  <img src="docs/assets/screenshot-history.png" alt="History view" width="420">
</p>

<p align="center">
  <img src="docs/assets/screenshot-editor.png" alt="Capture editor on macOS" width="720">
</p>

<p align="center">
  <img src="docs/assets/screenshot-settings.png" alt="macOS-style settings" width="720">
</p>

## Default shortcuts

| Action | Shortcut |
|---|---|
| Capture region | ⌘⇧X |
| Capture screen | ⌘⇧⌥S |
| Capture window | ⌘⇧⌥W |
| Scrolling capture | ⌘⇧⌥L |
| Record GIF | ⌘⇧⌥G |
| Open history | ⌘⇧H |

Change them anytime in **Settings → Shortcuts**, where the **Editor** tab has the editor's own.

## Found a bug? Open an issue

We care about real multi-monitor setups and day-to-day capture flows. If something breaks:

1. Install or update via Homebrew.
2. Reproduce once.
3. File a report → **[New issue](https://github.com/sriverogalan/better-screenshoot/issues/new/choose)**

Please include when you can: macOS version, number of displays, and whether you use app shortcuts or system capture mode.

### Troubleshooting

**Capture does nothing**  
System Settings → Privacy & Security → Screen Recording → enable Better Screenshoot. Restart the app if it was already open.

**It asks for Screen Recording again after an update, but System Settings shows it on**  
macOS kept the permission for the previous version. Open the library and press **Repair permission**: macOS asks once more and the app restarts.

**Global shortcuts do not respond**  
Open Settings → Shortcuts. A shortcut that macOS refused shows a warning on its row; record a different combination. If no row shows a warning, another app may still be catching those keys first, so try a different combination as well. Global shortcuts do not need the Accessibility permission.

**Where your history and settings are**  
In `~/Library/Application Support/com.betterscreenshoot.app`. Before each in-app update the app copies them to `~/Library/Application Support/Better Screenshoot Backups` and keeps the last three copies. If the data goes missing in an update, the next start restores it; if it goes missing later, the app asks first. To remove everything, delete both folders.

---

## For developers

**Stack:** Tauri 2 · Vue 3 · TypeScript · Tailwind · Pinia · Rust (`capture-core`) · SQLite

```bash
pnpm install
pnpm dev
```

Read [AGENTS.md](AGENTS.md) first: principles, commands, conventions and safety rules. All documentation and project decisions live in [docs/](docs/README.md).

Do not swap files inside an installed app or keep a copy of the program in the data folder. For a program outside `Name.app/Contents/MacOS`, the updater replaces the whole folder it is in.

```
apps/desktop/                # Tauri + Vue app (Rust backend in src-tauri/)
packages/capture-core/       # Native capture engine
packages/shared-types/       # Shared IPC types
packages/better-screenshoot/ # Raycast extension
cli/                         # better-screenshoot CLI
scripts/                     # Version sync, release and signing scripts
docs/                        # Documentation and decisions
```

Integrations:

```bash
open "betterscreenshoot://capture-area"
better-screenshoot-cli open capture-area
```

Raycast extension: `packages/better-screenshoot/`, run it with `pnpm raycast:dev`.
API: [docs/api.md](docs/api.md) · branching: [docs/branching.md](docs/branching.md) · release signing: [docs/signing.md](docs/signing.md)

### Publishing a release

1. Bump the root `package.json` version, write what changed in `docs/release-notes/X.Y.Z.md`, and open a PR to `develop`.
2. Merge `develop` → `main` (CI must pass).
3. On `main`, tag and push: `git tag vX.Y.Z && git push origin vX.Y.Z`.
4. GitHub Actions (`.github/workflows/release.yml`) builds the DMG, publishes the GitHub Release with those notes, and updates the Homebrew tap (`sriverogalan/homebrew-tap`).

Fallback only if Actions is down: `pnpm release:mac vX.Y.Z` (see [docs/branching.md](docs/branching.md)).

## License

Free and open source under the [MIT License](LICENSE). There are no paid plans.
