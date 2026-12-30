## Get started (macOS)

Full guide: https://github.com/sriverogalan/zashot#install

This build is **not** signed with an Apple Developer certificate. Install via Homebrew to avoid macOS security warnings automatically.

**Updating?** If macOS stops applying the Screen Recording permission, Zashot tells you when it opens. Press **Repair permission** and allow it again.

**Was it called Better Screenshoot?** Yes, it is the same app, with your history and settings. The first time it opens, Zashot moves the old **Better Screenshoot** in **Applications** to the Trash. If you update from the app, it only changes its name.

### Option 1: Homebrew (recommended)

```sh
brew install --cask sriverogalan/tap/zashot
```

Open **Zashot** from Launchpad or Spotlight.
Allow **Screen Recording** when prompted.

### Option 2: Direct download (DMG)

1. Download the `.dmg` — **Apple Silicon only** (`*_aarch64.dmg`). There is no Intel build yet; the Homebrew cask stops with a clear message on Intel Macs.
2. Open the `.dmg` and drag **Zashot** to **Applications**.
3. If macOS says **"Zashot is damaged and can't be opened"**, run once in Terminal:

   ```sh
   xattr -cr "/Applications/Zashot.app"
   ```

4. Allow **Screen Recording** when prompted.

### Instalación (español)

**¿Actualizas?** Si macOS deja de aplicar el permiso de Grabación de pantalla, Zashot te avisa al abrirse. Pulsa **Reparar permiso** y vuelve a permitirlo.

**¿Antes se llamaba Better Screenshoot?** Sí, es la misma app, con tu historial y tus ajustes. La primera vez que se abre, Zashot mueve a la Papelera el **Better Screenshoot** antiguo de **Aplicaciones**. Si actualizas desde la app, solo cambia de nombre.

**Opción 1 — Homebrew (recomendado):**

```sh
brew install --cask sriverogalan/tap/zashot
```

**Opción 2 — Descarga directa:**

1. Descarga el `.dmg` — **solo Apple Silicon** (`*_aarch64.dmg`). Todavía no hay build para Intel; el cask de Homebrew se detiene con un mensaje claro en Macs Intel.
2. Abre el `.dmg` y arrastra **Zashot** a **Aplicaciones**.
3. Si macOS muestra **"Zashot está dañado y no se puede abrir"**, ejecuta una vez en Terminal:

   ```sh
   xattr -cr "/Applications/Zashot.app"
   ```

4. Acepta el permiso de **Grabación de pantalla** cuando se solicite.

---

Installed apps pick up updater releases from `latest.json` once this release is published.
