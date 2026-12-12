# Changelog

What changed in each release of Opal. The newest is first; the release pages and TestFlight show the entry for
their version.

## Unreleased

- **Pets.** Media Types lists your photos of dogs and cats, and "pets" works in search.
- **Search inside videos (Mac).** Opal looks through each video, not only its first frame, and reads words that
  appear in it. A video found this way shows the matching moment and starts playing there.
- **Faster indexing, much smaller download.** The Best search models are now 1.5 GB instead of 6.4 GB and look
  at photos about 1.5× faster, finding as much as before. Compact is 1.9 GB and lighter on memory. If you already
  downloaded the models, nothing is downloaded or indexed again.
- **Indexing shows what you can search.** Newest photos are indexed first, and the sidebar says how many
  photos search covers and about how long is left.
- **Import from Apple Photos (Mac).** File ▸ Import from Photos Library… copies your originals in, from iCloud
  if needed, with favorites, albums and Live Photos.
- **Google Takeout.** Add your Google Photos export as a folder: dates, places, favorites and descriptions
  come from Google's sidecar files, and your albums can become albums here in one click.
- **A map you can explore.** Places now zooms and pans, with photo clusters that split as you zoom in, a finer
  coastline and state lines up close.
- **Print.** Print photos one or two to a page, or as a contact sheet of 20, with or without their names and
  dates.
- **Compare.** Put 2 to 4 photos side by side and zoom into all of them at once to pick the sharpest, then rate
  or flag right there.
- **Slideshow.** Play a slideshow of any album, search or selection: full screen, with soft crossfades, shuffle
  and three speeds. Press Esc to stop on the photo you like.
- **Share.** Share photos from the selection bar or the viewer with AirDrop, Messages, Mail or Nearby Sharing.
  Opal sends copies sized for sharing, with your edits; hold ⌥ (Shift on Windows) to send the originals.
- **Export.** File ▸ Export… (⇧⌘E, Ctrl+Shift+E) saves copies of your photos as originals, JPEG or PNG, at
  full size or smaller, with or without your edits, location and details, named as they are, by date or with
  a title. Nothing in the folder is ever replaced.
- **Undo and redo.** Edit ▸ Undo (⌘Z, Ctrl+Z) takes back ratings, tags, albums, edits, notes, naming people and
  more, and puts every photo back as it was. A change to many photos offers Undo right in its message.
- **Notes.** Write a note on any photo in its info panel. Notes are saved as you type and found by search.
- **Sidecar files.** Turn on Settings ▸ Library ▸ Save to sidecar files and Opal keeps your ratings, tags, notes
  and named people in small `.xmp` files next to your photos, where Lightroom, darktable and digiKam can read
  them. Your photos are never changed, and anything other apps wrote in those files is kept. If you reinstall
  Opal, it reads them back.
- **Backups.** Opal saves a copy of your library every day and keeps a week of daily copies and a month of
  weekly ones. Restore one from Settings ▸ Library. If the library file is ever damaged, Opal opens your newest
  backup on its own.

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
