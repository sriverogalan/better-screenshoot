# homebrew-tap

Homebrew tap for [Better Screenshoot](https://github.com/sriverogalan/better-screenshoot).

This repository is `sriverogalan/homebrew-tap`, so Homebrew addresses it as
`sriverogalan/tap`.

## Install

```sh
brew install --cask sriverogalan/tap/better-screenshoot
```

Apple Silicon only. There is no Intel build yet; the cask stops with a clear
message on Intel Macs.

## Update

```sh
brew upgrade --cask better-screenshoot
```

## How the cask is kept up to date

Pushing a `v*` tag in the main repo runs `.github/workflows/release.yml`, which:

1. Builds, signs and publishes the DMG.
2. Dispatches an update to this tap with the new `version` and arm64 `sha256`.
3. Opens a `chore/sync-homebrew-cask-<version>` PR in the main repo to keep
   `homebrew-tap/Casks/better-screenshoot.rb` in step with this one.

No manual step is needed. If a cask bump ever has to be done by hand, take the
`version` and the **arm64** `sha256` from the published DMG:

```sh
shasum -a 256 Better.Screenshoot_<version>_aarch64.dmg
```
