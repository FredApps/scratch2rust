# Changelog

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
