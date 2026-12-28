# Store listings

Copy for App Store Connect and Partner Center. Character limits are in brackets. Screenshots and the Store
logo are in `design/store/`.

## Screenshots

| # | Mac (`design/store/mac/`, 2880 × 1800) | Windows (`design/store/windows/`, 3840 × 2160) | Says |
|---|---|---|---|
| 1 | `1-feeling.png` | `1-feeling.png` | Find a photo by how it felt. |
| 2 | `2-words.png` | `2-words.png` | Find the line you remember. |
| 3 | `3-plain.png` | `3-plain.png` | Ask the way you would say it. |
| 4 | `4-dark.png` | `4-dark.png` | Nothing leaves your Mac / PC. |
| 5 | `5-years.png` | `5-years.png` | A calm home for every photo. |
| 6 | `6-places.png` | `6-places.png` | See everywhere you have been. |

All are taken from the website's live demo by one script (`docs/website.md`). Upload them in this order: the first three show in search results. Mac shots are 16:10 PNGs with no alpha
channel, as App Store Connect requires. Windows shots are 16:9 PNGs (the Store takes 1366 × 768 up to 4K).
Partner Center's **Store logos ▸ 1:1 box art** takes `design/store/windows/store-logo-2160.png`.

Alt text for Partner Center's screenshot captions [200 each]:

1. Results for "feeling tiny under a huge sky": clouds over a hilltop, a rock in still water, the Milky Way, the northern lights.
2. A saved Robert Frost poem, with "miles to go" highlighted in the text Opal read from the image.
3. Results for "new york 2025", with 2025 shown as the date Opal understood.
4. Opal in dark appearance, showing results for "the sea when you need to think".
5. The library by year, from 2026 back to 2019, each year with one of its best photos.
6. Places: a world map with pins, and photos grouped by country and city.

## Shared facts

| Field | Value |
|---|---|
| Website / marketing URL | https://imjimil.github.io/opal/ |
| Support URL | https://github.com/imjimil/photo-organizer/issues |
| Privacy policy URL | https://imjimil.github.io/opal/privacy/ |
| Terms of use | https://imjimil.github.io/opal/terms/ |
| Copyright [200] | © 2026 *your name or company* |
| Category | Mac: Photography, then Productivity. Windows: Photo & video |
| Age rating | 4+ (Apple). IARC questionnaire: no user interaction, no shared location, no purchases → Everyone |

## Mac App Store (App Store Connect)

**Name** [30]

> Opal: Private Photo Search

"Opal" alone is likely taken on the App Store; this keeps it first and puts the two strongest search words in
the name, which Apple weights most.

**Subtitle** [30]

> Find photos by how they felt

**Promotional text** [170] (can change any time without review)

> Type a feeling, a moment or a line you remember, and Opal finds the photo. Everything runs on your Mac: no account, no uploads, no tracking.

**Keywords** [100] (commas, no spaces; words in the name and subtitle are already indexed, so they are left out)

> library,organizer,gallery,offline,ocr,text,quotes,screenshots,memories,duplicates,faces,albums,raw

**Description** [4000]

> Opal is a private photo library that you can search the way you remember. Describe a feeling, a moment or a line of text, and it finds the picture. Everything happens on your Mac. Nothing is uploaded.
>
> SEARCH THE WAY YOU REMEMBER
> • By feeling: "feeling tiny under a huge sky" finds the clouds, the stars and the lone figure by the lake.
> • By a moment: "slow sunday morning" finds the coffee, the dog under a blanket and breakfast by the window.
> • By the words inside: Opal reads the text in every image, so screenshots, book pages, recipes and signs are searchable. Put words in quotes to find them exactly, then select and copy them right on the photo.
> • By what is in it: "old cars", "a dog asleep". No tags needed.
> • By when and where: "beach last summer", "screenshots from March", "taken with the X100V". Opal shows what it understood as chips you can remove.
>
> Results arrive as you type. Open search for examples from your own photos, and narrow any answer by date, person, place, kind or folder.
>
> A FULL PHOTO LIBRARY
> • Years, Months and All: zoom from a whole life to one afternoon and back, in justified rows, a square grid or a details list.
> • Collections: memories, people, places, themes, media types, tags and imports on one page. Pin what you use most to the sidebar.
> • Memories: your trips and this week in past years, built from when and where photos were taken.
> • Hidden: keep photos out of the library, search and memories until you want them back.
> • Places: GPS turned into city and country names, worked out offline.
> • People: faces found and grouped on your Mac. Name someone and search for them.
> • Duplicates: exact copies and near-copies, with a suggestion for which one to keep.
> • Albums, smart albums, tags, star ratings and pick or reject flags. Ratings and keywords from Lightroom XMP sidecars are read in.
> • Gentle edits: crop, rotate, light, contrast, colour and warmth. Your original file is never rewritten.
> • HEIC, RAW, JPEG, PNG, WebP, TIFF, videos and Live Photos.
> • Import from a camera card or any folder, and folder watching that picks up new photos on its own.
> • A command palette (⌘K) to go anywhere or change any setting.
>
> PRIVATE BY DESIGN
> Opal has no account, no cloud and no telemetry. Text recognition, search, faces and places all run on your Mac. The only network use is a one-time download of the search models, each file checked against a fixed fingerprint. After that, Opal works offline.
>
> Your photos stay where they are. Opal indexes the folders you choose in place and never moves your files. It follows your Mac's light and dark appearance and accent colour.
>
> REQUIREMENTS
> A Mac with Apple silicon. 16 GB of memory for the Best search models (1.5 GB download), or 8 GB for Compact (1.9 GB). Opal suggests the right one for your Mac. You can browse your library right away; search turns on when the download finishes.

**What's New** [4000]: this version's `CHANGELOG.md` entry (not shown for the first version).

**App Privacy** (App Store Connect ▸ App Privacy): **Data Not Collected**. Opal collects nothing; the model
download sends no user data, and Hugging Face, which hosts the models, receives only the file requests.

**App Review notes** (App Review Information ▸ Notes)

> Opal is a local photo library. To try it: click Add Folder and choose any folder of pictures (the sandbox asks for access; Opal keeps it across launches with a security-scoped bookmark). Browsing works at once. Search needs the on-device models: Opal offers to download them (Compact is 1.9 GB) from Hugging Face. They are model weights (data), not executable code, and are checked against SHA-256 hashes. After the download, try searching "beach" or a phrase in quotes that appears in one of your images. No account or sign-in exists.

## Microsoft Store (Partner Center)

**Product name**: Opal (as reserved; set `MS_STORE_APP_NAME` if the reservation differs)

**Short description** [1000] (shown at the top of the listing)

> Find a photo by how it felt. Opal is a private photo library for Windows that you can search by a feeling, a moment or the words inside an image. Everything runs on your PC: no account, no uploads, no tracking.

**Description** [10000]

Use the Mac description with these changes:

- "Everything happens on your Mac" → "Everything happens on your PC"; every other "Mac" → "PC".
- In the command palette line, "(⌘K)" → "(Ctrl+K)".
- "It follows your Mac's light and dark appearance and accent colour." → "It follows Windows' light and dark mode and accent colour, uses Mica, and supports Snap Layouts on Windows 11."
- Replace REQUIREMENTS with:

> REQUIREMENTS
> Windows 10 or 11, 64-bit. 16 GB of memory for the Best search models (1.5 GB download), or 8 GB for Compact (1.9 GB). Opal suggests the right one for your PC. A DirectX 12 GPU speeds up indexing but is not required. HEIC photos need Microsoft's free HEIF Image Extensions; camera RAW needs the Raw Image Extension (included in recent Windows 11).

**Product features** [up to 20, 200 each]

1. Search by feeling: "feeling tiny under a huge sky" finds the photos and quotes that match the mood.
2. Search by a moment, in your own words: "slow sunday morning", "a dog asleep on the sofa".
3. Reads the text in every image on your PC, so screenshots, book pages and recipes are searchable and copyable.
4. Search by when and where in plain language: "beach last summer", "screenshots from March".
5. Private by design: no account, no uploads, no telemetry. Works offline after a one-time model download.
6. Years, Months and All: zoom from a whole life to one afternoon and back.
7. Memories of your trips and of this week in past years.
8. Places: photos on a world map and by city, worked out offline.
9. People: faces found and grouped on your PC. Name someone and search for them.
10. Finds duplicates and near-copies, and suggests which one to keep.
11. Albums, smart albums, tags, star ratings and pick or reject flags.
12. Non-destructive crop, rotate, light and colour. Originals are never rewritten.
13. HEIC, RAW, JPEG, PNG, WebP, TIFF and video.
14. Indexes your folders in place and picks up new photos automatically.

**Search terms** [7 terms, 30 characters each, 21 words in all]

> photo library · photo organizer · photo search · private photos · offline photo viewer · text in images · duplicate photos

**What's new in this version** [1500]: leave empty for the first submission.

**System requirements** (Properties ▸ System requirements): Memory minimum 8 GB, recommended 16 GB;
Architecture x64; DirectX recommended DirectX 12.

**Privacy policy URL** (Properties): https://imjimil.github.io/opal/privacy/ (required: the app downloads
models over the network).

**Notes for certification**

> Opal is a local photo library. Add a folder of pictures to browse. Search uses on-device models that Opal offers to download on first use (Compact is 1.9 GB, from Hugging Face, checked against SHA-256 hashes). No account or sign-in exists. The package declares runFullTrust because it is a desktop app packaged as MSIX.
