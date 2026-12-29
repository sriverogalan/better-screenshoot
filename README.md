<div align="center">

<img src="docs/assets/icon.png" width="112" height="112" alt="Zashot icon">

# Zashot

**Screenshots for your Mac, with an editor and a history built in.**

Capture a region, a window, a long page or a GIF from the menu bar.<br>
Mark it up, copy it, and find it again later. Free, and the code is public.

[![Latest version](https://img.shields.io/github/v/release/sriverogalan/better-screenshoot?style=flat-square&label=version&color=1F4E79)](https://github.com/sriverogalan/better-screenshoot/releases/latest)
[![macOS 12 or later](https://img.shields.io/badge/macOS-12%2B-1F4E79?style=flat-square&logo=apple&logoColor=white)](#install)
[![Apple Silicon](https://img.shields.io/badge/Apple%20Silicon-only-1F4E79?style=flat-square)](#install)
[![PolyForm Shield license](https://img.shields.io/badge/license-PolyForm%20Shield-E8B931?style=flat-square)](LICENSE)

[Install](#install) · [Features](#features) · [Shortcuts](#shortcuts) · [Privacy](#privacy) · [Help](#help) · [Development](#development)

https://github.com/user-attachments/assets/b4c5fdd7-bba5-45f4-b534-e1c64cf5284d

</div>

## Install

```sh
brew install --cask sriverogalan/tap/zashot
```

Open the app and it stays in your menu bar. The first time, it helps you allow **Screen Recording**, the permission macOS asks for to capture the screen.

It was called Better Screenshoot before: it is the same app, and it keeps your history and settings.

You need macOS 12 (Monterey) or later and a Mac with Apple Silicon. There is no Intel build.

<details>
<summary><b>Install from the DMG</b></summary>

<br>

1. Download the DMG from the [latest release](https://github.com/sriverogalan/better-screenshoot/releases/latest) and drag the app to Applications.
2. The app is not signed with an Apple Developer certificate, so macOS blocks a direct download. Run this once:

```sh
xattr -cr "/Applications/Zashot.app"
```

Homebrew does this step for you.

</details>

<details>
<summary><b>Uninstall</b></summary>

<br>

```sh
brew uninstall --cask zashot
```

Your captures stay in your folder. To remove your history and settings too, see [where they are](#help).

</details>

## Features

<table>
<tr>
<td width="50%" valign="top">
<img src="docs/assets/feature-scrolling.webp" alt="A long web page being captured, next to the finished tall image">
<h3>Scrolling capture</h3>
<p>Select the content, scroll the page and press <b>Done</b>. You get one tall image, and fixed headers appear only once.</p>
</td>
<td width="50%" valign="top">
<img src="docs/assets/feature-gif.webp" alt="A region of the screen being recorded, with the Stop button below it">
<h3>GIF recording</h3>
<p>Select a region, press <b>Record</b>, then <b>Stop</b>. Up to one minute, saved in your history.</p>
</td>
</tr>
<tr>
<td width="50%" valign="top">
<img src="docs/assets/feature-copy-text.webp" alt="The text of an invoice capture, copied and pasted into a note">
<h3>Copy text</h3>
<p>See the text found in a capture, pick the parts you want and paste them anywhere. macOS reads it on your Mac.</p>
</td>
<td width="50%" valign="top">
<img src="docs/assets/feature-pin.webp" alt="A pinned capture floating above three browser windows">
<h3>Pin on screen</h3>
<p>Keep a capture above every window as a reference while you work.</p>
</td>
</tr>
</table>

### Mark it up in the editor

Arrows, rectangles, numbered steps, text, highlight, pen, pixelate or blur, and crop. Each tool has a one-key shortcut that you can change.

<p align="center">
  <img src="docs/assets/screenshot-editor.png" width="760" alt="The editor, with a rectangle, an arrow and a text note on an example capture">
</p>

### Find it again

Every capture goes to a folder you choose, sorted by date. Search the history by name, date or tag, and mark your favourites.

<p align="center">
  <img src="docs/assets/screenshot-history.png" width="760" alt="The history, with example captures grouped by day">
</p>

### And also

- **Copy text or a QR code from the screen.** Press <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>T</kbd> and select a region: what it says is ready to paste, and no capture is saved.
- **Repeat a region.** Press <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>R</kbd> to capture the same place again without selecting it. The first time, you select it. To repeat every region you capture, choose the app's own selector in **Settings → Capture**.
- **Menu bar panel.** Every kind of capture and your latest ones, one click away.
- **Floating thumbnail.** Each capture appears in a corner. Drag it into another app, copy it, edit it or pin it. In **Settings → Capture** you can open the editor instead, or only copy and save.
- **Capture delay.** Wait 3, 5 or 10 seconds to catch an open menu.
- **Clean desktop.** Leave the desktop icons out of full-screen captures.
- **System shortcuts.** Use the app in place of the macOS captures, and go back whenever you want.
- **Light and dark, in six languages.** English, Spanish, French, German, Portuguese and Italian.
- **Raycast, CLI and URL scheme.** Start a capture from the [Raycast extension](https://www.raycast.com/sriverogalan/better-screenshoot) and other tools. See the [integration guide](docs/api.md).

## Shortcuts

| Action | Shortcut |
|:--|:--|
| Capture region | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>X</kbd> |
| Repeat last region | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>R</kbd> |
| Capture screen | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>S</kbd> |
| Capture window | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>W</kbd> |
| Scrolling capture | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>L</kbd> |
| Record GIF | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>G</kbd> |
| Copy text or QR code | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>⌥</kbd> <kbd>T</kbd> |
| Open history | <kbd>⌘</kbd> <kbd>⇧</kbd> <kbd>H</kbd> |

Change them in **Settings → Shortcuts**. The **Editor** tab has the ones for the editor.

<p align="center">
  <img src="docs/assets/screenshot-settings.png" width="760" alt="The settings window">
</p>

## Privacy

- Your captures never leave your Mac. There are no accounts, uploads or telemetry.
- The app only goes online to check for updates and download them.
- Global shortcuts do not need the Accessibility permission.

## Help

<details>
<summary><b>Capturing does nothing</b></summary>

<br>

Open **System Settings → Privacy & Security → Screen Recording** and turn on Zashot. If the app was already open, restart it.

</details>

<details>
<summary><b>It asks for Screen Recording again after an update</b></summary>

<br>

macOS kept the permission for the previous version, even if System Settings shows it as on. Open the history and press **Repair permission**. macOS asks once more and the app restarts.

</details>

<details>
<summary><b>A global shortcut does not respond</b></summary>

<br>

Open **Settings → Shortcuts**. If macOS refused a shortcut, its row shows a warning: record a different one. If there is no warning, another app may be using the same keys, so try a different combination too.

</details>

<details>
<summary><b>What happens when I save or edit a capture</b></summary>

<br>

**Copy** keeps the editor open. **Save** saves the capture to your history and closes the editor. If you edit a capture from your history, it is saved as a new one and the original stays as it was.

Files go to your folder, inside a subfolder for each day (`YYYY-MM-DD`).

</details>

<details>
<summary><b>Where my history and settings are</b></summary>

<br>

In `~/Library/Application Support/com.betterscreenshoot.app`.

Before each update from the app, a copy goes to `~/Library/Application Support/Better Screenshoot Backups`, which keeps the last three. If the data goes missing in an update, the next start restores it. If it goes missing later, the app asks you first.

To remove everything, delete both folders.

</details>

Something else? [Open an issue](https://github.com/sriverogalan/better-screenshoot/issues/new/choose) and include your macOS version, how many displays you use, and whether the app replaces the macOS captures.

## Development

Built with Tauri 2, Rust, Vue 3 and TypeScript.

```sh
pnpm install
pnpm dev
```

| Read this | For |
|:--|:--|
| [AGENTS.md](AGENTS.md) | Principles, project layout, commands and conventions. Start here. |
| [docs/](docs/README.md) | Every document and project decision |
| [docs/branching.md](docs/branching.md) | Branches, pull requests and how to publish a release |
| [docs/api.md](docs/api.md) | The URL scheme and the CLI |
| [docs/raycast.md](docs/raycast.md) | The Raycast extension: how to run it and publish it |

## License

[PolyForm Shield 1.0.0](LICENSE). In short, and without replacing the license:

- You can use the app for free, at home and at work.
- You can read the code, change it and share it under the same terms.
- You cannot sell it, or use it to offer a product that competes with it, even a free one.

Versions up to 0.11.1 were released under the MIT License and stay under it. The [Raycast extension](packages/better-screenshoot/LICENSE) is still MIT.

The app includes work by others under their own licenses, listed in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

By sending a contribution, you let the owner of the project use it and license it under other terms, including commercial ones.
