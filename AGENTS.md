# Agent instructions

## Project layout

- `src/` contains the Scratch-to-Rust converter.
- `runtime/` is the Rust template copied into exported games. It is excluded from the root Cargo workspace, so root-level checks do not validate it.
- `assets/` contains fonts and music samples embedded in exports. Check their upstream terms before changing or redistributing them; see the open licensing issue (#4).
- `packaging/linux/` contains Linux packaging assets and scripts.

## Development checks

For converter changes, run:

```sh
cargo fmt --all -- --check
cargo test --locked
cargo build --release --locked
```

For changes under `runtime/`, follow the `runtime` job in `.github/workflows/build.yml`. It assembles a minimal exported project and runs the runtime tests and builds, including the `ext` feature.

## AI-assisted development

The maintainer reports that Claude Sonnet 5.6 assisted with this project's development. Treat AI-generated suggestions as drafts: review changes against the source and expected Scratch behavior, and run the relevant checks. Do not attribute specific code or decisions to the model unless project records support that attribution.
