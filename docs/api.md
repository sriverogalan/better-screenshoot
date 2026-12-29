# Better Screenshoot — Integration API

## URL Scheme

Registered: `betterscreenshoot://`

Requires **Allow external control** to be enabled in Settings.

| URL | Action |
|-----|--------|
| `betterscreenshoot://capture-area` | Opens the region selector |
| `betterscreenshoot://capture-screen` | Captures the primary screen |
| `betterscreenshoot://capture-window` | Opens the window picker |
| `betterscreenshoot://capture-scroll` | Opens the region selector for a scrolling capture |
| `betterscreenshoot://capture-gif` | Opens the region selector for a GIF recording |
| `betterscreenshoot://capture-repeat` | Captures the last region again, or opens the region selector if there is none to repeat. Since version 0.12.1 |
| `betterscreenshoot://capture-text` | Opens the region selector and copies the text or QR code of the region. Since version 0.12.1 |
| `betterscreenshoot://open-history` | Opens history |
| `betterscreenshoot://open-settings` | Opens settings |

If the app is closed, the link opens it and then runs. A capture link leaves the library closed. Until the first setup is finished, the app opens the setup instead.

Up to version 0.11.1, a link that opened the app was lost.

### Example

```bash
open "betterscreenshoot://capture-area"
```

## CLI

Binary: `better-screenshoot`

```bash
# Trigger action via app (GUI)
better-screenshoot-cli open capture-area

# Headless capture
better-screenshoot-cli capture --output ~/Desktop/shot.png screen
better-screenshoot-cli capture --output shot.png --json window 12345
better-screenshoot-cli capture --output region.png region --display 0 --x 100 --y 100 --width 400 --height 300

# List displays and windows
better-screenshoot displays
better-screenshoot windows
```

## Raycast

The [Raycast extension](https://www.raycast.com/sriverogalan/better-screenshoot) has one command for each URL above. To work on it or publish it, see [raycast.md](raycast.md).

## Permissions (macOS)

- **Screen Recording** — required for captures
