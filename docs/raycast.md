# Raycast extension

The extension in `packages/better-screenshoot/` is [published in the Raycast Store](https://www.raycast.com/sriverogalan/better-screenshoot). It opens `betterscreenshoot://` links and depends on the app for everything else. Its README is the page people read in the Store, so keep development notes here.

## Rules

- Every command needs an action in `apps/desktop/src-tauri/src/deep_link.rs`. `pnpm test:scripts` checks it.
- Never rename or remove the `name` of a published command: people lose their hotkey and alias for it.
- The description in `package.json` is one sentence of 50 to 155 characters, and says that the app is needed.
- The licence stays MIT and the lock file is npm's. Raycast requires both.
- A new command only works with app versions that know its action. Publish the app first, and write the minimum version in the extension's README.
- The Store copy can change without us: Raycast updates dependencies and descriptions. Compare it with `extensions/better-screenshoot` in [raycast/extensions](https://github.com/raycast/extensions) before you publish.

## Run it

Open Raycast, then from the repo root:

```bash
pnpm raycast:dev
```

If the commands do not appear, run **Import Extension** in Raycast and choose `packages/better-screenshoot`. Use npm in that folder, not pnpm.

## Publish it

Only with the owner's OK: it opens a public pull request in raycast/extensions.

1. In `packages/better-screenshoot`, run `npm ci`, `npm run build` and `npm run lint`.
2. Try every command in Raycast, also on a Mac without the app.
3. Images for the README go in `media/`, not in `assets/`. The Store copy leaves out `LICENSE`: Raycast covers every extension with its own MIT file.
4. The Store images are in `metadata/`: up to 6 PNG files of 2000 × 1250. Raycast checks them with `scripts/check_metadata_images.py`: one centred window with about 12.5% of margin on every side, and the same background in all of them. Update them when the app changes.
5. Leave `{PR_MERGE_DATE}` in the changelog. Raycast fills it in. After the merge, write the date here too.
6. Run `npm run publish`.
