# Opal design

## Subject

A private commonplace book. One person saves screenshots of words that hit them (poems, posts, notes,
lyrics) and comes back when they need them: "taking a morning jog after your loved one passes away", a
feeling, or a line they half remember. The images are the content and they are loud on their own
(black Tumblr/Reddit screenshots, cream book pages, notes apps). Opal should be the quiet room around them.

## The one bold thing

**The search line.** A borderless, 28px line set in Apple's reading serif (New York, `ui-serif`), as if
you were writing the first line of an entry. Everything else is native, monochrome and quiet.

**The highlighter.** The only colour Opal owns. It marks words: the words that matched your search in the
transcribed text, and the current selection. It never decorates.

## Colour

Monochrome chrome; images supply all chroma.

| Token | Light | Dark | Use |
|---|---|---|---|
| `--canvas` | `#FCFCFD` | `#151517` | content area |
| `--ink` | `#1D1D1F` | `#F2F2F4` | text, focus, selection ring |
| `--ink-2` | `#6E6E73` | `#9A9AA0` | secondary text |
| `--hair` | `rgb(0 0 0 / .08)` | `rgb(255 255 255 / .09)` | hairlines |
| `--fill` | `rgb(0 0 0 / .045)` | `rgb(255 255 255 / .06)` | hover / pressed fill |
| `--mark` | `#FFE45C` | `rgb(255 214 64 / .38)` | highlighter |

The sidebar has no colour of its own: it is the OS material (macOS vibrancy `sidebar`, Windows Mica),
so it tints with the user's wallpaper like Finder and Notes.

## Type

- **UI:** the system face: SF Pro on macOS, Segoe UI Variable on Windows (`system-ui`). Native apps
  feel native because of it; nothing is bundled.
- **Words:** New York (`ui-serif`) for the search line and transcribed quote text; Georgia/Cambria
  fallback on Windows. Quotes are literature, so they are set like it.
- Scale: 11 / 13 / 15 / 28. Body 13 (macOS standard), quote text 17/1.55, search 28/1.2, tracking -0.01em
  at 28. Weights 400/500/600 only. Sentence case everywhere; no all-caps, no monospace labels.

## Layout

```
┌──────────┬─────────────────────────────────────────────┐
│ ● ● ●    │                                             │
│          │  A feeling, a moment, or "exact words"      │  search line (serif, 28)
│ Library  │                                             │
│          │  ▢▢▢▢▢▢▢▢▢▢▢▢  justified rows, 6px gaps      │
│ Folders  │  ▢▢▢▢▢▢▢▢▢▢                                  │
│  Quotes  │  ▢▢▢▢▢▢▢▢▢▢▢▢                                │
│  Saved   │                                             │
│ + Add    │                                             │
│          │                                             │
│ Reading  │                                             │
│ 1,204 of │                                             │
└──────────┴─────────────────────────────────────────────┘
 sidebar 232, translucent    content: solid canvas, left-aligned, 32px gutters
```

Viewer: the tile grows into a full-window view (shared-element zoom). Image on the left, filling height;
a 360px column on the right with the transcribed words (serif, matches highlighted), where it lives, and
three actions: Copy text, Copy image, Show in Finder/Explorer. ←/→ step through results, Esc returns
the image to its tile.

Radii follow hierarchy: tiles 6, controls 7, viewer image 10. No shadows except the viewer image.

## Motion

Motion answers an action; nothing moves on its own.

- Curve: `cubic-bezier(0.32, 0.72, 0, 1)` (iOS sheet), 420ms for the viewer zoom, 180ms for state.
- Viewer open/close: FLIP from the tile's rect; the page behind dims to 0 over the same curve.
- Results replace with a 140ms crossfade, never a per-tile stagger.
- Indexing progress is a 2px line in the sidebar that eases to its new width.
- `prefers-reduced-motion`: zoom becomes a 120ms fade.

## Voice

Plain and direct. "Add folder", "Copy text", "Reading 1,204 of 5,000". Empty states say what to do.
Errors say what happened and the fix, never sorry.
