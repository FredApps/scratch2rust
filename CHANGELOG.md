# Changelog

## 1.1.1 (2026-12-23)

### Added
- Option to hide the console window of exported games on Windows (on by default).
- ARM64 for GitHub actions (Claude Sonnet 5.6).

### Fixed
- SB2 text is now placed like the Scratch 2 Flash player: `x`/`y` are ignored when the element has a `transform`, with per-font line metrics, multiple lines, no kerning, and Helvetica 18 as the default.
- SB3 text converted from Scratch 2 is no longer shifted down by `alignment-baseline`.

## 1.1.0 (2026-12-23)
### Fixed
- Fixed exported game builds and release artifacts across platforms, including Windows SDK lookup, artifact paths, and Cargo.lock version updates.
- Fixed runtime sound stopping and audio-sink completion behavior.
- Improved project conversion and loading reliability with safer block handling and bounded asset decoding.
- Fixed VM and rendering edge cases affecting clone cleanup, monitors, input, and value handling.

## 1.0.0 (2026-12-22)

First stable release.
### Added
- SB2, SB3 and PMP loaders, and a native Rust runtime with parallel asset loading.
- Music blocks (notes, drums, instruments, tempo) using the original Scratch 2 and Scratch 3 samples.
- Variable and list monitors in Scratch 2 and Scratch 3 styles.
- Custom extension support through QuickJS (non-DOM extensions).
- "When timer > N" hat.
### Fixed
- ADPCM sounds in SB2 projects no longer end with extra samples.
- A script restarted by its own broadcast no longer keeps running the old copy.
- Stop and green flag now clear graphic and sound effects.
- Very short clicks and key presses are no longer lost between logic steps.
- A timed speech bubble no longer erases a newer one.
- SB2 gradients and gradient outlines now match the Flash player.
