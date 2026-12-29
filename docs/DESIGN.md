---
name: Better Screenshoot
description: A macOS menu-bar capture tool that annotates, copies, and files screenshots like a carbon duplicate pad.
colors:
  sheet: "#f7f6f2"
  carbon: "#1f4e79"
  canary: "#e8b931"
  ink: "#14181c"
  muted: "#3d5870"
  mark: "#d23b2f"
  paper: "#ffffff"
  paper-hover: "#f3f1ea"
  rail-mist: "#d5e2ee"
  carbon-wash: "rgb(31 78 121 / 0.08)"
  hairline: "rgb(31 78 121 / 0.16)"
  success: "#1f7a4d"
  success-wash: "#d9efe4"
  success-ink: "#145c38"
  warning: "#9a3412"
  warning-wash: "#f8e6d4"
  warning-line: "#e8c4a8"
  tissue: "#12304c"
  tissue-rail: "#0a1c30"
  tissue-well: "#0e2740"
  tissue-card: "#173a5c"
  tissue-control: "#1b4468"
  tissue-control-hover: "#21527c"
  night-canary: "#f2c84b"
  night-ink: "#f4f7fa"
  night-muted: "#c5d5e4"
  night-tertiary: "#9bb3c9"
  night-carbon: "#8fb4d6"
  night-mark: "#ff6b61"
  night-success: "#7dcea0"
  night-success-ink: "#b7e7cc"
  night-warning: "#f0b429"
  night-warning-ink: "#f8e3b0"
typography:
  display:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "28px"
    fontWeight: 700
    lineHeight: "34px"
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "22px"
    fontWeight: 600
    lineHeight: "28px"
  title:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 700
    lineHeight: "20px"
  body:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: "18px"
  subhead:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "16px"
  caption:
    fontFamily: "Libre Franklin, Helvetica Neue, system-ui, sans-serif"
    fontSize: "11px"
    fontWeight: 400
    lineHeight: "14px"
  mono:
    fontFamily: "ui-monospace, SF Mono, Menlo, monospace"
    fontSize: "12px"
    fontWeight: 400
    lineHeight: "16px"
rounded:
  chip: "5px"
  row: "6px"
  track: "7px"
  control: "8px"
  sheet: "12px"
  pill: "9999px"
spacing:
  tight: "4px"
  control: "8px"
  row: "12px"
  bar: "16px"
  page: "24px"
  grid: "32px"
components:
  button-primary:
    backgroundColor: "{colors.carbon}"
    textColor: "{colors.sheet}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "28px"
  button-secondary:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "28px"
  button-file:
    backgroundColor: "{colors.canary}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 12px"
    height: "28px"
  button-sheet:
    backgroundColor: "{colors.sheet}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    padding: "8px 10px"
  field:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.ink}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 10px"
    height: "28px"
  toggle-on:
    backgroundColor: "{colors.carbon}"
    rounded: "{rounded.pill}"
    height: "20px"
    width: "34px"
  nav-item:
    textColor: "{colors.sheet}"
    typography: "{typography.body}"
    rounded: "{rounded.control}"
    padding: "0 8px"
    height: "32px"
  carbon-sheet:
    backgroundColor: "{colors.paper}"
    rounded: "{rounded.sheet}"
---

# Design System: Better Screenshoot

## Overview

**Creative North Star: "Carbon duplicate pad"**

Better Screenshoot is a carbon duplicate pad (talonario carbón). The daylight desk is a warm top sheet on a carbon-blue rail. A capture is filed when the canary second sheet shows under the thumbnail and when Copy and save is the canary action. The working plate stays small, shortcuts and macOS permissions stay visible, and the product name is spelled Better Screenshoot.

Light appearance is that desk. Dark appearance is the blue carbon tissue, because appearance stays a setting rather than a second product. Structure, type, and radii do not change. Navigation, tools, thickness, toggles, theme selection, and primary buttons are carbon blue or the light top sheet. Canary is not a general accent.

New strokes default to mark red, not shell blue. The interface has no paper grain, no ledger rules, no rainbow tinted icons, and no glass blur used as decoration.

**Key Characteristics:**

- Daylight sheet on a carbon rail; night is the same desk on blue tissue
- Canary reserved for the offset second sheet and Copy and save
- Self-hosted Libre Franklin, with the history date as the large figure
- Annotation default is mark red
- Saved thumbnails sit on an offset canary sheet
- Shortcuts and permission states stay visible

## Colors

The desk is warm paper, carbon blue, and a canary that only files the copy. Night reprints the same roles on blue tissue. Samples in Components are the daylight desk unless a control is listed as fixed.

### Primary

- **Carbon** (#1f4e79): Daylight sidebar, primary-button fill, toggle-on, selected segment, menu-item hover, accent text, and the focus ring. In daylight the accent and the rail are the same blue.
- **Canary** (#e8b931): The filed second sheet and the Copy and save label's ground. Not navigation, tools, thickness, toggles, theme selection, or primary buttons.
- **Mark** (#d23b2f): Daylight danger text and the annotation default. New strokes use this red even when appearance is dark; they do not follow the night mark.
- **Night Carbon** (#8fb4d6): Night accent. Focus rings, accent labels, and links. It is not the night rail and not the night primary button.
- **Night Canary** (#f2c84b): Canary when appearance is dark. Same two jobs as Canary.
- **Night Mark** (#ff6b61): Night danger text. Annotation ink stays Mark.

### Neutral

- **Sheet** (#f7f6f2): Daylight window and content. Also the rail foreground, the fixed light top sheet (leading capture action and selected tool), the toggle thumb, and the focus ring drawn inside a sidebar.
- **Ink** (#14181c): Daylight foreground, and the label on canary and on the light top sheet in both appearances. The ink token does not change at night.
- **Muted** (#3d5870): Daylight secondary text and tertiary text.
- **Paper** (#ffffff): Daylight groups, fields, elevated panels, controls, and the top of a carbon sheet.
- **Paper Hover** (#f3f1ea): Daylight control hover.
- **Rail Mist** (#d5e2ee): Daylight muted text on the rail. Tooltip shortcuts use this same mist.
- **Carbon Wash** (rgb(31 78 121 / 0.08)): Daylight hover fill and the segmented-control track.
- **Hairline** (rgb(31 78 121 / 0.16)): Daylight separators, group borders, and row rules.
- **Success** (#1f7a4d), **Success Wash** (#d9efe4), **Success Ink** (#145c38): Daylight success text, badge fill, and badge label.
- **Warning** (#9a3412), **Warning Wash** (#f8e6d4), **Warning Line** (#e8c4a8): Daylight warning text, banner fill, and banner border.
- **Tissue** (#12304c): Night content field.
- **Tissue Rail** (#0a1c30): Night sidebar. Night primary buttons, toggles, selected segments, and menu hovers use this, not Night Carbon.
- **Tissue Well** (#0e2740): Night window and night fields.
- **Tissue Card** (#173a5c): Night groups and the carbon sheet's top.
- **Tissue Control** (#1b4468): Night elevated panels and controls.
- **Tissue Control Hover** (#21527c): Night control hover.
- **Night Ink** (#f4f7fa): Night foreground and night rail text.
- **Night Muted** (#c5d5e4): Night secondary text and night rail muted text.
- **Night Tertiary** (#9bb3c9): Night placeholders, scrollbars, and quiet icons. Daylight tertiary text is Muted.
- **Night Green** (#7dcea0) and **Night Success Ink** (#b7e7cc): Night success text. The badge fill is Night Green at 16% opacity.
- **Night Warning** (#f0b429) and **Night Warning Ink** (#f8e3b0): Night warning text. The banner fill is Night Warning at 16% opacity, the border at 45%.

Text selection uses the sidebar fill with rail text. Night hairlines are Rail Mist at 16% opacity.

### Named Rules

**The Canary Rule.** Canary is the filed second sheet under a saved thumbnail and the Copy and save action. Navigation, tools, thickness, toggles, theme selection, and primary buttons use carbon blue or the light top sheet (Sheet fill with Ink text), not canary.

**The Two Skins Rule.** Light is the daylight desk. Dark is the blue carbon tissue, because appearance stays a setting. Night substitutes the night tokens in the same roles. The light top sheet, Ink on canary, white on mark, and the sidebar focus ring stay put.

## Typography

**Body font:** Libre Franklin, self-hosted, weights 400–700, with Helvetica Neue, system-ui, and sans-serif behind it. **Mono:** ui-monospace, SF Mono, Menlo, monospace, for paths and the URL scheme only. Shortcuts are Libre Franklin with tabular figures, not mono.

The working plate uses four small steps under one large date. A 17px step exists in the theme and is unused. Onboarding is the only place with a 28px line.

### Hierarchy

- **Display** (700, 28px, line-height 34px, tracking −0.025em): Onboarding welcome only.
- **Headline** (600, 22px, line-height 28px): History date groups. Onboarding step titles reuse this size at weight 700.
- **Title** (700, 15px, line-height 20px): Page headers. Dialog titles and the editor's empty line use this size at weight 600.
- **Body** (400, 13px, line-height 18px): Default UI text. Emphasis is 600. The large onboarding button is 500.
- **Subhead** (400, 12px, line-height 16px): Descriptions, hints, and setting secondary lines.
- **Caption** (400, 11px, line-height 14px): Shortcuts, tool names, versions, thumbnail times, and rail section labels. Section labels are 600. Shortcut strings use tabular figures.
- **Mono** (400, 12px, line-height 16px): Scheme and path strings. The dev binary path uses Caption in this family.

### Named Rules

**The Date Figure Rule.** The history plate's large figure is 22px semibold, and nothing on that plate goes larger. Editor, settings, and the menu bar stay at 15px or smaller. Onboarding's welcome line is the one 28px display.

## Layout

The main window is a fixed 240px sidebar and a fluid content pane. The sidebar holds either the work or the settings, never both (see Navigation). The editor repeats that split at 188px. History lays thumbnails in an auto-fill grid with a 240px minimum and 32px gaps. Settings intro copy measures about 62 characters. Dialogs are 440px wide, padded 20px, and set 12vh from the top. The menu panel and context menus are 200px wide. Page headers are 44px. The editor action bar is 52px.

Spacing walks a 4px grid: 4px tight stacks, 8px control gaps, 12px row padding, 16px toolbar padding, 24px page inset and the gap between settings groups, 32px between history cards. Settings rows are at least 40px tall.

The editor compress label appears from 640px. The byte-size label appears from 1024px. Those are the only two breakpoints in the interface.

## Elevation & Depth

Surfaces stack by tone: window, content, group, then a soft shadow. The carbon sheet is the one structural offset, and it is a second rectangle, not a hard shadow.

### Shadow Vocabulary

- **Control** (`0 1px 2px rgb(20 24 28 / 0.1)`): Buttons, fields, selects, key caps, and the toggle thumb. Night is `0 1px 2px rgb(8 16 28 / 0.28)`.
- **Popover** (`0 12px 28px rgb(20 24 28 / 0.16)`): Dialogs, menus, tooltips, the menu-bar panel, and update prompts. Night is `0 12px 28px rgb(8 16 28 / 0.4)`.
- **Sheet** (`3px 6px 14px rgb(20 24 28 / 0.14)`): The top sheet of a carbon duplicate. Night is `3px 6px 16px rgb(8 16 28 / 0.35)`.
- **Capture frame** (`0 0 0 0.5px rgb(20 24 28 / 0.16), 0 12px 40px rgb(0 0 0 / 0.3), 0 2px 6px rgb(0 0 0 / 0.15)`): The image on the editor stage, with a 3px corner. The hairline darkens to `rgb(20 24 28 / 0.28)` at night.
- **Scrim** (`rgb(0 0 0 / 0.25)`): Dialog overlay. The region overlay dims unselected screen at 45% black.

### Named Rules

**The Second Sheet Rule.** Depth under a saved thumbnail is a canary rectangle offset 8px to the right and 8px down. The top sheet lifts 3px left and 4px up on hover and focus-within, over 280ms. It is not a hard offset shadow. Menu-bar recents use the same form at a 3px offset and an 8px radius.

## Shapes

Controls, fields, nav rows, and the light top sheet use an 8px corner. Groups, dialogs, the menu panel, and the carbon sheet use 12px. Menu rows, tooltips, and the time chip under a thumbnail use 6px. Small buttons, key caps, and selected segments use 5px. The segment track and appearance thumbnails use 7px. Badges, toggles, and color swatches are pills.

Borders are hairlines: a 1px separator on groups, or a 0.5px inset rule between settings rows. The focus ring is 2px solid accent, 2px outside the control. Inside a sidebar the ring is Sheet, so it stays visible on carbon or tissue. Fields focus with a 3px accent ring at 45% mix. Toggles focus with a 3px accent ring at 50%. Disabled buttons and fields drop to 40% opacity.

Motion eases on `cubic-bezier(0.16, 1, 0.3, 1)` for the sheet, dialogs (220ms), and the toggle thumb (200ms). Buttons and swatches settle in 100ms. The menu bar panel enters in 160ms with a slight overshoot, `cubic-bezier(0.2, 0.9, 0.3, 1.1)`. Context menus and tooltips use ease-out at 120ms and 100ms. Reduced motion collapses duration to 1ms.

## Components

Daylight samples below follow the frontmatter. At night, sidebar fills become Tissue Rail, the content pane becomes Tissue, fields become Tissue Well, groups become Tissue Card, controls and elevated panels become Tissue Control, and foreground text becomes Night Ink. Canary, mark, success, and warning become their night tokens. Sheet-and-Ink controls, Ink on canary, white on mark, and the sidebar focus ring stay on the daylight values.

### Buttons

Primary buttons are the sidebar fill with rail text, an 8px corner, 28px tall, padded 12px, with the control shadow. Hover brightens to 110% and press drops to 95%, over 100ms. The small size is 22px tall, 5px corner, subhead type, padded 10px. The large size, used on onboarding, is 36px tall, at least 112px wide, padded 20px, body at weight 500.

Secondary buttons are the control fill with foreground text. Copy and discard is this button and carries no yellow. Hover moves to the control-hover fill.

Copy and save is the canary button with Ink text. Hover darkens to 95%. It is the only canary action.

The leading capture action, in the main rail and the menu bar, and the selected editor tool, thickness, and type size, are the light top sheet: Sheet fill, Ink text, 8px corner, body semibold. That fill is hardcoded, so it stays Sheet in both appearances. Unselected rail tools are rail text with a 10% white hover.

Everything that can be clicked shows the pointing hand, and the arrow once disabled.

### Toggle

The switch is 34×20px, fully rounded, with a 16px Sheet thumb and a 14px travel. On is the sidebar fill. Off is the separator. A 0.5px black ring at 12% sits inside the track. Disabled is 40% opacity.

### Segmented control

The track is the hover fill, 7px corner, 2px padding, with a 0.5px inset hairline. A selected segment is 20px tall, 5px corner, sidebar fill, rail text, subhead semibold. Unselected text is muted.

### Fields

Text fields are 28px tall, 8px corner, field fill, control shadow, body type, padded 10px. Placeholder is tertiary. Select menus are the same corner at 24px tall on the control fill. The hotkey recorder matches the field and, while listening, draws a 2px sidebar ring. Recorded chords use 0.12em tracking.

### Navigation

The sidebar is 240px, sidebar fill, rail text. Rows are 32px, 8px corner, padded 8px, with a 16px icon at stroke 1.75. The current page is a 15% white wash and semibold. Other rows hover at 10% white. A section label is caption semibold in the rail's muted color.

The main rail has two forms, chosen by the page, with the app header fixed in both. The library rail holds the capture actions, a hairline, History, and one Settings row with ⌘, pinned at the bottom. The settings rail holds a Back row that names no other page, a hairline, the Settings label, and the six settings pages, with no capture actions. The swap is instant, with no transition, and keyboard focus moves to the current page. The menu-bar panel follows the same split: captures, recents and History, then Settings and Quit under their own hairline.

The editor tool rail is the same pattern at 188px, except the selected tool is the light top sheet.

### Carbon sheet

The signature. A saved thumbnail is a 12px-radius top sheet on the group fill, with the sheet shadow, sitting on a canary copy inset 8px from the top and left and sticking out 8px to the right and bottom. Hover and focus-within slide the top sheet −3px, −4px. The time and pixel size sit under it in caption tabular figures, on a 6px paper chip. Menu-bar recents use a 3px offset and an 8px radius. Delete is a 28px round control that appears on hover and turns danger-colored.

### Settings group

Groups are 12px radius, group fill, 1px hairline. The label is body semibold. Rows are at least 40px, padded 12px by 8px, with a hairline inset 12px from the sides. Footer help is subhead muted. Groups after the first sit 24px below the previous one. The page header is 44px, title bold, with an optional subhead tabular subtitle.

### Dialogs, menus, and prompts

Dialogs are elevated panels, 12px radius, 20px padding, popover shadow. The title is the title size at semibold. The overlay fades in 200ms. Context menus and the menu-bar recent menu are 200px wide, 5px padding, 12px radius. Items are 28px, 6px corner, and hover to the sidebar fill with rail text. A danger item stays danger-colored until that hover. Tooltips are Ink fill, Sheet text, caption, 6px corner, max 220px wide; the shortcut is Rail Mist.

### Badges and banners

Badges are 20px pills, caption medium, with a 6px dot. Success and warning use the wash and ink pairs. Neutral is the hover fill with muted text. Banners use a 12px corner, 12px by 10px padding, body type. Warning uses the wash and line. Danger uses mark at 10% fill and a 40% mark border. Info uses the group fill and a hairline, with an accent icon.

### Pinned capture

The picture fills the window, with a 12px corner and an inset ink hairline. The controls sit 6px from the top right corner: a 28px round close button, always visible, and to its left a 28px pill with −, the size in percent, and +. They are Ink with Sheet icons and a 1.5px Sheet ring in both appearances, because what is behind them is a capture. Hover is white at 20%, and Mark on close. Pins narrower than 160px drop the percentage, and those narrower than 106px show only the close button.

### Annotation

The default stroke is Mark (#d23b2f), at the M sizes. Sizes come in S, M, L and XL: strokes 2, 4, 7 and 12, text 16, 24, 36 and 56, numbered steps 24, 32, 48 and 72. − and + beside the label reach any size in between. They are marks on the image, not UI type. Text has a halo of 24% of its size, half of it hidden by the letters. Swatches are 22px circles: #d23b2f, #1f4e79, #1f7a4d, #e8b931, #ffffff, #14181c, #9a3412, #5c4d78. The selected swatch rings the sidebar color with a 2px gap of Sheet. Highlight ink draws at 35% opacity. The text editor is an elevated field with a 2px mark ring.

### Appearance and permissions

Theme choice is three 68×46 thumbnails with a 7px corner. The selected thumbnail takes a 3px sidebar ring. Auto is a split of the daylight rail and the tissue rail. Permission and shortcut rows stay in the settings groups, with the system hotkeys visible as key caps: 20px tall, 5px corner, subhead medium, 0.05em tracking, control fill.

## Do's and Don'ts

### Do:

- **Do** spell the product Better Screenshoot.
- **Do** use self-hosted Libre Franklin at weights 400–700, with Helvetica Neue, system-ui, and sans-serif behind it.
- **Do** keep Copy and save on canary with Ink text, and Copy and discard on the secondary control fill with no yellow.
- **Do** default a new annotation stroke to mark red (#d23b2f) in both appearances.
- **Do** show shortcuts on capture actions, editor tools, and menu rows, and keep screen-recording and accessibility states visible.
- **Do** use the sidebar fill for primary buttons, toggles, and selected segments, and the light top sheet (Sheet with Ink text) for the selected tool and the leading capture action.

### Don't:

- **Don't** use canary for navigation, tools, thickness, toggles, theme selection, or primary buttons.
- **Don't** add paper grain, ledger rules, or rainbow tinted icons.
- **Don't** add backdrop-filter or frosted fills on sheets, dialogs, or cards. The menu-bar webview is transparent only so the system menu material can sit behind an opaque panel.
- **Don't** default annotation ink to shell blue.
- **Don't** set Copy and discard on canary or yellow.
