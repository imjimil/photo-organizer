# Opal redesign: find it by feeling, and get out of the way

Direction (2026-12-27): the owner approved the direction and the order in conversation, asked for mood search to be
"the soul of the app", and handed the how to the builder. Screens in stages 2, 3 and 5 are shown as mockups and
approved before they are built.

## Why

Opal has the features of a mature library. It isn't yet the app people recommend, for four reasons found by running it:

1. **Search is mistuned for ordinary photos.** On 2,000 everyday photos it scores nDCG@10 0.46 where its own image
   model alone scores 0.84. "My cat" shows other things first.
2. **Search is literal about feelings.** "Feeling exhausted and sad after a terrible day" finds sleeping cats.
3. **The window reads as a database.** Up to eight sidebar sections; a day with one photo takes a full row; the size
   buttons do nothing in People and Memories.
4. **First run explains instead of showing**, and a big library takes a night to index (1.8 photos/s on an M4).

## Goals

- "Blurry sunset after worst day you had" brings up sunsets that feel like that, and quotes that say it.
- Everyday search is right at the first result, and weak matches never pass as strong ones.
- Someone opening Opal for the first time sees their own photos in seconds and searches them within minutes.
- Any library works: 50 photos or 100,000, one photo a day or 500, quotes, family photos or RAW.
- It feels like it came with the computer, on a Mac and on Windows.

## Not doing

Cloud sync, accounts, generative editing, a phone app, a native rewrite. No feature is removed: Imports, Tags and
Duplicates get calmer places (stage 2).

**It would be a failure if** mood search made plain searches worse, a mood were ever shown as a judgement about
someone's photo, or the new sidebar made anything harder to reach than one click plus one.

## Approaches

| Decision | Considered | Chosen, and why |
|---|---|---|
| Foundation | Native rewrite (SwiftUI + WinUI); keep Tauri and use native parts where they show | **Keep.** A rewrite is two apps. In the browser preview, scrolling 100,000 photos held 60 fps; the faults found are layout, ranking and indexing. WebKit and WebView2 still need measuring (stage 5) |
| Ranking | Rank fusion with other weights; image only; scores on one scale | **One scale.** The only one that wins on both sets (table below) |
| Mood | Themes as filters; a mood space from the models already installed; a vision-language model describing each photo | **Mood space now**: no download, no re-indexing, visible gain. Descriptions are an experiment (stage 4), adopted only if they beat it |

## Stage 1: search

### What was measured (2026-12-27, Best pack, throwaway probe)

| Method | Everyday nDCG@10 / MRR | Quotes nDCG@10 / MRR |
|---|---|---|
| Today: equal-weight rank fusion | 0.460 / 0.69 | 0.715 / 0.91 |
| Image only | 0.844 / 0.97 | 0.623 / 0.87 |
| One scale | 0.843 / 0.97 | 0.733 / 0.93 |
| **One scale + mood (K = 1)** | **0.844 / 0.97** | **0.735 / 0.93** |

The constants were chosen on these same sets, so expect a little less on new libraries. Feelings were judged by eye on
nine queries, and the mood sentences were written knowing those queries. The mood set below is the real check.

### How a photo is scored

For a query, over the photos in this library:

- **Look** = (image cosine − median) / spread. Spread is 1.4826 × MAD. Median and spread come from a sample of the library.
- **Words** = 10 × max(0, text cosine − 0.25) × *gate*. The gate goes from 0 at 3 words to 1 at 15, counting words of
  3 letters or more, so a shop sign has no vote and a quote has a full one.
- **Mood** = Σ over the query's moods of *strength* × min(4, hypot(max(0, z_look − 1), max(0, z_words − 1) × gate)).
- **Score** = look + words + mood. Exact phrases still come first. A score of 4 or more is a strong match (precision
  0.71, recall 0.65 on everyday photos).

### Moods

Sixteen: sad, exhausted, lonely, grief, heartbreak, anxious, angry, hopeful, calm, joyful, love, nostalgic, cozy, awe,
dreamy, eerie. Each has a sentence for how it looks (image model) and one for what words about it say (text model).

A query has a mood when its text vector is within cosine 0.42 of the mood's words sentence; the closest three count,
with strength (cosine − 0.42) / 0.58. Measured: "blurry sunset after worst day you had" reads as exhausted 0.54 and sad
0.42; "missing someone who is gone" as grief 0.88; "a bicycle" as nothing.

Moods are never shown as labels on a photo and never saved. A result found by its mood says "Mood" where others say
"Look" or "Words".

### The mood set

24 mood queries, 16 of them never tried while designing this, on the everyday and quote photos together. The top 10 of each method are pooled, shuffled and graded
0, 1 or 2 by the owner without knowing which method found them (about 30 minutes). It joins the two existing sets as a
gate. This is the only thing that needs the owner's time.

### Results

Strong matches show first. The rest wait behind "Show 48 weaker matches". When nothing is strong, the best 12 show
under "Closest matches". Exact-phrase and filter-only searches have no weak part.

### Targets

Everyday ≥ 0.80, quotes ≥ 0.71, mood set better than today's engine by ≥ 0.10; 95% of searches under 300 ms with
100,000 photos on the owner's M4. Nothing is downloaded or indexed again.

## Stage 2: the shell

- **Sidebar:** Library, Favorites, Recently Added, Collections; then Albums (smart ones among them); then Folders.
  Anything can be pinned to the top.
- **Where the others go:** nothing is lost, and each also stays in the command palette and keeps its shortcut.

| Today | New home |
|---|---|
| People, Places, Memories, Themes | Collections, each a shelf with covers |
| Videos, Screenshots, RAW, Pets | Collections ▸ Media Types |
| Imports | Collections ▸ Imports; the newest also under Recently Added |
| Tags | Collections ▸ Tags; suggested in search |
| Duplicates, Hidden, photos that couldn't be read | Collections ▸ Utilities, with counts |

- **Library:** Years, Months, All. In All, neighbouring quiet days share rows with small date labels; a busy day keeps
  its header. Newest first stays.
- **Toolbar:** only controls that do something here. Zoom is one control, hidden where nothing zooms.
- **Search:** opening the field shows people, places, recent searches and three example feelings. Filters are separate
  from actions: Save as Smart Album moves out of the filter row.
- **Speed:** a date jump never blocks for more than 50 ms with 100,000 photos (up to 490 ms now, in the development
  build): cached date formatting, and loading around the target instead of everything before it.
- `App.tsx` (2,383 lines) is split along the views as they are rebuilt.

## Stage 3: first run

1. **Where are your photos?** The places found on this computer (Pictures, Photos library, cloud folders, a connected
   phone, Google Takeout), each with what will happen to them. One click each, drop also works.
2. **Your photos appear at once.** The grid fills as folders are read; no model is needed.
3. **Search gets ready quietly.** One line gives the size and says photos stay here. Continue on a metered or small disk
   asks first.
4. **The first search is about their photos:** when 200 are ready, up to three suggestions that have strong matches in
   this library.

Every step can be skipped and found again under Help.

## Stage 4: indexing speed, and descriptions

- **Mac:** try a Core ML build of the same image model on the GPU. A published conversion claims 224 ms against 1,395 ms
  on the CPU, unverified. Adopt if vectors match ours at cosine ≥ 0.99, all three sets hold, and it is ≥ 2.5× faster.
- **Windows:** try Windows ML's execution providers beside today's DirectML, which Microsoft now lists as legacy.
- **Descriptions (experiment):** a small vision-language model with a commercial-friendly license writes one sentence on
  scene and mood per photo, read by the text model. Adopt only if the mood set gains ≥ 0.05 and a photo takes ≤ 1.5 s.

Target: 5 photos/s or more on the owner's M4.

## Stage 5: native feel and the viewer

- Mac: Settings in its own window, native context menus, menu items that match what is selected.
- Windows: the same pass against Windows 11's own apps; video moments beyond the first frame.
- Measure scrolling and zoom in the real WebKit and WebView2 windows, and fix what drops frames.
- Check wide-color and HDR photos, and face grouping on a real family library with children, before promising either.

## Order

Stage 1, 2, 3, 4, 5. Each is its own release with its own plan. Stage 1 changes no layout, so it ships first.
Stages 2, 3 and 5 start with mockups; their plans are written once those are approved.

## Constraints

- Everything runs on the computer. No photo, query or mood leaves it.
- 8 GB machines keep working with the Compact pack. One model-heavy job at a time.
- Custom models keep loading: settings they don't have fall back to safe behavior.
- Existing conventions in `CLAUDE.md` and `DESIGN.md` hold; `DESIGN.md` is updated in the same change as the screen.
