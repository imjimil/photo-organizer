# Opal design (v3)

Opal is a private photo library (see PRODUCT.md). v2 was a quote finder modelled on Apple Photos and Google
Photos; v3 keeps that native shell and grows it into a full library: photos, videos and RAW, several layouts,
a timeline you can scrub, a command palette, and search that never blocks browsing.

## References and what we take

| From | Take |
|---|---|
| Apple Photos | Toolbar in the title bar; sidebar Library / Albums / Folders on system materials; zoom (⌘+ / ⌘−); viewer that follows the appearance with an info panel; favorites heart; Years/Months/Days grouping; square grid. |
| Google Photos | Big rounded search field; justified rows under date headers; hover checkmark per tile and per section; selection bar replacing the toolbar; the date scrubber on the right edge. |
| Finder / Explorer | Details list: thumbnail, name, date, kind and size, folder; columns drop out as the window narrows. |
| Raycast / Spotlight | ⌘K / Ctrl+K command palette, high on the window, accent row highlight, shortcuts on the right. |
| Opal only | Words are first class: transcribed text in the info panel with matches highlighted; Copy Text everywhere; results say why they matched ("Words", "Meaning", "Look", "Mood"). |

## Shell

```
┌─────────────┬──────────────────────────────────────────────────────────────────────┐
│ ● ● ●     ◧ │ Library              ( Years  Months  All )  −──o──+  ≡  ( ⌕ Search )  │ toolbar, in title bar
│             │ Aug 14, 2019 – Dec 5, 2026                                            │ dates in view
│  ▦ Library  │ Thu, Dec 24        Mon, Dec 21               Thu, Dec 17         │2026│ quiet days share a row
│  ♡ Favorites│ ▢▢▢▢▢              ▢▢▢▢▢▢▢▢▢                 ▢▢▢▢▢▢              │ ─  │ scrubber thumb
│  ◷ Recent   │                                                                  │    │
│  ❏ Collect. │ Mon, Dec 7                                              ◯        │2025│ a full day has a header
│  (pinned)   │ ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢▢  justified / square / list                   │    │
│ Albums    + │ ▢▢▢▢▢▢▢▢▢▢▢▢▢▢▶0:12                                              │2024│
│ Folders   + │                                                                  │    │
│ Indexing 63%│                                                                  │2019│
└─────────────┴──────────────────────────────────────────────────────────────────┴───┘
```

- **Toolbar**: view title + dates in view (left); Years, Months, All (the library); photo size as one slider; View
  Options (order, layout); search (⌘F). A control shows only where it does something. Windows keeps search in the
  title bar and the levels as a pivot. Selection mode swaps it for `✕  3 selected   ♡ Favorite  ＋ Add to Album  ⧉ Copy Text`.
- **Selecting**: a selected tile keeps its picture at full size inside a 3 px accent ring (a white hairline
  inside it on Mac). Dragging on empty space draws a band (accent 12 % fill, 1 px accent edge, radius 4); while
  it's drawn only the band and the rings show, with no scrims, empty circles or hearts.
- **Sidebar**: Library, Favorites, Recently Added, Collections, then what the user pinned from Collections; Albums
  (smart albums among them); Folders. It stays short whatever the library holds. The foot shows
  indexing (phase, %, Pause), or, until the search models are downloaded, "Smart search · Download". Browsing
  never waits for models; searching before they exist shows the download in place of results.
  - Indexing takes the newest photos first, so search is useful early for the ones people look for most.
  - Under the bar: "Search covers 3,200 of 12,400 photos" (photos whose last step, looking, is done). After a
    minute in a phase, its % gives way to "about 9 min left" (whole minutes, rounded up; hours past 90 min);
    it starts over with each phase and after a pause.
- **Command palette** (⌘K / Ctrl+K, also View ▸ Command Palette…): go to any view, album or folder; switch
  layout, Years and Months, zoom, sidebar, appearance; add folder, rescan, settings, shortcuts. Prefix, word-start,
  substring, then in-order letters. Anything else: "Search photos for “…”". Group names show only where a
  group starts.

- **Search models** (Settings ▸ Search & People): two packs as radio cards, Compact and Best, with the same facts line by
  line; "In use" and "Suggested" (what this machine's memory suits) as badges. Clicking the other card shows what the
  switch costs under the cards (download and free space, time for this library, memory, with a warning where
  indexing takes over three tenths of it) before anything starts. The pack in use keeps searching until the new one
  has seen every photo; Stop loses nothing.
  A pack not in use offers Remove. "Your own models": a folder with `opal-models.toml`
  and ONNX files, loaded and checked (obvious sentence and colour matches must rank first) before switching;
  a failed check says what failed under the row.

## Layouts (View Options and palette; remembered)

- **Justified** (default): rows at the zoom's target height `[96, 132, 176, 232, 300]`, gap 4 (6 from 180),
  extreme shapes clamped to 0.5–2.6. Optional feature blocks: one tile at double height beside two rows.
- **Square**: an even grid of cropped tiles about the zoom height wide, columns fill the width.
- **Details list**: 52px rows; check, 40px thumbnail, name, date and time, kind (`JPG · 4032 × 3024`,
  `Video · 0:12`), folder, heart. Hairline separators start at the name. Folder drops below 820px of content,
  kind below 600px.
- **Days** in the library and folders, by date. A day with enough photos for a row of its own has a header ("Today",
  "Tue, Nov 18", "Nov 18, 2024") that selects it. Quieter days share a row, each with a small date over its photos
  and a gap between them, so a photo or two a day reads as a page and not a list of headers (`lib/layout.ts`).
- **Scrubber** (library and folders, more than one month): a 48px rail replacing the scrollbar; years
  label their newest month, spaced by item count, colliding labels dropped; accent thumb marks the top of
  the screen; hover draws a line and a "Feb 2024" bubble; click or drag jumps: the library opens at that date and
  loads both ways from there, so any date is as near as today (`lib/photoWindow.ts`); ↑/↓ step a month, Home/End go to the ends.

## Years, Months, All

One zoom through the library (`components/Chapters.tsx`, `lib/stage.ts`). **Years** are cards with a cover, the year
and its count; **Months** show each month's best photos, one large, with its place; quiet months sit side by side.
Clicking a photo opens it, here as everywhere; clicking a name ("2026 ›", "December ›") goes in at that spot. Changing level keeps the place: the month
on screen is the month you land on, and going back to All unchanged returns to the same pixel. Levels show only
when the library spans more than one month. Covers prefer favorites, ratings and picks; screenshots and pages of text only when a month has nothing else
(`store/chapters.rs`).

## Collections

One page (⌘9) for everything Opal gathers, a shelf each, only those with something in them: Memories, People, Places,
Themes (one row each, the title opens all), then lists: Media types, Tags, Imports, Utilities (Duplicates, Hidden,
Couldn't be read). Pin (the pin on hover, or the right-click menu) keeps any of them in the sidebar. Opening one from here gives a
Back that returns to the exact scroll.

## Tiles

- Thumbnails upright (EXIF orientation applied in the engine), letterbox bars trimmed, 4px radius, hairline
  inner edge.
- Hover: checkmark circle (top left), heart (bottom left); right-click menu.
- **Video**: play glyph and length bottom right, white with a soft shadow; only the glyph on small tiles.
- **Unreadable file** (decode failed): fill with a warning glyph and the file type (`CR2`); tooltip points to
  Settings ▸ Library ▸ Need attention. The viewer says "Opal can't open name" with Open in Default App.
- Tiles fall back to the original file only when the web view can show it (not RAW, not video).

## Ratings and flags

Stars 0–5 and a pick/reject flag, per content (all copies), as in Lightroom and Capture One: 1–5 rate the
selection or focused tile (the same number again clears; 0 stays "fit" in the viewer), P / X / U pick, reject,
clear. Tiles show a small dark badge top right (flag glyph, stars); rejected tiles dim and desaturate; the list
shows marks after the name. The info panel has five stars and Pick / Reject toggles above the facts. Search
reads "4 stars", "picks", "rejected", `rating:3`, `flag:reject`. Ratings already in files come in on scan:
`xmp:Rating` from a Lightroom (`IMG.xmp`) or darktable (`IMG.CR2.xmp`) sidecar or the file's own XMP, −1 as
a reject; only while Opal has no mark for that content, so changes made in Opal win. Opal does not write
files back (yet).

## Import

File ▸ Import… (⇧⌘I, also in the command palette) copies from a camera card, phone or any folder into the
import folder, filed by capture day: `2023/2023-07-14/IMG_0001.JPG`, the
file's date when it has none. The source is only read. Content the library already holds, or that an earlier
import already copied, is skipped; a taken name gets " (2)"; nothing is overwritten. Each file is copied
under a `.opal-part` name and renamed when whole, keeping its modified date. A Live Photo's motion goes beside
its still under the same final name. Progress shows as toasts; indexing starts when anything came in. Importing
from a folder inside the destination is refused.
One import runs at a time, shown in a bar with its progress and Stop; Stop ends it between files (whole files
only) and reports what was copied. Ctrl+Shift+I on Windows (mapped in `KEY_COMMANDS`, as there is no menu bar). On
Windows, + beside Folders opens a menu: Add Folder…, Import from Camera or Phone…, Move from Google Photos….

**The import folder.** Every import copies into one folder: Pictures ▸ Opal unless the user picks another
(Import sheet or Settings ▸ Library ▸ Imports ▸ Change…). The first import creates it and adds it as a library
folder, unless a library folder already holds it. Folders the user adds themselves are only read, never imported
into. Missing or unplugged: the sheet says "… isn't connected" and Import is off.

**The Import sheet.** Nothing copies until the user says so. The sheet (title "Import from <source>") looks at
the source first ("Looking at …", a phone adds "If it asks, unlock it and tap Trust"), then says how many photos
and videos, about how big, and how many are already in the library (Mac phones and Photos; Windows phones and
folders can't tell before copying). "Copy to" names the import folder with Change…. When the new part won't fit
on the disk it says so and Import is off; when everything is already there the button reads Nothing New. A
failure to look shows in the sheet with Try Again.

**Imports.** Each import is a row under Imports in Collections (newest first, shown once there is one): its icon
(phone, Photos, camera for a card, folder), its name (the phone's name, "Photos Library", the card's volume or the
folder) and how many of its photos are still in the library; the tooltip says when ("Imported today"). Clicking
it shows exactly what that import brought in, titled by its name with "Imported <when> · N items". Double-click
or Rename renames it; Show in Finder / Show in File Explorer reveals one of its photos; Remove Import… asks, then
moves its copies to the Trash: only copies inside the folder it imported into, never the phone, Photos or card,
never a copy the user moved elsewhere. Albums that came with it (from Photos) go too once empty, and importing
again brings the photos back. A photo belongs to the import that first copied it; an import that copied nothing
leaves no row; a stopped one keeps what it copied. The result toast's Show opens the import. The info panel says
"Imported from <name>" with the day. Imports made before this history (Photos, iPhone) are listed from what they
remembered, to browse: their copies can't be told from photos that were already there, so their menu says Remove
from Imports…, which only takes them off the list. Importing again after Remove Import copies the photos again.

**Phones and cameras over USB.** With one connected, Import first shows a menu: "From <its name>" for each
(phone icon), then "From a Folder or Card…". Its photos and videos copy into a staging folder in the cache and
are filed exactly like a card (by day, skipping what's in the library, Live Photos together), then the staging
copies are deleted.
- **Mac:** ImageCaptureCore, in batches of 100 (or 2 GB) so staging never holds the whole phone. Each file is
  remembered by name, size and date (`photos_imported`, keys `phone:…`), so the next import skips it without
  copying. A locked iPhone, or one that hasn't trusted this Mac, says "Unlock the iPhone and tap Trust".
- **Windows:** Windows.Media.Import copies everything, then it's filed in one pass; what the library has is
  skipped by content.
- Stop works as for any import; what came across is still filed.

## Cloud folders

iCloud Drive, OneDrive, Dropbox and Google Drive keep some files only in the cloud, with a placeholder on disk.
Opal never opens a placeholder, because opening it downloads the file. On the Mac it checks the `SF_DATALESS`
flag; on Windows, the offline and recall-on-access attributes. Neither check reads the file.

- A new placeholder isn't added. Settings ▸ Library ▸ Folders says, under that folder's path: "312 photos are only in the
  cloud, so Opal leaves them there. To include them, choose "Keep Downloaded" in Finder" ("Always keep on this
  device" in File Explorer on Windows).
- A photo that's already in the library and has been freed up by the provider stays in the library, with its
  thumbnail, marks and search data. It isn't "missing".
- Indexing skips placeholders and leaves them waiting until the file is on this device.

The sidebar's status also counts photos that couldn't be read separately from work that's left. With only
failures left it says "3 photos couldn't be read · Review", which opens the attention list, never a Resume that
has nothing to do.

- **Suggested on first run:** under Add Folder…, chips for the folders that likely hold photos and exist on this
  computer: Pictures, iCloud Drive, and Dropbox, Google Drive (its My Drive), OneDrive or Box under
  `~/Library/CloudStorage` on the Mac; on Windows, Pictures, OneDrive (from its `OneDrive` variable), Dropbox and
  Google Drive. A chip opens the folder picker there: choosing in the picker is what gives a sandboxed build access.
  Folders already added, or inside one, aren't offered. The sandboxed build sees only its own container, so it
  shows none.

## Rotate

Non-destructive: quarter turns per content (`marks.turns`), never written to the file. ⌘[ and ⌘] (Ctrl on
Windows), the right-click menu or the viewer's ⋯ menu turn the photo or the selection; videos are left as they
are. Opal's copies follow: the grid thumbnail and the viewer's display copy are made turned, each under its own
name per edit (`<hash>-e<edit key>.jpg`) so the web view never shows a stale cached copy, and a turned card swaps its
width and height. Text, its meaning and the look are queued again and read from a turned copy (a scratch folder
removed when the run ends), so search and the selectable-text overlay match what is shown.

## Date and location

For scans, Takeout exports and cameras with the wrong clock. View ▸ Adjust Date and Time… and Adjust Location…,
the right-click menu, the viewer's ⋯ menu and the palette (with a selection) act on the selection or the open
photo. In the info panel the date under the name and the location row open the same sheets.

- **Date:** a sheet with the system's date and time fields, set to the earliest target. Several photos all move by
  as much as it does, so they keep their order. Adjust stays off until something changes.
- **Location:** a field that lists cities as you type (the bundled GeoNames list, most populous first), or takes
  "48.85, 2.35". Enter takes the first. Remove Location clears it.
- **Kept:** per content in `fixes`, apart from what files say, and put back whenever a file is read again, so a
  rescan never undoes them. Files are never written. Timeline, search, Places, Memories and Export follow at once.
  Both go through Undo.

## Hidden

Photos someone would rather not see while browsing or showing the screen. Hide (⌘L, Ctrl+L on Windows; the
right-click and ⋯ menus; the palette) takes the selection or the open photo out of the library, favorites,
albums, search, Memories, Places, People and Themes at once. The toast offers Undo. A Hidden row appears under
Utilities in Collections, with its count, only while something is hidden. In Hidden the same commands read
Unhide. Kept per content in `hidden`, so every copy hides together, and files are never touched. No lock: Opal has
no accounts, and a lock it can't enforce would promise more than it keeps.

## People

Faces are found and grouped on the computer, as the last indexing stage (search comes first). YuNet (MIT)
finds faces in the edited picture read at up to 1920 px (score ≥ 0.8, at least 40 px); each face is lined up on
the ArcFace five-point template and read by SFace (Apache 2.0) into a unit 128-number vector. Both models
(~39 MB, pinned in `models::FACES`) download on their own the first time indexing runs with People on.
`examples/face_pairs` checks the pipeline on LFW: 99.1% pair accuracy at SFace's published 0.363.

Grouping compares each new face with the *mean* of every person's faces and joins at cosine ≥ 0.5; faces that
match no one start groups, which become people at three faces. Linking face to face (single linkage) chained
different people together: strangers match at 0.5 about four times in a million pairs, and a family library has
millions. Measured on LFW (people with 4+ photos among 3,000 one-photo strangers): 99.1% of same-person pairs
end up together, 0.3% of grouped pairs are wrong. Grouping only adds: it never moves a placed face.

The People view shows round faces (a 128 px crop saved per face in the cache) with names; clicking the name
names them in place, and a name someone else has merges the two after a confirm. Hidden people fold away at the
end and leave the photo info. A named person opens as `person:"Name"` (refinable like any search); plain names
in a query are read too ("Maya at the beach", "Sam's birthday"), shown as a removable chip. Someone unnamed
opens as a set. "Not This Person" (menu or selection bar) takes them out of those photos for good. The photo
info lists the people in it, left to right. Settings ▸ Search & People ▸ Find people turns it off, which forgets every face and name
after a confirm (and cancels a run in progress so nothing is written after).

## Crop

Non-destructive like rotate: `marks.crop` holds `x y w h`, fractions of the turned picture, and turning a photo
turns its crop with it. Crop is a tab of edit mode (below): the whole turned picture (`display_image` with
`whole`), the crop lit and the rest dimmed, bracket corners and edge handles, a thirds grid while dragging. The
Aspect list (Freeform, Original, Square, 4:3, 3:2, 16:9, each with its shape drawn) keeps proportions and turns
to match the crop; Landscape / Portrait swaps a shape. Reset shows it whole. All edits share one
copy per edit (`<hash>-e<edit key>.jpg`) for the thumbnail and display copy, read larger before cutting so a
crop stays sharp; the card takes the cropped shape, and text and look are read again from the cropped picture.
The rectangle is validated at the command (finite, on the picture, at least 1% a side); a near-whole crop is none.

## Edit mode

E, C, the viewer's Edit button (sliders) or ⋯ ▸ Adjust Light & Color… / Crop… open one editor, as in Photos:
the viewer's chrome gives way to `Cancel   [ Adjust | Crop ]   Revert to Original  Done` over a dark stage
(whatever the appearance, so colors are judged on neutral ground), the tools docked in a 300 px panel on the
right, Hold to Compare (or M) at its foot. E and C switch tabs. One picture element serves both: Crop shows it
whole, Adjust zooms and clips it so the crop fills the stage, so switching tabs moves the picture (the smooth
spring) instead of swapping it. Done or Enter keeps both changes as one Undo step ("Edit"; "Crop" or "Adjust"
when only one changed), saved one after the other so the card that comes back carries both. Escape or Cancel
leaves the photo as it was. The editor fades in, its bar drops in and its panel slides from the right; it fades
out faster than it came. Windows: the same layout with Fluent corners, the dark-mode accent, and the bar clear
of the window buttons.

## Light and color

Four sliders, each −100 to 100 and stored as `marks.adjust` (`light contrast color warmth`, −1 to 1): Light is
±1.5 stops in linear light, Warmth scales red up and blue down by up to 15%, Contrast pivots on middle grey, and
Color mixes each channel with Rec. 709 luminance (all the way down is black and white). E or ⋯ ▸ Adjust Light &
Color… opens the editor: the photo as cropped, previewed live by an SVG filter (`feComponentTransfer` tables, then
`feColorMatrix`, in sRGB) built from the same formulas as `library::adjust`, which renders the saved copies, and
both test suites check the same numbers. Hold Compare or M for the original; double-click a slider to zero it, or
Reset beside "Light & Color" zeroes all four.
Sliders fill from their middle (0) toward their value, and the value reads signed ("+12") in the accent color
once changed. Auto (`auto_adjust`, `library::adjust::auto`) reads the photo's unedited thumbnail and sets all
four as a modest nudge: the middle tones toward mid grey without clipping highlights, contrast for flat
pictures only, half the warmth that evens red and blue, a little color for a flat picture. Looks (Original,
Vivid, Warm, Cool, Dramatic, Soft, Mono, Noir; `LOOKS` in `lib/adjust.ts`) are preset slider values shown as
small previews of this photo, so a look saves, undoes and exports like any adjustment. On Windows the sliders take Fluent's ringed thumb.
The Crop tab shows the adjustment too. Adjusting redoes no indexing: the models read the photo without it.

## Live Photos

A still (HEIC, HEIF, JPEG) and a .MOV with the same name in the same folder are one item, as iPhone exports
and Image Capture leave them. The .MOV stays on disk and in the database but out of every view, count and
index queue (one visibility rule, `VISIBLE` in the store, keyed by a virtual `stem` column with an index).
The still's card carries the motion's path: the grid marks it LIVE, and in the viewer pointing at the LIVE
pill (or clicking it) plays the motion over the still, muted, once.

### Choosing a model pack

Each pack card in Settings ▸ Search & People gives its summary and measured lines: how much it finds next to Best,
photos a minute, peak memory, and how long this library takes. The numbers are from `eval/indexing-speed.md`
(quote set, M-series Mac with 16 GB) and the note says so. They are not marketing: Compact really finds about
93% of what Best does, and is about three times faster.

There is no pack above Best: larger models were measured and found no more (`eval/bakeoff-report.md`).

A switch is staged. The new pack's image vectors are made beside the old ones (`Stage::ImageNext`, setting `next_pack`),
after the usual indexing so new photos are searchable first; `Store::promote_next` then hands over at once. It is
immediate only when nothing has been looked at yet, or when coming from the user's own models.

The Mac has no "Use the Neural Engine and GPU" switch. With these models, Core ML hangs or fails every photo
and measures no faster than the CPU. A saved "on" from an earlier version is ignored there. Windows keeps
DirectML.

## Accessibility

- **Dialogs** (sheets, Settings, Welcome) keep Tab inside while open, take focus themselves so their name is
  read, and give focus back to where it was when they close.
- **Tiles** are read as name, day, then what their marks show: "IMG_0001.jpg, Tue, Nov 17, Live Photo, burst of
  5, 4 stars, favorite, pick" (`lib/tileLabel.ts`).
- **Reduce transparency** (macOS Accessibility, or Windows with transparency effects off): every glass surface
  turns solid and nothing blurs. Check both looks with it on.
- **Announcements:** toasts, the import and export bars, and indexing progress are live regions. So are
  the selection count ("3 selected") and a search's result count.
- **Grid keyboard:** the grid is one Tab stop, the tile last focused. Arrow keys move by what's on screen:
  left and right in date order, up and down to the nearest tile in the row above or below (`lib/gridNav.ts`).
  Home and End go to the first and last item. Shift+arrow adds to the selection; Return or Space opens.

## Bursts

Shots from one camera (same make and model), 2 seconds or less apart, that look alike (image cosine ≥ 0.92)
are a burst. They stack behind one cover, found again whenever indexing finishes new photos.

- **Cover:** the shot marked Pick (picking another makes it the cover at once), else the sharpest (variance of
  the Laplacian at 512 px). If the cover is deleted, the rest show again. A shot you favorite or put in an album is
  never hidden, in the album or anywhere else.
- **Grid:** the cover has two card edges along its top and a glass chip with the count. Clicking the chip opens
  the burst in place, its shots in the order taken. The chip, now in the accent color, reads Stack and closes it.
  To choose the best one, select two to four and Compare.
- **Elsewhere:** hidden shots aren't counted or searched. A shot opened from an open burst can be viewed,
  marked and exported like any other.
- **Settings ▸ General ▸ Stack bursts:** on by default. Off shows every shot.

## RAW+JPEG pairs

A camera set to RAW+JPEG writes `DSC_0001.NEF` and `DSC_0001.JPG` side by side. They're one photo, by the same
rule as Live Photos: same name, same folder.

- **Shown:** the JPEG (or HEIC). A "RAW" pill sits where Live Photos show LIVE (large tiles only). It's counted
  once, and the RAW media type includes pairs.
- **Viewer:** R, or ⋯ ▸ Show RAW, shows the RAW as it came out of the camera. A "RAW" chip on the photo's corner
  says so ("Opening RAW…" while the copy is made). R again, or the next photo, goes back to the JPEG.
- **Marks:** ratings, flags, tags and notes belong to the pair. With sidecars on, both get them: `DSC_0001.JPG.xmp`
  and the RAW's `DSC_0001.xmp`, the one Lightroom reads.
- **Export:** a converted copy (JPEG, PNG) is made from the JPEG. With Originals, "Include RAW files" saves each
  RAW beside its JPEG under the same name. It's off by default.

## Media types

Media types in Collections lists Videos, Screenshots and RAW with counts, only those the library
holds. Each opens the plain-language search for it ("videos", "screenshots", "raw"), so the same rules apply
(a screenshot is a file named like one) and the result can be refined or saved.

**Pets.** A fourth type, "Pets" (paw icon), lists photos of dogs and cats; "pets" in a search is the same
filter (chip "Pets"). Each photo is read on its own, so it works in a library of any size: its image vector is
compared with "a photo of a dog / puppy / cat / kitten" and with what else photos usually are (people, food,
landscapes, streets, rooms, vehicles, horses, birds, wild animals, stuffed toys, screens, text). It's a pet when a
pet prompt beats every other by 0.01 (`pets::MARGIN`). On COCO's 2,000 photos (146 with a dog or cat) that
finds 90% of pets with 95% of the list right, and never mistakes a dog for a cat; 0.02 would be 98% right but
find only 84%. Read again whenever themes are. Not this round: telling one pet from another.

**Video moments.** On the Mac, indexing looks at up to 8 frames of each video (the middles of 8 equal spans,
at most one per half second) and reads words from 3 of them, so a video is found by what happens in it, not
only its first second. A search result for a video found by a moment shows that frame on its tile and opens
the viewer playing from there. Windows reads one frame per video (its system thumbnail) until it gets a
decoder that can seek.

## Tags

Keywords per content, one spelling per tag (the first used). The info panel lists them as chips (click opens
the tag, × removes) with a field that adds (Enter or comma, known tags suggested); the selection bar's Tag
button opens the same field for many photos. Tags in Collections lists every tag with its count;
opening one searches `#tag` (`#"Road trip"` with spaces) and titles the window with it. Keywords in XMP
(`dc:subject`) come in on scan for content that has no tags yet.

## Notes
- One plain-text note per photo, in the info panel under the rating: a borderless field reading "Add a note".
  It grows to eight lines, then scrolls. The accent underline marks focus; there is no Save button.
- It saves 0.6 s after you stop typing, when it loses focus, and when you move to another photo. Escape and
  ⌘/Ctrl+Return leave the field and save; they never throw the text away. "Saved" fades in for a moment.
- Notes are searched along with the words in photos. The note belongs to the content, so copies share it.

## Sidecar files
- Off by default (Settings ▸ Files & Backups ▸ Sidecar files): it writes next to people's photos, so they choose it.
- Opal writes its ratings, rejects, tags, note and named people into `.xmp` files that Lightroom, darktable and
  digiKam read, and keeps everything else in a file it finds. It never touches the photo itself.
- It never deletes what another app wrote: a rating or caption stays while Opal has none, and keywords Opal didn't
  write stay beside its tags. Opal records in the file what it wrote last (`opal:Wrote…`), so clearing a rating
  or removing a tag in Opal takes out only its own. A file it can't parse (cut short, not UTF-8) is left as it
  is and reported.
- File name: an existing `IMG.xmp` or `IMG.JPG.xmp` is updated. New files are `IMG.xmp` for RAW (Lightroom's
  convention) and `IMG.JPG.xmp` otherwise, so a RAW+JPEG pair never shares one file.
- People go in as MWG face regions. MWG measures regions on the stored pixels, before EXIF orientation (checked
  against exiftool's docs and all eight orientations), so Opal undoes its crop, turns and the orientation first.
  Another app's regions are kept unless Opal has named faces of its own for that photo.
- A reject is rating -1; its stars ride along in `opal:Stars` so they come back. Favorite, flag, turns, crop
  and light edits go in the `opal:` namespace, which other apps ignore.
- Changes are written about two seconds after they settle. A file Opal can't write (a read-only folder) lands in
  Needs attention as "Couldn't save its sidecar file", with Retry. When Opal first sees a photo with a sidecar,
  it takes the rating, tags, note and Opal's own fields from it, so a library survives a reinstall.

## Backups
- Once a day Opal copies its library file (albums, marks, tags, notes, people, analysis; not the photos) into
  its own folder, checks the copy, and keeps 7 daily and 4 weekly copies.
- Settings ▸ Files & Backups ▸ Backups lists the newest three ("Today, 4:14 AM", "Wednesday", "Nov 22") with photo and
  album counts; "Show all" opens the rest. Back Up Now and Show in Finder/Explorer sit under the list.
- Restore… confirms inside its own row (Cancel, Restore) instead of a second sheet over Settings, and says what
  happens: Opal restarts with the library as it was, and keeps today's as a copy.
- If the library file is damaged at launch, Opal opens the newest good backup by itself and says so once in a
  toast. A failed restore says the library is as it was.

## Undo

- Edit ▸ Undo and Redo (⌘Z, ⇧⌘Z; Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z on Windows) take back the everyday changes:
  rating, flag, favorite, tags, albums, rotate, crop, light and color, note, Not This Person, naming (a merge
  comes apart again), hiding a person or a theme, and taking photos out of a theme. Up to 100 steps.
- The Mac menu says what it would undo ("Undo Rating"), and is greyed out when there's nothing to undo.
- Undo puts each photo back as it was: rating a mixed selection 4 stars, then undoing, gives every photo its own
  earlier rating, not one value for all.
- A change to several items shows its toast for 5 seconds with an Undo button. One item gets the plain toast.
  After an undo the toast says "Undid Rating"; after a redo, "Redid Rating".
- In a text field (search, tags, a note), ⌘Z undoes typing as everywhere on the system. A note is one step
  once it loses focus.
- Removing a folder or moving duplicates to the Trash empties the history: those can't be taken back.

## Export

File ▸ Export… (⇧⌘E, Ctrl+Shift+E), the selection bar's Export, the viewer's ⋯ menu and the palette. It
exports the selection, or the photo open in the viewer.

```
 Export 24 photos                                     ✕
 ┌───────────────────────────────────────────────────┐
 │ Format                [ Original | JPEG | PNG ]   │
 │ Quality               [ Medium | High | Maximum ] │  JPEG only
 │ Size          [ Full | Large | Medium | Small ]   │  2048 px long edge…
 │ File names     [ Original | Date taken | Title ]  │  + a title field
 └───────────────────────────────────────────────────┘
 ┌───────────────────────────────────────────────────┐
 │ Include edits       crop, turns, light and color ◉│
 │ Include location                                 ◉│
 │ Include details  date, camera, rating, tags, note ◉│
 │ Include Live Photo motion                        ◉│  only when some are Live
 └───────────────────────────────────────────────────┘
 Save to   ~/Pictures                        [Choose…]
 About 84 MB                      [Cancel] [Export 24 Photos]
```

- Format Original copies the files byte for byte, so the switches give way to one line: "Files are copied
  exactly as they are." Videos are always copied as they are; the sheet says so when the selection has any.
- Sizes are the long edge: Large 3840, Medium 2048, Small 1024 pixels. Never larger than the photo.
- The size estimate updates as options change. Originals are their bytes. JPEG is pixels × bytes per pixel
  (0.15 at Medium 75, 0.32 at High 90, 1.0 at Maximum 100), typical of camera and phone photos. PNG is 2 bytes
  per pixel. It says "About", as it is one.
- Nothing is ever replaced: a taken name gets " (2)". A Live Photo's motion takes its still's name.
- A title is only a name: path separators and characters Windows refuses become "-".
- Without location, Live Photo motion is left out (its switch turns off and says why: the motion holds the place
  too, and is copied as it is); turning it back on turns location on. Videos are copied as they are, so the note
  under the switches says their place comes along.
- Details are EXIF (date taken, camera) and XMP (rating, tags, note) for JPEG; EXIF only for PNG. Location is
  GPS. The pixels are upright, so there's no orientation to get wrong.
- The options and the folder are remembered. The first folder is Pictures.
- Running: the bar at the bottom says "Exporting 3 of 24", with Stop. Afterwards the toast says "Exported 24
  photos" with Show, which opens the folder with the first file selected. Failures: "Exported 22 photos.
  2 couldn't be exported."
- Keyboard: Tab through the controls, ↩ exports, Esc closes. Motion: the house sheet spring; none with reduced
  motion. Mac and Windows: the same sheet with each platform's controls (Windows corners and focus ring).

## Share

- Share sits in the selection bar and the viewer's toolbar (square with an arrow up). It opens the system's
  own picker: AirDrop, Messages, Mail and the rest on the Mac, pointing at the button; the Windows share sheet
  (Nearby Sharing, Mail, apps) where Windows puts it.
- It shares copies at 2048 pixels with edits, location and details, the size messaging apps want. Holding ⌥
  (Shift on Windows) shares the original files instead; the tooltip says so.
- Copies are staged in Opal's cache and removed a day later, at launch.
- An error (a photo gone, a full disk) is a toast. Nothing else to show: the picker is the system's.

## Slideshow

Play Slideshow in the viewer's ⋯ menu, a tile's menu and the palette; Space with two or more photos selected.
It plays the selection, or everything showing, from the photo it was started on.

```
 ┌──────────────────────────────────────────────────────────── 12 of 240 ┐
 │                                                                        │
 │                       (the photo, fit, on black)                        │
 │                                                                        │
 │          ( ◀  ▮▮  ▶ │ [3 s|4 s|6 s]  ⤨ │ ✕ )                             │
 └────────────────────────────────────────────────────────────────────────┘
```

- Full screen on black (the window goes back to how it was after). Photos show as edited.
- Each photo fades in over the last in 900 ms (the house ease) while it pushes in to 1.04 over its whole time,
  linear. Reduced motion: a plain cut and no push.
- 3, 4 or 6 seconds a photo (remembered, 4 to start). A video plays through, muted, then moves on.
- Shuffle keeps the photo showing and shuffles the rest. The order wraps at the end.
- The controls and the count show on pointer movement and hide after 2 s, with the pointer.
- Keys: Space pauses and plays (paused, the push and a playing video stand still), ← → step, Esc ends on the photo
  showing, opening it in the viewer. The outgoing photo keeps its push under the crossfade, so nothing jumps.
- The next photo is loaded ahead. Mac and Windows look the same: it's the photos' screen, not the app's.

## Compare

Select 2 to 4 photos, then Compare in the selection bar, ⌥C (Alt+C) or the palette. The best of a burst, side by side.

```
 Compare   Scroll to zoom all, drag to look around, 1–5 P X to mark          ✕
 ┌───────────────┐┌───────────────┐┌───────────────┐
 │╔═════════════╗││               ││               │   2: side by side
 │║  (photo)  ✕ ║││   (photo)     ││   (photo)     │   3: in a row
 │╚═════════════╝││               ││               │   4: 2 × 2
 │ name ★★★      ││ name ⚑        ││ name          │
 └───────────────┘└───────────────┘└───────────────┘
```

- On the viewer's dark ground, Mac and Windows alike. Each pane shows the photo as edited, its name, stars and flag.
- One zoom for all: scrolling zooms every pane at the same place in its own photo, the point under the pointer
  staying put (up to 8×); dragging pans them together; double-click zooms to 2× there or back to fit; 0 fits.
- 1–5, P, X and U mark the pane under the pointer, or the focused one (accent ring); Tab moves focus.
- ✕ on a pane (on hover or focus) takes it out; with one left, it opens in the viewer. Esc closes.

## Print

⌘P (Ctrl+P), File ▸ Print…, a tile's or the viewer's menu, or the palette. Prints the selection, or the photo open.

```
 Print 24 photos                                     ✕
 [ One per Page | Two per Page | Contact Sheet ]
 ┌ Show titles and dates ─────────────────── (○) ┐
 ┌────┐ ┌────┐ ┌────┐ ┌──      (pages as they print, scrolling sideways; the first six)
 │ ▢  │ │ ▢  │ │ ▢  │ │
 └────┘ └────┘ └────┘ └──
 2 pages                         [Cancel] [Print…]
```

- Layouts: one photo a page, two (stacked), or a contact sheet of 20 (4 × 5). More than four photos start on the
  contact sheet; the layout and the titles switch are remembered after that.
- Titles and dates: the file name and the day taken, small and centred right under each picture.
- The preview is the same markup as the paper, at a smaller font size; the system print dialog picks the paper,
  printer and copies. Pages have 12 mm margins and fit both A4 and Letter.
- One or two a page print the display copies (sharp, edits applied); the contact sheet prints thumbnails.
  Print… waits until every picture has loaded. Videos aren't printed (the sheet says so).

## Import from other apps

**Google Takeout.** Add the unzipped Takeout folder (or import it) like any other. Google lets no app read a whole
library, so File ▸ Move from Google Photos… (the palette, and + beside Folders on Windows) is only a guide: Open
Takeout (Google Photos preselected, a fixed address the web view can't change), unzip every part into one folder
(an external drive is fine: originals stay there), Choose Folder… adds it. Reading it needs no step of its own:

- Each photo's JSON sidecar (Google strips dates and places from many files it exports) is found under every name
  Google uses: `a.jpg.json`, `a.jpg.supplemental-metadata.json` and its cut-short forms (`a.jpg.suppl.json`),
  `image.jpg(1).json` for `image(1).jpg`, the original's for an `-edited` copy, names cut at 51 characters.
- It fills only what the file doesn't say: the camera's date wins over Google's, Google's over a date in the name;
  a place only where there's no GPS (0,0 means none); its favorite and description only while the photo has no
  marks or note in Opal. Read once (the scan's metadata version), so unfavoriting here sticks.
- Album folders (a `metadata.json` naming them; the year folders have none) are offered once, when indexing ends:
  a toast "Make 14 albums from your Google Photos albums?" with Make Albums. Titles that already are albums here,
  or were offered before, aren't offered again.

**Apple Photos (Mac).** File ▸ Import from Photos Library… (and the palette). A confirmation says what happens:
originals are copied into a library folder (the one there is, or a choice of them), downloading from iCloud where
needed; favorites, albums, dates, places and Live Photos come along; keywords and people's names stay in Photos (no
API reads them); photos already in Opal are skipped.

- macOS asks for Photos access the first time; refused, the toast says where to turn it on.
- Originals come out through PhotoKit in batches (100 items or 2 GB, whichever comes first), staged in the cache
  and then imported like a camera card (by day, skipping content already in the library). Each item's Photos id is
  remembered, so a re-run downloads only what's new; photos removed from Opal aren't brought back. The import
  progress bar counts photos, and Stop also stops a download that hangs.
- A Live Photo's motion is saved beside its still under the same name, so they pair. Each file gets its date in
  Photos as its modification time, for photos with no date of their own.
- Favorites become favorites; albums become albums (joining one of the same name), by content.

## Places

Offline: the GeoNames cities of 15,000+ people and country names are bundled (`crates/opal-core/data`, 1.5 MB,
CC BY 4.0, credited under the map). A GPS position reads as the most populous city within 25 km (so the Eiffel
Tower is Paris, not a suburb), else the nearest within 100 km, else nowhere (open sea). Search understands
"in Japan", "from New York", "in the Netherlands" (countries, and cities of a million or more, so "in nice
weather" stays words); any city by `place:Nice` or `place:"Paris, US"`. The Places view (⌘5) is a map framed to the
photos, then the cities by country with a cover each; opening one searches `place:"City, CC"` and titles the
window with the city.

The map:

- Zoom from 1× (every place) to 12× by scroll, trackpad pinch, double-click (2× there), the ＋/− buttons at the
  bottom right, or a cluster; drag pans, and the view stays on the world (84°N to 60°S).
- Places show as round thumbnails (the biggest place's cover) with a count badge; places closer than a marker's
  width are one cluster, named after its biggest place. Built bottom-up, so zooming in only ever splits a cluster.
  Clicking a cluster zooms until its places stand apart; clicking a single place opens its photos.
- Motion: buttons, double-click and clusters zoom in 300 ms with the house ease; scroll, pinch and drag follow the
  hand. New markers grow in over 200 ms. Reduced motion: jumps, no growing.
- Past 2×, the coast is Natural Earth 1:50m and state and province lines (1:50m admin-1, dashed) appear; both load
  from `public/map` on first zoom, so the view opens at the bundled 1:110m outline.

## Memories

Built from capture time and GPS only, no models. "This week in 2024": photos within three days of today's
date in each past year (the week may straddle New Year), one memory per year, newest first. Trips: home is
the city with the most photos; a trip is a run of photos more than 50 km from it, broken by a photo at home
or two days without an away photo, kept when it has five or more photos. Photos without GPS between two away
photos belong to the trip. Named for its one city, else its one country, else up to three countries
("France, Italy & Spain"). The Memories view (⌘6) shows cover tiles; opening one shows its photos in time
order with the title and dates, Escape or Back returns.

## Themes

Recurring scenes, moods and subjects, found after each indexing run when looks or meanings changed
(`opal_core::themes`, `jobs::refresh_themes`). A fixed vocabulary of titled phrases, each with a *look* (read
by the image model's text tower, compared with image vectors) and/or a *meaning* (read by the text model,
compared with the OCR text's vector). A meaning may be said several ways (`also`): "I miss you" is grief and never
says so; a photo counts once, by its best. After changing a rule raise `RULES`, or libraries keep their old themes. Per reading and phrase: robust z (median/MAD) over this library; a match
also clears a floor over all matches (3 robust sigmas for looks, 2 for meanings, whose scores crowd). A photo
joins at most its 3 best; a theme needs 6 photos (1 in 400 for big libraries); themes sharing half their
photos merge; 40 at most. Calibrated by eye on Unsplash, COCO and quote screenshots (see the plan's
calibration notes). Phrase vectors are cached per model; vectors stream in pages, only scores stay in memory.
Never writes tags. The view (⌘8, or Collections) appears once a theme exists: Memories' tiles, rising in 30 ms
apart; opening one shows its photos best match first with Keep as Album; Remove from Theme on a selection,
Hide Theme on a tile, Show Hidden Themes in View Options. Corrections survive every recompute.

## Onboarding

First launch with no folders: a centered "Welcome to Opal" sheet over the Add Folder screen. Glyph, title,
four rows (icon, bold title, one line), fine print with the model download's size, one Continue (Return or
Escape). Continue remembers it (`opal.welcomed`) and starts the model download if needed. Help ▸ Welcome to
Opal shows it again. Backdrop fades 200 ms; the sheet springs from .96; rows rise 6 px, 60 ms apart.

## Search panel and filters

Opening search on an empty field shows what this library can answer (`components/SearchPanel.tsx`): up to three
example feelings, each with three of the user's own photos; people; places; recent searches; the exact-search marks.
A feeling is offered only when its search has three strong results, tried one at a time while the panel is open and
never while someone types. Arrow keys and Return reach everything.

Filters over results are menus: Date (years, then months), People, Place, Kind, Folder; only those the library has.
Each writes words the search understands at the end of the query (`lib/filters.ts`), so a filter can be typed, seen,
undone and saved in a smart album. With nothing found, the page says the filters may be why and offers Clear Filters.

## Search results

Best first, on one scale: look, words and mood (`docs/superpowers/specs/2026-12-27-opal-redesign-design.md`). Only
strong matches show: 4 points, 3 when the photo's own words are about it, always when they hold every word asked for.
Strong ones come first. Below 1.5 a photo is no match and is not listed (`search/score.rs`). The rest wait behind one quiet button under the grid, "Show 48 weaker matches"; a new search
puts them away again. With nothing strong, the twelve closest show and the subtitle says "Closest matches for
“…”", so a weak answer never passes as a good one. Quoted words, and filters alone, have no weak
part. "Quotes about grief" is a search for grief among pictures of words; "feeling rejected" and "raw emotion" are
feelings, not a flag and a file type (`search/understand.rs`). Select All, the viewer, slideshow and export act on what shows.

Moods are how a query feels, never a label on someone's photo: the only trace is "Mood" where a tile says why it
matched.

## Smart albums

A saved search among the albums in the sidebar (sparkle glyph), run each time it opens, so it keeps up with new
photos, ratings and indexing. "Save as Smart Album" in the filter row of any search; the name comes from the
understood filters ("Summer 2026 · Screenshots") or the query, and is ready to edit in place. While open, the
toolbar shows the album's name; editing the query turns it back into plain Results. Context menu: Rename,
Delete Smart Album….

## Viewer

Follows the appearance; image fit with margin; opens and closes as a zoom from its tile (from the thumbnail in
the list). Info panel: transcribed text, date taken, camera line (`FUJIFILM X100V`, plus the lens), exposure line
(`ƒ/2 · 1/500 s · ISO 160 · 23 mm`), place (`48.8582° N, 2.2945° E`), file, folder, copies, albums, similar.
Text in the photo is selectable where it sits (invisible until selected, accent highlight, like Live Text);
⌘C copies the selection, or all the text when nothing is selected. Videos play with system controls on black; if the web view cannot play one: "This video can't play here" and
Open in Default App. RAW and (on Windows) HEIC/TIFF show a 4096px JPEG display copy.

## When something goes wrong

- **A window error** (a bug in the interface) shows "Something went wrong · Your photos and library are safe" with
  Reload, never an empty window. The error and its component stack go into the log.
- **Web view errors** (uncaught errors, failed promises, a video that won't load) are written to Opal's log
  beside the engine's, so Copy Diagnostics carries both.
- **A crash** (a Rust panic) is kept in `last-crash.txt` next to the logs, with home folders redacted. The next
  launch shows one message, "Opal quit unexpectedly last time · Copy Report", for 12 seconds, once. The report is
  Settings ▸ About ▸ Copy diagnostics plus the crash. Nothing is ever sent anywhere.

## Settings

⌘, (Ctrl+,), the app menu (Windows: the foot of the sidebar) or the palette. A sheet with its pages in the sidebar, in three groups:

- **General**: Appearance (Automatic, Light, Dark as pictures); Library: Layout, Photo size (the
  grid's zoom as a slider), Feature some photos larger, Stack bursts; Viewer: Show details beside photos,
  Slideshow time per photo. The same state as View Options and the menus, so a change in one shows in the other.
- **Library**: Folders (with cloud notes and Remove… that confirms in its row), Imports (Copy to), Index: each
  step as a bar ("Words read", "Photos looked at"; a green check when all are done), Need attention with Review…,
  Rescan Folders and Pause / Resume.
- **Files & Backups**: Sidecar files, Backups.
- **Search & People**: Find people, search model packs, your own models, what runs, storage.
- **Performance**: indexing speed, the graphics card (Windows), indexing on battery.
- **About**: the stone, name and version, the privacy promise; Keyboard shortcuts, Welcome to Opal, Copy
  diagnostics.

Each page has its name and a line saying what it holds; changing page crossfades the content up 6 px.

## Visual system

- **Type**: system UI font only (SF Pro / Segoe UI Variable). Toolbar title 15/600; section headers 13/600;
  body 13; secondary 11–12; palette field 18. Transcribed text in the info panel: `ui-serif` 15/1.55.
- **Color**: native. Accent = system accent (fallback `#0A84FF`) for selection, checkmarks, focus, primary
  buttons, the scrubber thumb and the palette's active row. Neutrals in `styles/tokens.css` (`--label`,
  `--label-2`, `--label-3`, `--sep`, `--fill`, `--fill-2`, `--tile-bg`, `--tile-edge`, `--menu`).
  Search highlight `--mark` (system yellow).
- **Shape**: tiles 4px, list rows 8px, controls 6–7px, search field 8px, popovers 10–14px with `--shadow-pop`.
- **Icons**: each platform's own. macOS: SF Symbols drawn by AppKit at runtime (`src-tauri/src/symbols.rs`,
  `lib/symbols.ts`), shown as masks in the text color. Windows: Fluent System Icons (`components/iconsWin.ts`, MIT).
  `components/Icon.tsx` keeps Opal's own 16px stroke set as the fallback (browser previews, a symbol macOS lacks).
- **App icon**: a black opal whose play of color is a mosaic of tiny photos. macOS: the stone on a paper tile
  (Big Sur grid, 824/1024). Windows: the free-standing stone. Source: `frontend/public/favicon.svg`.

## Motion

Answers actions only. Curves: `--ease`, `--spring-*` in tokens. Viewer zoom 580ms (Windows 333ms); selection 120ms; popovers
and the palette scale .98→1 + fade 160ms; layout changes move tiles (FLIP) ~260ms; scrubber thumb 120ms.
A move animates only `transform` and `opacity`: tiles glide from where they were (`lib/visible.ts`), the sidebar
slides, and the photo at the top of the screen stays put while sizes change. Changing level lays a copy of the old
view over the live new one and zooms both, so clicks and a next change land at once. Measured on 100,000 photos in an
optimised build: no task over 50 ms.
Exits are quicker than entrances: the viewer flies back to its tile in 440ms (Mac; 250ms on Windows, where
its zoom is quicker too), and sheets, Settings, menus and the palette scale to .97 and fade in 160ms
(`components/Exit.tsx` keeps them on screen meanwhile, inert: a closing menu takes no keys). Settings pages
crossfade up 6px; the editor's picture zooms between Adjust and Crop. Reduced motion: fades only, shorter.

## Voice

Sentence case, plain verbs: "Add Folder…", "Copy Text", "Add to Album", "3 items selected", "Smart search".
Errors say what happened and the fix. No em dashes in UI copy.
