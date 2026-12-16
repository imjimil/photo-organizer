# Releasing Opal

Three channels, two workflows:

| Channel | Workflow | Starts when |
|---|---|---|
| GitHub Releases (`.dmg`, `-setup.exe`, `.msi`) | `release.yml` | you push a `v*` tag |
| Mac App Store (`.pkg` → TestFlight) | `store.yml` | you run it from the Actions tab |
| Microsoft Store (`.msix`) | `store.yml` | same run |

Secrets go in **Settings ▸ Secrets and variables ▸ Actions ▸ Secrets**, variables in the **Variables** tab
next to it. A `.p12` or profile becomes a secret as one line of base64: `base64 -i file.p12 | pbcopy`.

## Each release

1. Bump `version` in `src-tauri/tauri.conf.json` (and `package.json`, `src-tauri/Cargo.toml`) and add a `## <version>`
   entry to `CHANGELOG.md`: it becomes the release notes and TestFlight's What to Test. Commit, push.
2. `git tag v0.1.0 && git push origin v0.1.0`. The release workflow builds a **draft** release.
3. Try the installers from the draft, then press **Publish**. The website's Download button links to the
   latest published release.
4. For the stores: **Actions ▸ store ▸ Run workflow** (untick Microsoft Store for a TestFlight-only run). The Mac build goes to App Store Connect (TestFlight);
   the Microsoft Store package is submitted for certification, with What's new from the changelog
   (secrets `MS_STORE_TENANT_ID`, `MS_STORE_CLIENT_ID`, `MS_STORE_CLIENT_SECRET`, `MS_STORE_SELLER_ID`).

## GitHub release: signed and notarized Mac build

Without these secrets the workflow still runs, and the Mac build is unsigned (macOS then refuses to open it
until the user allows it in System Settings ▸ Privacy & Security).

| Secret | What |
|---|---|
| `APPLE_CERTIFICATE` | A **Developer ID Application** certificate with its private key, exported from Keychain Access as `.p12`, in base64 |
| `APPLE_CERTIFICATE_PASSWORD` | The password you gave that `.p12` |
| `APPLE_API_KEY` | Key ID of an App Store Connect API key (Users and Access ▸ Integrations ▸ Team keys, role **App Manager**) |
| `APPLE_API_ISSUER` | The Issuer ID shown above that keys table |
| `APPLE_API_PRIVATE_KEY` | The contents of the key's `AuthKey_XXXX.p8` file (downloadable once) |

The API key does the notarization here and the upload in the store workflow.

## GitHub release: updates

GitHub builds check `releases/latest/download/latest.json` at launch and every 24 h, download a newer version
quietly and offer **Update ready · Restart** in the sidebar (`src-tauri/src/updates.rs`, feature `updater`).
Store builds leave updating to their store and never carry the feature. A draft release isn't "latest", so
nobody is offered it until you publish it.

| Secret | What |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | The contents of `~/.tauri/opal-updater.key` on the Mac that made it (`cat ~/.tauri/opal-updater.key \| pbcopy`). No password. |

Its public half is in `src-tauri/tauri.updater.conf.json`. Without the secret the builds still work but never
update themselves. **Keep a copy of the key somewhere safe:** without it, the copies people already have can't
be updated, and a new key needs everyone to download Opal again by hand.

Windows installers are not signed. To sign them, get a code-signing certificate (or Azure Trusted Signing) and
follow [Tauri's Windows signing guide](https://tauri.app/distribute/sign/windows/).

Linux (experimental) builds an AppImage and a .deb on Ubuntu 24.04, so they run on that and newer (ONNX Runtime needs glibc 2.38). Linux has no
system OCR: it reads text with ocrs (Latin script, ~12 MB of models downloaded with the search models). On the
quote eval it scores nDCG@10 0.708 against Vision's 0.730 (2026-12-12, 4.4 images/s on an M-series Mac; run it
with `OPAL_OCR=ocrs` and `--features ocrs`). HEIC,
RAW and video use `heif-dec`, `dcraw` and `ffmpeg` when installed; otherwise the photo's error names the package.

## Mac App Store

One-time setup at [developer.apple.com](https://developer.apple.com/account):

1. **Identifiers**: register the App ID `com.opal.gallery`.
2. **Certificates**: create an **Apple Distribution** and a **Mac Installer Distribution** certificate; export
   each with its private key as `.p12` (one password for both).
3. **Profiles**: create a **Mac App Store Connect** profile for `com.opal.gallery` with the Apple Distribution
   certificate, and download it.
4. In [App Store Connect](https://appstoreconnect.apple.com), create the app (bundle ID `com.opal.gallery`).

| Secret | What |
|---|---|
| `MAS_APP_CERTIFICATE` | The Apple Distribution `.p12`, base64 |
| `MAS_INSTALLER_CERTIFICATE` | The Mac Installer Distribution `.p12`, base64 |
| `MAS_CERTIFICATE_PASSWORD` | Their password |
| `MAS_PROVISION_PROFILE` | The `.provisionprofile`, base64 |
| `APPLE_TEAM_ID` | Your Team ID (Membership details) |
| `APPLE_API_KEY`, `APPLE_API_ISSUER`, `APPLE_API_PRIVATE_KEY` | As above |

The store build runs in the App Sandbox (`src-tauri/Entitlements.appstore.plist`). It can reach only the
folders the user picks; `src-tauri/src/bookmarks.rs` keeps that access across launches. Before submitting for
review, test from TestFlight: add a folder, quit, reopen, and check the folder is still there and indexing.
The sandboxed app keeps its library in its own container
(`~/Library/Containers/com.opal.gallery/`), separate from the GitHub build's.

## Microsoft Store

In [Partner Center](https://partner.microsoft.com/dashboard), reserve the app's name, then open
**Product management ▸ Product identity** and copy these into repository **variables**:

| Variable | From Product identity |
|---|---|
| `MS_STORE_IDENTITY_NAME` | Package/Identity/Name |
| `MS_STORE_PUBLISHER` | Package/Identity/Publisher (starts with `CN=`) |
| `MS_STORE_PUBLISHER_NAME` | Package/Properties/PublisherDisplayName |
| `MS_STORE_APP_NAME` | The reserved name, if it isn't "Opal" |

Upload `Opal.msix` (from the store run's artifacts) under **Packages** in the submission. It does not need to
be signed: the Store signs it. The package declares `runFullTrust` (it is a desktop app); Partner Center asks
why, and "desktop app packaged as MSIX" is the answer.
