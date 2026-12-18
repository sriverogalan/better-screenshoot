# Release signing

macOS ties permissions such as Screen Recording to the app's *designated requirement*.

| Signature | Requirement | After an update |
|---|---|---|
| Ad-hoc (`signingIdentity: "-"`) | `cdhash H"..."`, different in every build | The permission stops applying, although System Settings still shows it as on |
| Our certificate | `identifier "com.betterscreenshoot.app" and certificate leaf = H"..."`, the same in every build | The requirement still matches |

The certificate is self-signed. It gives the app a stable identity, not Apple's approval: Gatekeeper still blocks a direct download, so the Homebrew and `xattr` steps stay the same. The first release signed with it is a new identity too, so users allow Screen Recording one last time. The app guides them.

## Set it up once

```bash
./scripts/create-signing-certificate.sh
```

It asks nothing, writes `certificate.p12` and `password.txt` to `~/.better-screenshoot-signing`, readable only by you, and prints the next steps. It never prints the key or the password, and it refuses to write inside a git repository or to replace an existing certificate.

1. **Back up** both files in a password manager, in one entry. GitHub does not show a secret again, so this is the only copy you can recover. Losing it means a new certificate, a new identity, and every user losing the permission once more.
2. Store them in the repository:

   | Name | Kind | Content |
   |---|---|---|
   | `MACOS_CERTIFICATE` | Secret | `certificate.p12` in base64 |
   | `MACOS_CERTIFICATE_PASSWORD` | Secret | `password.txt` |
   | `MACOS_CERTIFICATE_SHA1` | Variable | The SHA-1 the script prints |

3. Check the backup, then delete the folder.

The variable is a safeguard. With it set, a release fails if the secrets are missing or hold another certificate, instead of changing the identity silently.

## What a release does

`release.yml` and `scripts/release-mac.sh` both use `scripts/macos-signing.sh`:

1. Import the certificate into a temporary keychain and pass its SHA-1 to Tauri as `APPLE_SIGNING_IDENTITY`.
2. Build. In GitHub Actions the release stays a draft at this point.
3. Check the app inside the DMG and inside the updater archive. An ad-hoc signature or another certificate fails the release, and the draft is not published.
4. Remove the keychain and publish.

With none of the three values set, the release is signed ad-hoc as before, with a warning.

Do not rename the secrets to `APPLE_CERTIFICATE`. Tauri would import the certificate itself, and it only accepts names that Apple issues, such as `Developer ID Application:`.

To check a downloaded release by hand:

```bash
./scripts/macos-signing.sh verify <sha1> Better.Screenshoot_X.Y.Z_aarch64.dmg
```

## The updater key

The in-app updater only installs files signed with the minisign key whose public half is `plugins.updater.pubkey` in `apps/desktop/src-tauri/tauri.conf.json` (key ID `8E28BF6987E5F9CD`). It is not the certificate above: losing it means installed apps can never update themselves again, so **never generate a new one**.

| Where | What |
|---|---|
| GitHub secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Used by `release.yml` |
| `~/.tauri/better-screenshoot.key` | Local copy, the default for `scripts/release-mac.sh` |
| `~/.better-screenshoot-signing/updater/better-screenshoot.key` | Second local copy |
| `~/.better-screenshoot-signing/updater/password.txt` | Its password |

Keep a copy of both files in the password manager too.

`scripts/release-mac.sh` reads the key from `TAURI_SIGNING_PRIVATE_KEY_PATH`, or `~/.tauri/better-screenshoot.key` if it is not set. The password comes from `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, or else from the `password.txt` above. Before it builds anything, the script signs a small test file and compares the key ID in that signature with the public key in `tauri.conf.json`. If they differ it stops and says which key ID it expected. It never prints the key or the password.

The `.tauri/` folder in a local checkout (ignored by git) may still hold the key used up to 0.3.1 (key ID `C1BCC38CE171B37`). Installed apps refuse it, so the script no longer uses it.
