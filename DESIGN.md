---
version: alpha
name: Hangar
description: A calm, dense desktop tool for Steam cloud saves and achievements; reads like a file manager, never like a game launcher.
colors:
  primary: "#2A63D4"
  secondary: "#5B6B82"
  tertiary: "#1F54B8"
  neutral: "#6B7585"
  light:
    surface: "#F6F7F9"
    surface-raised: "#FFFFFF"
    surface-sunken: "#ECEEF2"
    on-surface: "#141A23"
    on-surface-muted: "#525C6B"
    border: "#D5DAE1"
  dark:
    surface: "#12161C"
    surface-raised: "#1A1F27"
    surface-sunken: "#0D1015"
    on-surface: "#E7EBF0"
    on-surface-muted: "#9AA4B2"
    border: "#2A313C"
  dark-primary: "#5A8DF5"
  error: "#C4312B"
  success: "#1A7A43"
  warning: "#945700"
  dark-error: "#F0716B"
  dark-success: "#4CC37E"
  dark-warning: "#F0B145"
typography:
  headline-lg:
    fontFamily: system-ui
    fontSize: 22px
    fontWeight: 600
    lineHeight: 1.2
  headline-md:
    fontFamily: system-ui
    fontSize: 17px
    fontWeight: 600
    lineHeight: 1.25
  body-md:
    fontFamily: system-ui
    fontSize: 14px
    fontWeight: 400
    lineHeight: 1.45
  body-sm:
    fontFamily: system-ui
    fontSize: 12.5px
    fontWeight: 400
    lineHeight: 1.4
  label-md:
    fontFamily: system-ui
    fontSize: 13px
    fontWeight: 600
    lineHeight: 1.2
rounded:
  sm: 4px
  md: 8px
  lg: 12px
spacing:
  xs: 4px
  sm: 8px
  md: 16px
  lg: 24px
  xl: 40px
---

## Overview

Players who want to back up, inspect or fix a game's cloud saves, and adjust its achievements and stats. The interface is calm and dense: one sidebar with the library, one workspace per game with tabs, every destructive action confirmed.

## Colors

- `primary` is for the one main action per view and for selection; never for decoration.
- `success`, `warning`, `error` carry status only (sync state, Steam connection, achievement state) and always come with an icon and a label, never color alone.
- Dark theme uses the `dark-*` variants, which keep 4.5:1 contrast on `dark.surface`.

## Typography

System UI font (egui default). `headline-lg` for the game title, `headline-md` for section titles, `label-md` for buttons and table headers, `body-sm` for metadata.

## Layout

- Minimum window 960×600. Sidebar 280px, resizable 220–400px. Workspace fills the rest.
- Top bar (48px): connection status, Steam debug action, language and theme.
- Bottom status bar (28px): selection count, quota, last refresh.

## Elevation & Depth

Tonal surfaces and 1px `border`, no shadows except on modal dialogs.

## Shapes

`rounded.sm` for inputs and badges, `rounded.md` for buttons and cards, `rounded.lg` for dialogs.

## Motion & Micro-interaction

Hover fades only (egui default ~100ms). No animation that delays an action.

## Voice & Content Strategy

- Terms: "Cloud files", "Achievements", "Statistics", "Steam debug mode".
- Buttons are verbs: "Download", "Unlock", "Apply changes". Destructive actions name the consequence: "Delete from cloud and disk".
- Sentence case everywhere.

## Components

```yaml
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "#FFFFFF"
    typography: "{typography.label-md}"
    rounded: "{rounded.md}"
    padding: 8px
  button-primary-hover:
    backgroundColor: "{colors.tertiary}"
  button-primary-disabled:
    backgroundColor: "{colors.neutral}"
  button-danger:
    backgroundColor: "{colors.error}"
    textColor: "#FFFFFF"
    rounded: "{rounded.md}"
  input:
    backgroundColor: "{colors.light.surface-sunken}"
    textColor: "{colors.light.on-surface}"
    typography: "{typography.body-md}"
    rounded: "{rounded.sm}"
    padding: 6px
  card:
    backgroundColor: "{colors.light.surface-raised}"
    textColor: "{colors.light.on-surface}"
    rounded: "{rounded.md}"
    padding: 12px
  card-dark:
    backgroundColor: "{colors.dark.surface-raised}"
    textColor: "{colors.dark.on-surface}"
  status-pill:
    rounded: "{rounded.lg}"
    typography: "{typography.label-md}"
    padding: 6px
  badge-success:
    textColor: "{colors.success}"
    rounded: "{rounded.sm}"
  badge-warning:
    textColor: "{colors.warning}"
    rounded: "{rounded.sm}"
  badge-error:
    textColor: "{colors.error}"
    rounded: "{rounded.sm}"
  game-row:
    rounded: "{rounded.md}"
    padding: 8px
  game-row-selected:
    backgroundColor: "{colors.primary}"
  pending-bar:
    backgroundColor: "{colors.light.surface-raised}"
    rounded: "{rounded.md}"
    padding: 8px
```

## Do's and Don'ts

- One primary button per view.
- Every destructive action (delete, forget, lock all, reset stats) opens a confirmation dialog naming what will change.
- Achievement and stat edits are staged; nothing is written until "Apply changes".
