# Opal design (v2)

v1 was rejected: giant tiles, black letterbox bars dominating, a blog-like serif search line, an empty sidebar,
no structure. v2 follows the two references the owner named, Apple Photos (macOS) and Google Photos, and keeps
Opal's own job: finding words.

## References and what we take

| From | Take |
|---|---|
| Apple Photos | Unified toolbar in the title bar; sidebar sections (Library / Albums / Folders) with system materials; zoom slider (⌘+ / ⌘−); immersive dark viewer with an info panel (ⓘ); favorites heart; right-click menus; native fonts and system accent color. |
| Google Photos | Big rounded search field as the center of the toolbar, with a suggestions popover; justified rows grouped under day headers; hover checkmark on every tile and on each day header (select the day); selection bar that replaces the toolbar ("3 selected"). |
| Opal only | Words are first class: the viewer's info panel shows the transcribed text with search matches highlighted; Copy text everywhere; search results say why they matched; letterbox bars are trimmed from thumbnails. |

## Layout

```
┌─────────────┬────────────────────────────────────────────────────────────────────┐
│ ● ● ●       │ Library            ⌕ Search quotes…                 ─○── ⓘ  ⋯      │ toolbar 52, in title bar
│             │ 244 quotes                                                         │
│ Library     ├────────────────────────────────────────────────────────────────────┤
│  ▦ All      │ Fri, Nov 21                                               ◯        │ day header (sticky)
│  ♡ Favorites│ ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢  justified rows, 3px gaps, 4px radius             │
│  ◷ Recent   │ ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢                                                    │
│ Albums    + │ Tue, Nov 18                                                        │
│  ▤ Grief    │ ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢                                                  │
│  ▤ Courage  │                                                                    │
│ Folders   + │                                                                    │
│  ▭ demo     │                                                                    │
│             │                                                                    │
│ Indexing    │                                                                    │
│ ▬▬▬▬▭▭ 62%  │                                                                    │
└─────────────┴────────────────────────────────────────────────────────────────────┘
 sidebar 220 (system material)        content: solid window background
```

- **Toolbar** (52px, draggable, sits beside the traffic lights): view title + count (left), search field
  (center, 280px → 440px on focus, rounded 8px, ⌕ icon, ⌘F), zoom slider (5 steps), ⓘ toggles the info
  panel when one item is selected, ⋯ menu (Settings, Rescan folders).
- **Selection mode** (≥1 selected): toolbar becomes `✕  3 selected   ♡ Favorite  ＋ Add to album  ⧉ Copy text  ⋯`.
- **Search**: typing opens results in place (title becomes "Results"). Focus with empty field shows a
  popover: recent searches (last 8, local), and three tappable tips: `"exact words"`, `+word`, `visual: …`.
  Results are ordered by relevance (no day headers) with a filter row: `All · Has words · No words` and
  folder chips when more than one folder. Each tile shows a small badge on hover saying why it matched
  ("Words", "Meaning", "Look").
- **Grid**: justified rows (Google Photos), target row height by zoom step `[96, 132, 176, 232, 300]`
  (default 176), 3px gap, 4px radius, hairline inner border. Thumbnails have uniform letterbox bars trimmed
  (black, white, any flat color) so quotes fill their tiles. Day headers group by file date, sticky.
- **Tile interactions**: click selects when in selection mode, otherwise opens viewer; ⌘/Shift-click
  select (Shift = range); hover shows a checkmark circle (top-left) that toggles selection; double-click
  opens; right-click menu: Open, Copy Text, Copy Image, Favorite/Unfavorite, Add to Album ▸, Show in
  Finder/Explorer. Favorites show a small heart (bottom-left).
- **Viewer** (Apple Photos style): near-black backdrop, image fit with 24px margin, top bar
  (`‹ Back`, date, ♡, ⧉ Copy text, ⓘ, ⋯), ←/→ and a bottom filmstrip, Space/Esc closes, info panel
  (360px, right): transcribed text (serif reading face, matches highlighted), file name, folder, date,
  size, other copies, albums. Opening zooms from the tile (shared-element), closing returns to it.
- **Sidebar**: Library (All Quotes, Favorites, Recently Added), Albums (+ to create, double-click to rename,
  right-click Rename/Delete), Folders (+ to add; offline shows a hollow icon and "Not connected"),
  indexing status pinned at the bottom (phase, count, 2px bar, Pause/Resume).
- **Albums/Favorites** are keyed by content (survive renames/moves). Albums are ordered by name.
- **Settings** (sheet): Folders (add/remove, status), Indexing (counts: read, understood, seen, failed;
  Rescan; Pause), Appearance (System/Light/Dark), Search models location.
- **Empty / first run**: centered panel in the content area: app glyph, "Add your quotes folder",
  one paragraph, primary "Add Folder…" button, and "or drop a folder here" (drag & drop).

## Visual system

- **Type**: system UI font only (SF Pro / Segoe UI Variable). Toolbar title 15/600; day headers 13/600;
  body 13; secondary 11–12. The transcribed quote text in the info panel uses the system serif
  (`ui-serif`: New York; Georgia fallback) at 15/1.55, the one place literature is set as literature.
- **Color**: native. Accent = system accent (`AccentColor`, fallback `#0A84FF`), used for selection
  rings, checkmarks, focus, primary buttons. Neutrals follow macOS: light window `#FFFFFF`, separators
  `rgb(0 0 0 / .1)`, secondary label `rgb(60 60 67 / .6)`; dark window `#1E1E1E`, separators
  `rgb(255 255 255 / .1)`, secondary label `rgb(235 235 245 / .6)`. Viewer backdrop `#0B0B0C` in both.
  Search highlight `rgb(255 214 10 / .45)` (system yellow).
- **Shape**: tiles 4px, controls 6px, search field 8px, popovers/sheets 10–12px with the macOS shadow
  `0 10px 30px rgb(0 0 0 / .18), 0 0 0 .5px rgb(0 0 0 / .12)`.
- **Icons**: one 16px stroke set (1.5px), SF Symbols-like.

## Motion

Answers actions only. Curves: `cubic-bezier(.2,.8,.2,1)` (standard), `cubic-bezier(.32,.72,0,1)` (zoom).
Viewer zoom 380ms; selection ring 120ms; popovers scale .98→1 + fade 160ms; toolbar mode swap crossfade
160ms; zoom slider re-layout animates tile positions with FLIP 260ms; reduced motion = fades only.

## Voice

Sentence case, plain verbs: "Add Folder…", "Copy Text", "Add to Album", "3 selected", "Indexing 62%".
Errors say what happened and the fix.
