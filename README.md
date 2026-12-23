# Scratch2Rust

Converts Scratch 2 (`.sb2`), Scratch 3 / TurboWarp (`.sb3`) and PenguinMod (`.pmp`) projects into a native Rust player. No WebView.

## Usage

    cargo run --release                                   # GUI
    cargo run --release -- project.sb2 output-folder      # command line

Then, inside the generated folder: `cargo run --release`. F5 starts, F6 pauses (when enabled), Escape stops, and F11 toggles fullscreen. The executable is named `project` (`project.exe` on Windows), and the original source is stored as `projects/project.sb`.

The GUI can set the app name, version, company, description, startup resolution, auto-start, initial fullscreen, runtime controls, pause button, cursor visibility, a PNG/ICO/EXE app icon, and a custom PNG cursor. Resolution changes only the player window and do not modify the Scratch project.

`runtime/` is the template copied on export; it does not build on its own (it needs `projects/project.sb`).
`examples/hello-sprite.sb3` is a small Scratch 3 project for exercising the export/build path.

Each exported project includes a GitHub Actions workflow that builds a Windows `.exe`, a macOS `.tar.gz`, and Linux `.tar.gz` plus `.AppImage`. Push the exported folder to a GitHub repository and run the workflow; download the files under the run's **Artifacts**. To publish permanent download links, push a version tag such as `v1.0.0`; the workflow creates a GitHub Release with all platform files. The Windows build uses the SDK already installed on GitHub's Windows runner to embed the executable's version metadata.

## Requirements

- Rust (https://rustup.rs).
- Windows local builds: MSVC C++ build tools and the Windows SDK; the generated GitHub Actions workflow uses a hosted Windows runner with the SDK installed.
- Linux: `libasound2-dev libgl1-mesa-dev libx11-dev libxi-dev libxkbcommon-dev pkg-config` (for the exported player; the converter itself needs none of these).
- Projects with custom extensions need a C compiler (QuickJS engine).
- Prebuilt releases include a Windows x64 executable, a macOS archive, and Linux x86_64 tarball, DEB and AppImage packages.

## Fidelity

- SB2: gradients, outlines, `viewBox` handling, monitors and music follow scratch-flash.
- SB3/PMP: monitors follow scratch-gui and music follows the scratch-vm music extension.
- Fonts are chosen by project format. Only the fonts in use are embedded.
- Instrument samples are embedded only when the project has music blocks.

## Known limitations

- No import of TurboWarp Packager HTML or Android target.
- No video, microphone, text to speech, translate or cloud variables.
- Extensions that need the DOM, network, Promises or the Scratch VM do not work. Most PenguinMod-only blocks are missing.
- Collision ignores distorting effects (fisheye, whirl, etc.).
- It is an interpreter, not a compiler like TurboWarp.

## Credits and licenses

Behavior was reimplemented by reading [scratch-flash](https://github.com/scratchfoundation/scratch-flash) (GPLv2), scratch-gui, scratch-vm and scratch-svg-renderer.
The instrument and drum samples in `assets/music/` come from scratch-flash (created for Scratch by Paul Madden) and scratch-vm.
Fonts come from [text2svg](https://github.com/mildannerofc/text2svg).
Check these licenses before distributing the converter or an exported game.
