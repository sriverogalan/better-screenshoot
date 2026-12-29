# Roadmap

Ideas, not promises. Nothing here is built until it ships in a release, and the app and README must not present it before then. From the audit of 2026-12-17 and the plan of 2026-12-29.

**Not sure what to do next? Take the first open item of "Next".** When something ships, delete it from here: the release notes keep the record.

## The goal

The best free screenshot app for the Mac: as good as CleanShot X at capturing and marking up, local, and easy to control from other tools and AI agents. Not a copy of every CleanShot feature.

## Next, in this order

Integrations and features take turns: an integration brings new people, a feature gives them a reason to stay. One PR per feature, and each step can ship alone.

1. **Faster captures.**
   - A shortcut to copy the text or a QR code of a region, without opening the editor. Reuse the OCR in `capture-core`.
   - Repeat the last region, with the own selector as an option.
   - After capture: only copy and save, as a third choice next to the editor and the thumbnail.
   - Each new action also needs its link, and its command in Raycast. Publish the app first.
2. **Editor.**
   - Ellipse, line, filled rectangle and spotlight.
   - Backgrounds: margin, rounded corners, shadow, and a color or gradient.
3. **Ship the CLI.** The README mentions it, but no release includes it.
   - First find out which app macOS asks to allow Screen Recording when the CLI captures from a terminal.
   - Bundle it with `externalBin`, in a Tauri config used only for packaging, and check its signature in `macos-signing.sh verify`.
   - `capture` and `windows` must respect **Allow external control**, base64 becomes optional, and errors need clear messages.
   - Run its tests in CI, and use one name in [api.md](api.md).
4. **AI agents (MCP).** `better-screenshoot-cli mcp`, a local server over stdio, for Claude Code, Cursor, Gemini CLI and others.
   - Read the latest saved captures, list windows, and capture a screen or a window. It deletes and changes nothing.
   - Off by default, with its own setting. The setting must say that images and window titles can leave the Mac through the agent, and must not promise to stop an agent that can already read the folder.
   - Write its decision in [decisions.md](decisions.md) before any code.
5. **Share with the macOS share menu** (AirDrop, Messages, Mail), from the editor, the thumbnail and the history. The thumbnail must not close while the menu is open.
6. **Stream Deck.** A plugin with one button per action. Its SDK cannot open our links, so it has to run `/usr/bin/open`: check first that Elgato allows it.
7. **What sets the app apart.**
   - Search the history by the text in a capture. OCR and the database already exist; connect them.
   - Annotations that can be edited again after saving. Design it together with automatic redaction, since both raise the question of keeping the unredacted original.

## Compared with CleanShot X

Checked against [its feature list](https://cleanshot.com/features) on 2026-12-29.

| Area | Still missing here |
|:--|:--|
| Capture | Repeat the last region, freeze the screen, magnifier, all-in-one mode, background for window captures |
| Editor | Ellipse, line, filled rectangle, spotlight, curved arrow, rotate, combine images, backgrounds, editable annotations |
| Text | Copy text or a QR code straight from a region |
| Thumbnail and pins | Bring back the last thumbnail, opacity, click through a pin |
| Recording | MP4, microphone, system audio, camera, clicks, keystrokes, video editor |
| Cloud | Left out on purpose |

Already better here: free, macOS 12, and a history that does not expire, with tags and favourites.

## Later

- What people ask for from the table above: freeze, magnifier, combine images, all-in-one mode, pin opacity.
- Automatic redaction of emails, cards, IPs and keys, on the Mac.
- **Video that an AI agent can edit.** First MP4 with audio, then a basic editor, then MCP tools so that the user's own agent can cut, zoom or add titles. It needs its own plan. Until then, recording is GIF only.
- Apple Shortcuts: today, the "Open URLs" action works with our links. Native actions need a study first.
- Apple Developer account, for work Macs and direct downloads. It makes every user grant Screen Recording once more.

## Be found

- Topics and a homepage for the GitHub repository.
- One post with a short GIF for each release or integration.
- Without telemetry, the signs to watch are GitHub stars, Raycast installs, and strangers who open issues. First target: 100 stars and 10 of those people. Reaching it is a good moment to pay for the Apple Developer account.
- Ask people who tried the app if they still use it two weeks later, and why not.

## Order that must be kept

- Set `auto_updates true` in the cask one version after the first one that shows the update notice.
- Turn on a strict CSP only once CI has a startup test.
- Backgrounds apply only to Copy and Save as… until annotations can be re-edited, because Save flattens them into the file.
- The OCR index reads the final file again after pixelating, so hidden text never stays in the index, and the index is left out of the data backups.

## What not to do

- No own cloud or share links. They need servers, moderation and support, and they break the local first promise.
- No video editor for now. It comes after everything in "Next", with its own plan.
- No redaction or search through an external AI service. macOS Vision does it on the Mac.
- Nothing that is free today becomes paid.
- No Alfred workflow for now. Workflows need Alfred's paid Powerpack, and its Gallery is usually by invitation, so it would reach few people.
- No feature announced before it is built.
- Do not replace the macOS region selector. The own selector stays an option.

See [decisions.md](decisions.md) for the decisions behind these rules.
