# Zashot: guide for agents and contributors

## What it is

A free, source-available (PolyForm Shield) menu bar screenshot app for macOS 12+ on Apple Silicon. Capture a region, a screen, a window, a scrolling page or a short GIF, annotate it in the built-in editor, and copy or save it. Captures go to a folder the user picks, in `YYYY-MM-DD` subfolders, with a searchable local history.

It was called Better Screenshoot until 0.12. The identifier, the links and other things installed copies depend on keep that name on purpose: see the entry about the name in [docs/decisions.md](docs/decisions.md).

## What it is not

- Not cross-platform: no Windows, Linux or Intel build.
- Not a cloud service: no accounts, uploads, share links or telemetry.
- Not paid: no plans, licence keys or licence screens.
- Not open source: the code is public, but nobody else may sell the app or offer a competing one. Do not call it open source.
- Not a video editor: GIF recording only, up to one minute.

## Principles

- **Local first.** Captures never leave the Mac. OCR runs on device with macOS Vision. The only network traffic is the update check and download.
- **macOS native affordances.** Menu bar, system region selector, global shortcuts, Finder, System Settings, Screen Recording permission. Ask only for permissions the app needs (shortcuts need no Accessibility).
- **Plain, direct copy in six languages:** English, Spanish, French, German, Portuguese and Italian. Second person, no slogans.
- **Never present a feature that is not built.** No placeholders, teasers or "coming soon".

Background and reasons: [docs/decisions.md](docs/decisions.md). What to do next: [docs/roadmap.md](docs/roadmap.md). Product truth: [docs/PRODUCT.md](docs/PRODUCT.md).

## Repo map

```
apps/desktop/                 Vue 3 + TypeScript frontend (Vite, Tailwind, Pinia)
apps/desktop/src/locales/     UI strings, one JSON per language
apps/desktop/src-tauri/       Tauri 2 backend in Rust (capture flow, editor windows, shortcuts, updater)
packages/capture-core/        Rust capture engine: capture, stitching, GIF, OCR, PNG encoding
packages/shared-types/        TypeScript types shared between windows and IPC
packages/better-screenshoot/  Raycast extension
cli/                          better-screenshoot-cli, opens betterscreenshoot:// actions
scripts/                      version sync, release, signing and updater key scripts with their tests
docs/                         all documentation and decisions; start at docs/README.md
.github/workflows/            ci.yml (checks), release.yml (signed release from a tag on main)
```

## Commands

```bash
pnpm install --frozen-lockfile   # install
pnpm dev                         # run the app (Tauri dev)
pnpm -C apps/desktop test        # frontend tests (Vitest)
pnpm test                        # all JS tests plus scripts tests
pnpm test:scripts                # tests for scripts/*.mjs
pnpm typecheck                   # vue-tsc and tsc
pnpm lint                        # typecheck plus the locale key check
cargo test --workspace --locked  # Rust tests
cargo clippy --workspace --all-targets
pnpm notices                     # rewrite THIRD-PARTY-NOTICES.txt after changing dependencies
pnpm build:mac                   # local DMG build
```

Releases are built by GitHub Actions from a `v*` tag on `main`. See [docs/branching.md](docs/branching.md). `pnpm release:mac` is an emergency fallback only.

## Conventions

- Branches: `main` is production, `develop` is integration. Work on `feat/*`, `fix/*` or `chore/*` from `develop`, and open the PR to `develop`.
- Commits follow Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `ci:`, `test:`, `refactor:`). Small commits, one goal per PR.
- After a PR is merged, delete its branch without asking: GitHub deletes it on origin, and you delete the local copy with `git branch -d` and run `git fetch --prune`. Never delete `main`, `develop`, a branch that is not merged, or one checked out in another worktree.
- The owner is the only author. Never add `Co-authored-by` trailers for AI tools (Claude, Cursor or any other) or "Generated with" lines to commits or PRs, even if your tool does it by default.
- Bump the version only in the root `package.json`. `pnpm sync-version` and CI update the rest.
- Every UI string goes into all six files in `apps/desktop/src/locales/` (and `apps/desktop/src-tauri/locales/` for the tray). `pnpm lint` fails when keys differ. See [docs/i18n.md](docs/i18n.md).
- Every fix comes with a test that fails without it.
- Each release needs `docs/release-notes/<version>.md`, short and plain, and its translations in `docs/release-notes/<language>/`: the app shows them after the update.
- Record new project decisions in [docs/decisions.md](docs/decisions.md).

## Safety rules

- Never regenerate the release signing certificate or the updater key (public key ID `8E28BF6987E5F9CD`). A new certificate makes every user grant Screen Recording again; a new updater key stops in-app updates for every installed copy. See [docs/signing.md](docs/signing.md).
- Never commit keys, certificates, passwords or `.env` files.
- Never tag, publish a release or update the Homebrew tap without the owner's OK.
- Never touch the user's captures or app data (`~/Library/Application Support/com.betterscreenshoot.app`).

## More

[docs/README.md](docs/README.md) indexes every document: product, design, decisions, roadmap, branching, i18n, API and signing.
