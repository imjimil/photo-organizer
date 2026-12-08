# Onboarding sheet and Themes: design

Date: 2026-12-07. Status: approved in conversation (onboarding sketch; Themes as browsable groups, option A).

## Why

Opal is a paid app. Two things stand between a new user and the moment it clicks:

1. **First run explains nothing.** The first screen says "Add your photo folders". The several-GB model
   download only appears when the first search hits a wall ("Search needs a one-time download"). The user
   learns what Opal is by bumping into it.
2. **A library does not organize itself.** Search finds a photo you can describe; nothing shows you what is
   *in* your library. Competitors either attach generic labels to every photo (PhotoPrism, digiKam: noisy,
   widely called poor) or showed fixed object categories (Google Photos "Things", since pulled from the
   Search tab). The owner wants the opposite: groups that feel like they were made for this library, with
   mood as well as subject, and no tagging work.

## Goals

- An Apple-style welcome sheet on first run: what Opal does in four short rows, then one button. The model
  download is announced there and starts on Continue, so search is usually ready before the first query.
- **Themes**: a sidebar view of the recurring themes in *this* library ("Golden hour", "Cozy coffee
  mornings", "Snowy days", "Dogs being dogs"), each a cover tile that opens its photos. Computed on device
  from the image vectors Opal already stores; no new model, no new download, seconds of work.
- Accuracy over coverage: a theme that is wrong is worse than a theme that is missing. A photo shows in a
  theme only when the model is clearly confident; a theme shows only with enough photos to be a theme.
- The user can correct it: hide a theme, remove a photo from a theme, keep a theme as a real album. Their
  corrections survive every recompute.
- Polished: motion per DESIGN.md (answers actions, springs, reduced-motion fades), native type and color.

## Non-goals

- Per-photo machine tags in the info panel or in `#tag` search (option B, declined). User tags stay the
  user's: Themes never write to the `tags` table, so XMP keyword import ("only content with no tags yet")
  and hand-made tags are untouched.
- Combining themes with people or places ("Maya at the beach"). Worth a later pass; Memories already does
  places.
- A "What's new" sheet for existing users. First run only.

## Anti-goals (failure even if it works)

- Generic, taxonomy-feeling names ("Outdoor", "Object", "Indoor scene").
- Themes that contain obviously wrong photos on the demo library.
- Any extra network traffic, or a model load the user notices (UI stalls, memory spikes beside indexing).
- Onboarding that feels like a web signup flow: multiple pages, account talk, forced tours.

## Approaches considered (Themes)

1. **Zero-shot per photo against a curated vocabulary, aggregated into themes** (chosen). Each photo's image
   vector is compared with the text vectors of ~150 hand-written phrases (scene, mood, light, season,
   activity, subject). Membership needs both an outlier score for that phrase within this library and an
   absolute confidence floor, and the phrase must be among the photo's best few. Themes are phrases with
   enough members; near-identical themes merge. Pros: exact names we control (no generic labels), works on
   any library size in a streaming pass, accurate because SigLIP is trained for exactly this multi-label
   matching. Cons: can only find themes the vocabulary names, so the vocabulary is the product.
2. **Cluster first, name after** (CLIP-Topic style: k-means/HDBSCAN on vectors, name by nearest phrase).
   Finds library-specific groups, but clusters are by overall look, so names often fit only half a cluster;
   k-means on 1152-dim vectors for 100k photos is minutes of CPU; research reports plain k-means on CLIP
   vectors as weak. Rejected for v1.
3. **A captioning / tagging model** (RAM++, a VLM). Richer, but a new multi-GB download and slow indexing,
   against the product's privacy and speed promises. Rejected.

## Design: Themes

### Vocabulary (`crates/opal-core/src/themes.rs`)

A static list of `Phrase { title, prompt }`. The title is what the user sees (sentence case, warm, specific:
"Golden hour", "Rainy days", "Lazy Sundays", "Coffee moments"); the prompt is what the model reads ("a photo
taken at golden hour with warm low sunlight"). About 150, grouped in the source by kind: light, weather and
season, places and scenes, moments and activities, food and drink, animals, people moods (without naming
people), style (black and white, minimal). Every title must pass: would a person be glad to see this group
of their photos? No "Outdoor", "Object", "Indoor".

### Scoring (pure, unit-tested)

Inputs: L2-normalized image vectors of visible content (current image model) and the phrase vectors (the
image model's text tower). For photo i and phrase p, cosine c(i,p).

- Per phrase over this library: mean m(p), standard deviation s(p); z(i,p) = (c - m)/s. This cancels each
  prompt's bias (some prompts score high on everything).
- Global floor: the mean and standard deviation of all c(i,p) (nearly all non-matching pairs); a match must
  exceed `global_mean + G * global_std`. Scale-free, so it holds for the Best and Compact packs and for
  custom CLIP-like models. This floor is what stops "the 5 most beach-like photos" in a library with no
  beach from becoming a theme.
- Photo i joins phrase p when: z ≥ Z, c ≥ floor, and p is among i's top K phrases by z.
- Theme kept when members ≥ max(MIN_THEME, N / 400). Themes whose member sets overlap with Jaccard ≥ 0.5 merge
  into the one with the higher mean z. At most 40 themes, ordered by size × mean z.
- Cover: the member with the highest z, preferring photos that are not screenshots.
- Constants G, Z, K, MIN_THEME are calibrated on the real demo library (245 photos, Best pack) by looking at
  the members of every theme, and recorded with the evidence in the plan. Starting point: Z 1.5, K 3, G 3,
  MIN_THEME 6.

### When it runs and where it is stored

- Phrase vectors are cached per image model in a table, so the text tower loads only when the vocabulary or
  model changes (one load, a few seconds, at the end of an index run, after the vision tower is freed).
- Themes are recomputed at the end of an index run when image vectors changed since the last compute
  (a setting holds the latest `image_embed` `updated_at` seen). Vectors stream from sqlite-vec in chunks,
  so memory stays at N × phrases scores, not N × 1152 floats, and the store lock is not held for the scan.
- Stored as `themes(title, cover, score, rank)` and `theme_items(title, content_hash, z)`, replaced
  whole each compute. Reads filter to visible content, so deleted or offline photos drop out at once.
- User corrections: `theme_hidden(title)` and `theme_removed(title, content_hash)`, applied at read time
  and never cleared by a recompute.

### Interface

- Sidebar: **Themes** in the Library section, after Memories (icon: the platform's sparkles / "wand"
  glyph). Hidden until at least one theme exists.
- View (⌘ shortcut follows Memories): cover tiles like Memories, title and "128 photos" over a gradient,
  tiles rise and fade in with a 30 ms stagger on first show; hover lifts the image (scale 1.02, 200 ms).
- Opening a theme shows its photos (best match first) with the title and count, Back/Escape returns, like a
  memory. Header action: **Keep as Album** (creates the album with these photos and selects it).
- Selection in an open theme: **Remove from Theme**. Context menu on a tile: **Hide Theme**.
- Empty states: models not ready ("Themes appear once Opal has looked at your photos"); indexing still
  running with none yet; library too small.

## Design: Onboarding sheet

- Shown once, on first launch with no folders (remembered in `localStorage`, key `opal.welcomed`). Help menu
  ▸ "Welcome to Opal" reopens it.
- Centered sheet over the existing Welcome screen, Apple "Welcome to" style: app glyph, "Welcome to Opal",
  four rows (platform icon, bold title, one line): Search by feeling; Words inside every image; Your library,
  organized (Themes, Memories, People); Private by design. A fine-print line states the one-time model
  download with its size, from Hugging Face. One primary button: **Continue**.
- Continue: closes the sheet, starts the model download if models are missing (the existing background
  download), and leaves the user on "Add your photo folders". The download's progress already shows in the
  app; Setup still covers a cancelled or failed download.
- Motion: backdrop fades in (200 ms); the sheet springs from 0.96 to 1 with a fade; rows rise 6 px and fade
  in with a 60 ms stagger; reduced motion: fades only. Escape and Continue close it.

## Constraints

- One heavy job at a time on a 16 GB Mac: the theme pass runs inside the index job, after Tier 1, and its
  text-tower load is the only model load then.
- No new dependencies. No network.
- Windows and macOS: icons through the existing symbol maps (`symbols.ts`, `iconsWin.ts`).
- Browser preview (`dev/mock.ts`) gets themes too, for screenshots and UI work.

## Left to the builder

Exact vocabulary wording (within the rules above), the calibrated constants, CSS details within DESIGN.md's
visual system, the `⌘` number for Themes, and copy for empty states in the app's voice.
