## Get started (macOS)

Full guide: https://github.com/sriverogalan/better-screenshoot#get-started

This build is **not** signed with an Apple Developer certificate. Install via Homebrew to avoid macOS security warnings automatically.

**Updating?** If macOS stops applying the Screen Recording permission, Better Screenshoot tells you when it opens. Press **Repair permission** and allow it again.

### Option 1: Homebrew (recommended)

```sh
brew install --cask sriverogalan/tap/better-screenshoot
```

Open **Better Screenshoot** from Launchpad or Spotlight.
Allow **Screen Recording** (and **Accessibility** for global shortcuts) when prompted.

### Option 2: Direct download (DMG)

1. Download the `.dmg` — **Apple Silicon only** (`*_aarch64.dmg`). There is no Intel build yet; the Homebrew cask stops with a clear message on Intel Macs.
2. Open the `.dmg` and drag **Better Screenshoot** to **Applications**.
3. If macOS says **"Better Screenshoot is damaged and can't be opened"**, run once in Terminal:

   ```sh
   xattr -cr "/Applications/Better Screenshoot.app"
   ```

4. Allow **Screen Recording** (and **Accessibility** for global shortcuts) when prompted.

### Instalación (español)

**¿Actualizas?** Si macOS deja de aplicar el permiso de Grabación de pantalla, Better Screenshoot te avisa al abrirse. Pulsa **Reparar permiso** y vuelve a permitirlo.

**Opción 1 — Homebrew (recomendado):**

```sh
brew install --cask sriverogalan/tap/better-screenshoot
```

**Opción 2 — Descarga directa:**

1. Descarga el `.dmg` — **solo Apple Silicon** (`*_aarch64.dmg`). Todavía no hay build para Intel; el cask de Homebrew se detiene con un mensaje claro en Macs Intel.
2. Abre el `.dmg` y arrastra **Better Screenshoot** a **Aplicaciones**.
3. Si macOS muestra **"Better Screenshoot está dañado y no se puede abrir"**, ejecuta una vez en Terminal:

   ```sh
   xattr -cr "/Applications/Better Screenshoot.app"
   ```

4. Acepta los permisos de **Grabación de pantalla** y **Accesibilidad** cuando se soliciten.

---

Installed apps pick up updater releases from `latest.json` once this release is published.
