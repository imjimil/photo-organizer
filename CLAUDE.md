# Opal

Private photo library for macOS and Windows (Tauri 2). What it is and for whom: `PRODUCT.md`. UI rules,
motion and every feature's design: `DESIGN.md`. Releasing: `docs/releasing.md`. Website and its live demo: `docs/website.md`.

## Layout
- `crates/opal-core`: the engine (scan, models, OCR, search, store, jobs). Most logic and tests live here.
- `src-tauri`: the app shell, menus and Tauri commands (`commands.rs`, registered in `lib.rs`).
- `frontend/src`: React UI. `api.ts` is the only bridge to Rust.
- `eval/`: search-quality queries and baselines.

## Commands
- Dev, browser with mock data: `npm run dev` → http://localhost:5173 (`?first` = no folders yet, `?setup` = models missing)
- Dev, real app: `npm run dev:desktop`
- Rust tests: `cargo test --workspace`; one file: `cargo test -p opal-core --test themes`
- Rust lint: `cargo +1.100 clippy --workspace --all-targets -- -D warnings` (CI's clippy is newer than stable)
- Frontend (in `frontend/`): `npx tsc -b && npx eslint src && npx vitest run`; one file: `npx vitest run src/lib/x.test.ts`
- Type check is `tsc -b`. `tsc --noEmit -p .` checks nothing (solution tsconfig).

## Conventions
- No rustfmt: long lines are house style. Don't reformat files you didn't change.
- A new Tauri command also gets a stand-in in `frontend/src/dev/mock.ts`, or the browser preview breaks.
- Schema changes: a new `crates/opal-core/src/store/migrate_N.sql`, appended to `MIGRATIONS` in `store/mod.rs`.
  Never edit an existing migration.
- A new icon goes in three places: `lib/symbols.ts` (SF Symbol, Mac), `components/iconsWin.ts` (Fluent,
  Windows) and `components/Icon.tsx` (fallback).
- Platform differences go through `isMac` (`lib/platform`); check both looks in light and dark.
- Commits: `type(scope): summary` (feat, fix, docs, tune, ci, release).

## Platform and checks
- Windows-only code is verified only in CI. Push and read the Windows job before calling it done.
- Screenshots of the browser preview: chrome-headless-shell only, never system Chrome.
- Models are big (up to ~4 GB in memory): run one model-heavy job at a time.

## Releases
- Bump `version` in `src-tauri/tauri.conf.json`, `package.json` and both `Cargo.toml`, and add a
  `## <version>` entry to `CHANGELOG.md`: it becomes the GitHub release notes, TestFlight's What to Test and
  the Microsoft Store's What's new.
- Tag `v<version>` → draft GitHub release. Actions ▸ store → TestFlight + Microsoft Store.
