# Alfred workflow

The workflow in `packages/alfred/` lists the app's actions in [Alfred](https://www.alfredapp.com) with the `shot` keyword and opens `betterscreenshoot://` links. It is not published yet, so the root README must not mention it. Workflows need Alfred's paid Powerpack.

## How it is built

- `workflow/info.plist` is the workflow itself: its blocks, its version and the instructions people read in Alfred.
- `workflow/actions.json` has the rows, and `workflow/list-actions` prints them. If the app is missing, the only row opens the install guide.
- `workflow/run-action` opens the link.
- The icons come from the Raycast extension. `scripts/build-alfred.sh` copies them, so change them there.

## Rules

- Every row needs an action in `apps/desktop/src-tauri/src/deep_link.rs`, and the other way round. `pnpm test:scripts` checks it.
- Never change the bundle ID, `com.betterscreenshoot.alfred`, or the `keyword` variable once it is published: Alfred would install a second copy, or people would lose their keyword.
- The licence is MIT, like the Raycast extension.
- No binaries, downloads or automatic updates. The [Alfred Gallery](https://alfred.app/submit/) refuses them.

## Try it

```bash
pnpm alfred:build
open packages/alfred/dist/better-screenshoot.alfredworkflow
```

Run every action with the app open, closed and with **Allow external control** off. Then try the keyword on a Mac without the app.

If you edit the workflow in Alfred, export it and copy its `info.plist` back.

## Publish it

Only with the owner's OK.

1. Raise the version in `info.plist` and build the file.
2. Add a screenshot of the list to the instructions, as the Gallery's [style guide](https://alfred.app/submit/styleguide/) asks.
3. Share it in the Alfred forum, under Share your Workflows. The Gallery usually comes later, by invitation.
4. Add it to the root README, `api.md` and `PRODUCT.md`.
