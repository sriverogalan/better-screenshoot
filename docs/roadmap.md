# Roadmap

Ideas, not promises. Nothing here is built until it ships in a release, and the app and README must not present it before then. From the audit of 2026-12-17.

## 0.10: daily use

1. **After capture: open the editor, or only copy and save.** Then a floating thumbnail after each capture that you can drag into other apps, as macOS does.
2. **A shortcut to copy the text or a QR code of a region**, without opening the editor.
3. **Search the history by the text in a capture.** OCR and the database already exist; connect them. This is the feature that can set the app apart: a local, free history you can search by content.
4. **Backgrounds:** margin, rounded corners and shadow for sharing.

## Later

- Automatic redaction of emails, cards, IPs and keys, designed together with re-editable annotations, since both raise the question of keeping the unredacted original.
- Repeat the last region.
- Share with the macOS share menu (AirDrop, Messages, Mail).
- MP4 recording only if people ask for it.

## Order that must be kept

- Set `auto_updates true` in the cask one version after the first one that shows the update notice.
- Turn on a strict CSP only once CI has a startup test.
- Backgrounds apply only to Copy and Save as… until annotations can be re-edited, because Save flattens them into the file.
- The OCR index reads the final file again after pixelating, so hidden text never stays in the index, and the index is left out of the data backups.
- Migrate and test the cask `postflight` before 2027-12-11.

## What not to do

- No own cloud or share links. They need servers, moderation and support, and they break the local first promise.
- No video editor to compete with CleanShot (auto zoom, camera, motion blur).
- No redaction or search through an external AI service. macOS Vision does it on the Mac.
- Nothing that is free today becomes paid.
- No Cloud or Team features announced before they are built.
- Do not replace the macOS region selector. The own selector stays an option.

See [decisions.md](decisions.md) for the decisions behind these rules.
