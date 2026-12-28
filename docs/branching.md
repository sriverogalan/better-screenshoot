# Branch rules

## Main branches

| Branch | Purpose |
|---|---|
| `main` | Production. Always deployable. Releases are cut from here. |
| `develop` | Integration branch. Day-to-day work merges here first. |
| `feat/*` | New features |
| `fix/*` | Bug fixes |
| `chore/*` | CI, dependencies, docs, refactors without behavior changes |
| `release/*` | Version preparation (optional) |

## Workflow

1. Create a branch from up-to-date `develop` (or `main` for hotfixes):
   ```bash
   git checkout develop
   git pull origin develop
   git checkout -b feat/my-change
   ```
2. Small, descriptive commits (Conventional Commits: `feat:`, `fix:`, `chore:`, `docs:`, `ci:`, `test:`, `refactor:`). One PR has one goal.
3. Open a PR to `develop` (or `main` for hotfixes). Title: `[better-screenshoot] Clear description`.
4. Wait for green CI (`sync-version`, `frontend`, `rust` → `ci-success`).
5. Merge (squash recommended for a clean history).
6. Delete the merged branch. GitHub deletes it on origin when the PR is merged ("Automatically delete head branches" is on). Delete the local copy too:
   ```bash
   git checkout develop
   git pull --prune origin develop
   git branch -d feat/my-change
   ```
   `-d` refuses a branch that is not merged; do not force it with `-D`. `main` and `develop` are never deleted: their protection blocks it.
7. Open a PR from `develop` → `main` when ready to ship.

## `main` / `develop` protection

Configure these rules in GitHub (Settings → Branches → Add rule):

- **Branch name patterns:** `main`, `develop`
- Require a pull request before merging
- Require status checks to pass: `ci-success`
- Do not allow bypassing the above settings
- Restrict pushes (optional): admins only or no direct pushes

### Apply with script

After `gh auth login`:

```bash
./scripts/setup-branch-protection.sh
```

## Releases and versions

- Bump the version in the **root** `package.json` only.
- On pull requests, CI runs `pnpm sync-version` and commits the matching updates to `Cargo.toml`, `tauri.conf.json`, and workspace `package.json` files.
- On `main` / `develop` pushes, CI fails if any of those files drift from the root version.
- Tags follow semver: `v0.2.0`, `v0.2.1`, `v1.0.0`.
- **Tag only from `main`**, after merging the release PR. The tag version (without `v`) must match root `package.json`.

### Official path (GitHub Actions)

Pushing a `v*` tag on `main` runs [`.github/workflows/release.yml`](../.github/workflows/release.yml):

1. Checks that the tag commit is on `main` and that the tag matches `package.json`
2. Builds the release notes from `docs/release-notes/<version>.md` (what changed) and `docs/release-install-notes.md`. It stops if the first file is missing or still has `TODO` lines.
3. Builds a draft GitHub Release (DMG + updater artifacts), checks its signature, puts what changed in `latest.json`, and publishes it. See [signing.md](signing.md).
4. Dispatches an update to the Homebrew tap, which lives in its own repository (`sriverogalan/homebrew-tap`)

```bash
git checkout main
git pull origin main
git tag v0.2.0
git push origin v0.2.0
# Watch: gh run watch --workflow=release.yml
```

### Fallback (local emergency only)

If Actions cannot publish (signing secrets down, runner outage), use the local script. Prefer fixing Actions and re-tagging when possible.

```bash
pnpm release:mac v0.2.0
```

To keep the app's identity, set `MACOS_CERTIFICATE`, `MACOS_CERTIFICATE_PASSWORD` and `MACOS_CERTIFICATE_SHA1` first (see [signing.md](signing.md)). Without them the build is signed ad-hoc and users lose the Screen Recording permission.

`scripts/release-mac.sh` only runs on `main`, builds and signs on your Mac, and uploads a draft release. You still need to publish the draft and update Homebrew afterwards.

## What not to do

- Don't push directly to `main` or `develop` (except agreed hotfixes).
- Don't create tags from feature branches.
- Don't leave merged branches on origin.
- Don't add AI tools as co-authors of commits or PRs.
- Don't mix version bumps with unrelated feature changes.
- Don't treat `pnpm release:mac` as the normal release path.
- Don't swap files inside an installed app or keep a copy of the program in the data folder. For a program outside `Name.app/Contents/MacOS`, the updater replaces the whole folder it is in.
