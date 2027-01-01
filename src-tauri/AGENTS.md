# Tauri shell (src-tauri) — agent notes

Instructions for coding agents working in `src-tauri/`. All commands assume
the repo root. Sibling scoped instruction files also exist at `src/AGENTS.md`
and `mac-cli/AGENTS.md`.

## App icon pipeline

- Source of truth: `src-tauri/app-icon.svg` (1024x1024 canvas).
  `src-tauri/app-icon.png` is rendered from it:
  `rsvg-convert src-tauri/app-icon.svg -o src-tauri/app-icon.png`
  (rsvg-convert reproduces the committed PNG pixel-identically; verify with
  `magick compare -metric RMSE a.png b.png null:`)
- After changing the artwork, regenerate the icon set:
  `./node_modules/.bin/tauri icon src-tauri/app-icon.png -o src-tauri/icons`
  This rewrites every tracked file in `src-tauri/icons/`, but also creates
  untracked `src-tauri/icons/android/`, `src-tauri/icons/ios/` and
  `src-tauri/icons/64x64.png` — delete those (desktop-only app;
  `src-tauri/tauri.conf.json` references only `32x32.png`, `128x128.png`,
  `128x128@2x.png`, `icon.icns`, `icon.ico`).

## macOS icon grid

- System icons sit on an ~824x824 tile centered in the 1024 canvas (~100px
  transparent margin per side). Community-reverse-engineered grid, not an
  official Apple spec.
- macOS does NOT mask or rescale third-party `.icns` artwork: transparent
  padding and rounded corners must be baked into the image. A full-bleed tile
  renders ~9% larger than neighboring system icons in Dock/Launchpad/Finder.
- Corners are continuous-curvature (squircle), not a circular arc.
  `src-tauri/app-icon.svg` draws the tile as a superellipse (n=5) Bézier path;
  a plain `rx` rounded rect looks boxier. If the tile size ever changes,
  regenerate the path (superellipse sampled by arc length, Catmull-Rom to
  Bézier) instead of hand-editing coordinates.
- Do not use `/System/Applications/*/AppIcon.icns` as a size reference — on
  current macOS these are small placeholder files (real system icons live in
  asset catalogs). `CoreTypes.bundle/GenericApplicationIcon.icns` is legacy
  skeuomorphic style, not the modern grid.

## Verifying icons

- `magick src-tauri/app-icon.png -alpha extract -format "%@" info:`
  → expect `824x824+100+100`.
- For `src-tauri/icons/icon.icns`:
  `iconutil -c iconset -o /tmp/icons.iconset src-tauri/icons/icon.icns`,
  then measure the extracted PNGs the same way. Downsampled representations
  carry a few px of resampling halo in the raw alpha bbox; add
  `-threshold 4%` after `-alpha extract` to get the visible bbox.
- Rebuild the app bundle after icon changes; Finder/Dock can cache the old
  icon until the cache refreshes.

## Dev-mode Dock icon (macOS)

- `tauri dev` runs a bare binary (no .app bundle). On macOS, Tauri sets the
  Dock icon at every launch from bytes embedded in the binary at COMPILE time
  (tauri `app.rs`, "set the app icon in development" →
  `setApplicationIconImage` on `RunEvent::Ready`). The Dock/Launchpad view
  therefore shows the dev binary with this runtime-set icon.
- The embedded image is read during `generate_context!()` expansion
  (`src-tauri/src/lib.rs`) and is the FIRST `.png` in `bundle.icon`
  (tauri-codegen `find_icon`) — currently `src-tauri/icons/32x32.png`, so the
  dev Dock icon is a small upscale. Put a large PNG first in `bundle.icon`
  for a crisp dev icon.
- Cargo does NOT track `src-tauri/icons/*.png` as build inputs, so editing
  icons never triggers a rebuild. After changing icons, force a recompile
  (`touch src-tauri/src/lib.rs`) before restarting dev; the new icon appears
  at launch (runtime-set, no Dock cache flush needed).
