# Changelog

What changed in each release of Opal. The newest is first; the release pages and TestFlight show the entry for
their version.

## 0.4.2

- **Photos open from Years and Months.** Click a photo to see it; click the month or year to go into it.
- **Search shows more of the right things.** More of the quotes and photos that really match come first, with fewer
  behind "weaker matches". "Quotes about…" finds quotes.
- **Themes find what they missed.** Subjects like grief gather many more of the photos that belong to them.
- **Switching search models no longer interrupts search.** The models you have keep searching until the new ones have
  seen every photo. Pause or stop whenever you like. Settings shows the download, time and memory before you switch.
- **Lines up like a Mac app.** The window buttons sit level with every toolbar, full screen closes the gap they leave,
  and margins match from page to page.
- Indexing carries on after a file it can't handle, and imports say which folders they couldn't read.

## 0.4.1

- **A new library.** Years, Months and All: zoom from a whole life to one afternoon and back, and land where you were.
  Quiet days share a row, so the page is photos, not dates.
- **Collections.** Memories, People, Places, Themes, media types, tags, imports and duplicates on one page. The
  sidebar is short; pin what you use most.
- **Search shows you what to ask.** Open it for example feelings with your own photos, people, places and recent
  searches. Filter results by date, person, place, kind or folder.
- **Smooth at any size.** Photos glide when you resize them or slide the sidebar, and what you're looking at stays
  put. Jumping to an old date in a library of 100,000 photos is immediate.
- **Search by feeling.** Describe a moment and how it felt, like "blurry sunset after the worst day", and Opal
  finds photos and quotes with that mood.
- **The right photo first.** Search for what's in a photo is far more accurate: stray words on a sign or a shirt no
  longer push it above the real thing. Nothing needs indexing again.
- **Faster in big libraries.** A search through 100,000 photos takes about a fifth of a second.
- **Weak matches step back.** Strong matches show first; the rest wait behind one button.
- Similar photos no longer pairs pictures just because they share a word or two.
- **Fix a photo's date and place.** Adjust Date and Time and Adjust Location (in the right-click menu, the ⋯ menu
  and View) correct scans, Google Takeout exports and cameras with the wrong clock. Several photos move together
  and keep their order. Places lists cities as you type, or takes coordinates. Click the date or place in a
  photo's info to change it. Your files aren't changed, and a rescan keeps what you set.
- **Hidden.** Hide photos (⌘L, Ctrl+L on Windows) to keep them out of the library, albums, search, Memories,
  Places, People and Themes. They wait in Hidden in the sidebar until you unhide them.
- **Updates on their own.** Opal from GitHub now checks once a day for a newer version, downloads it quietly and
  offers Update ready · Restart at the foot of the sidebar. App Store and Microsoft Store copies update through
  their store. Your photos never leave your computer.
- A photo's info now names its place ("Paris, France").
- A long search no longer pushes the search field off the window, and a new search no longer starts on the last one's
  photos.

## 0.3.3

- **One place to edit.** Edit (E) opens Adjust and Crop as two tabs of one edit mode, as in Photos: Cancel,
  Revert to Original and Done in the bar, Auto, looks and Light & Color beside the photo, and every aspect
  ratio in a list. The photo zooms smoothly between the tabs. Hold M to compare with the original.
- **A clearer info panel.** Rating, Pick or Reject and your note sit together in one card, then the photo's
  text, people and tags, then its camera, size, place and folder, with Show in Finder always in reach.
- **Settings, reorganized.** Six pages in three groups: General, Library, Files & Backups, Search & People,
  Performance and About. General gathers how the library looks: layout, grouping, photo size, featured
  photos, bursts, details beside photos and slideshow speed. Indexing shows as progress bars.
- **Smoother on the Mac.** Closing a photo flies it back to its place in the grid again, also after paging
  through photos with the arrow keys. Sheets, Settings, menus and the command palette fade away instead of
  vanishing.
- **Fixed a crash on the Mac** when opening and closing photos quickly.
- **Selecting looks calmer.** A selected photo keeps its full size inside an accent ring, so nothing jumps
  while you drag to select.
- **Moving from Google Photos.** A guide walks you through bringing a Google Takeout export into Opal. On
  Windows, the + beside Folders offers Add Folder, Import and Google Photos.

## 0.3.2

- **Auto and looks.** In Adjust Light & Color, Auto balances a photo in one click: darker photos get lighter
  without losing their highlights, flat ones get more contrast, and a color cast is softened. Eight looks
  (Vivid, Warm, Cool, Dramatic, Soft, Mono, Noir and Original) show as small previews of the photo you're
  editing. Each only sets the sliders, so you can take it further, undo it or export it like any edit.
- **Clearer sliders.** Each slider fills from its middle toward its value, and changed values read "+12" or "−8".
- **Editing on Windows.** The crop bar and the light and color panel are readable again in light mode, on a
  proper Windows surface with Windows sliders and buttons.
- **Remove Import is more careful.** It moves only the copies the import made to the Trash. A copy of the same
  photo you put elsewhere in your imports folder stays.
- **Exporting big videos.** Originals and videos are copied straight to the destination instead of being read
  into memory first, so long videos export without slowing down your Mac or PC.

## 0.3.1

- **Videos open again.** Opening a video no longer leaves an empty window. If something does go wrong, Opal
  shows what happened with a Reload button, and your library is untouched.
- **Bursts stack.** Shots taken a moment apart that look alike show as one photo: your Pick, else the sharpest.
  Click the count on it to see them all. Turn it off in Settings ▸ Library.
- **RAW+JPEG pairs are one photo.** The JPEG shows with a RAW badge. Press R to see the RAW, export it with
  your originals, and sidecar files reach both.
- **Choose models knowing the trade-off.** Settings ▸ Models shows how much each pack finds, how long your
  library would take and how much memory it needs.
- **Every import, in one place.** Imports go to Pictures ▸ Opal (or a folder you choose), and Opal shows what
  it will copy, how big it is and what you already have before anything copies. Each import is listed under
  Imports in the sidebar: open it to see exactly those photos, rename it, or remove it to move its copies to the
  Trash. A photo's info says where it came from.
- **Import from your iPhone or camera.** Plug it in and choose File ▸ Import: it's listed first. Photos are
  filed by day, Live Photos stay together, and what you've imported before is skipped.
- **Cloud folders are safe to add.** Photos in iCloud Drive, OneDrive or Dropbox that are only online are never
  downloaded or lost; Settings says how to include them. First run suggests your Pictures and cloud folders.
- **Clearer indexing problems.** If the search models can't be opened, indexing stops with a Try Again button
  instead of marking every photo as failed. Photos that can't be read get a Review button.
- **Crash reports.** If Opal quits unexpectedly, the next launch offers a report you can copy, with your home
  folder's name left out. Nothing is sent anywhere.
- **Accessibility.** Dialogs keep focus inside and return it when they close, photos are read out with their
  date and marks, and Reduce Transparency makes every glass surface solid. Arrow keys move around the photo
  grid (Shift+arrow selects), and the selection and search result counts are read out.
- **Linux, experimental.** An AppImage and a .deb. Text is read with ocrs (Latin script); HEIC, RAW and
  video need heif-dec, dcraw and ffmpeg installed.

## 0.3.0

- **Faster indexing, much smaller download.** The Best search models are 1.5 GB instead of 6.4 GB and look at
  photos about 1.5× faster, finding as much as before. Compact is 1.9 GB, for computers with 8 GB of memory.
  Models you already downloaded keep working: nothing is downloaded or indexed again.
- **See what you can search.** Newest photos are indexed first, and the sidebar says how many photos search
  covers and about how long is left.
- **Export.** File ▸ Export… saves copies as originals, JPEG or PNG, at full size or smaller, with or without
  your edits, location and details. Nothing in the folder is ever replaced.
- **Undo and redo.** Edit ▸ Undo takes back ratings, tags, albums, edits, notes, naming people and more.
- **Share.** Send photos with AirDrop, Messages, Mail or Nearby Sharing, sized for sharing and with your edits.
- **Slideshow, Compare and Print.** Play any album, search or selection full screen. Put 2 to 4 photos side by
  side and zoom into all at once to pick the sharpest. Print one or two to a page, or a contact sheet.
- **Pets.** Media Types lists your photos of dogs and cats, and "pets" works in search.
- **A map you can explore.** Places zooms and pans, with photo clusters that split as you zoom in.
- **Notes.** Write a note on any photo in its info panel; search finds it.
- **Google Takeout.** Add your Google Photos export as a folder: dates, places, favorites, descriptions and
  albums come with it.
- **Search inside videos (Mac).** Opal looks through each video, not only its first frame, and reads words that
  appear in it. A video found this way shows the matching moment and starts playing there.
- **Import from Apple Photos (Mac).** File ▸ Import from Photos Library… copies your originals in, from iCloud
  if needed, with favorites, albums and Live Photos.
- **Sidecar files.** Turn on Settings ▸ Library ▸ Save to sidecar files and Opal keeps ratings, tags, notes and
  named people in `.xmp` files next to your photos, where Lightroom, darktable and digiKam read them. Your
  photos are never changed.
- **Backups.** Opal saves a copy of your library every day, keeping a week of daily and a month of weekly
  copies. Restore one from Settings ▸ Library; if the library is ever damaged, Opal opens the newest on its own.

## 0.2.0

- **Themes.** The scenes, moods and subjects that recur in your library now gather on their own, like Golden
  hour, Dogs, Snowy peaks, or for quotes and notes, Missing someone and Finding home. Opal matches each photo
  by how it looks and by what its words say, on this computer, and shows a theme only when it is sure. Open a
  theme to see its photos, keep it as an album, take a photo out, or hide the theme. Your changes stay.
- **Welcome to Opal.** A short welcome on first launch says what Opal does and how big the one-time model
  download is, and starts it. Help ▸ Welcome to Opal shows it again.
- **Native icons.** The Mac uses SF Symbols and Windows uses Fluent icons throughout.
- Photos in a folder Opal cannot read for a moment (a permission change, a sleeping drive) are kept instead of
  being removed from the library.
- Opal forgets the thumbnails and analysis of photos that have been gone for 30 days, so the library stays
  small. Favorites, ratings, tags and albums are kept in case the photos come back.
- Opening a memory no longer shows "Nothing here yet" before its photos.
- Titles on Memories covers are easier to read over bright photos.

## 0.1.0

First release: search by feeling, moment, words and look; a timeline, Memories, Places, People, albums, smart
albums, tags, ratings and flags, duplicates, non-destructive edits, import and folder watching. Everything
runs on device.
