# syringa-audio-editor

Standalone music and SFX editor built on the `syringa-p` engine. It edits FM patches,
the 8-lane score/sequencer, mixer effects, SFX definitions, and on-disk game/engine
audio resource JSON files (`MusicResource`, `SfxResource`, `PatchResource`).

Read the [complete user guide](docs/user-guide.md) for panel walkthroughs, all CLI flags,
keyboard/gamepad/mouse controls, resource schemas, diagnostics, and troubleshooting.

## Quick start

```bash
cargo run -p syringa-audio-editor
cargo run -p syringa-audio-editor -- --project <content_dir>
```

## Run modes and CLI flags

Run from the workspace root:

```bash
# Interactive window
cargo run -p syringa-audio-editor

# Open with a resource workspace directory (expects music/, sfx/, optional patches/)
cargo run -p syringa-audio-editor -- --project <content_dir>
cargo run -p syringa-audio-editor -- --window-smoke
cargo run -p syringa-audio-editor -- --window-smoke --project <content_dir>
cargo run -p syringa-audio-editor -- --pointer-smoke --project <disposable_content_copy>
cargo run -p syringa-audio-editor -- --overview-audio-smoke

# Existing smokes and snapshots
cargo run -p syringa-audio-editor -- --scenario-smoke
cargo run -p syringa-audio-editor -- --ui-snapshot <dir>
cargo run -p syringa-audio-editor -- --version
cargo run -p syringa-audio-editor -- --help

# CPU-only headless resource editing smoke (no window, no wgpu, writes WAV + SVG)
cargo run -p syringa-audio-editor -- --resource-smoke <out_dir> [--project <content_dir>] [--music-id <id>] [--sfx-id <id>]

# Full end-to-end check with nested rebuild of an isolated copy of the game
cargo run -p syringa-audio-editor -- --resource-e2e-smoke [<out_dir>] [--music-id <id>] [--sfx-id <id>]
```

### `--resource-smoke` outputs

- `<out_dir>/content/{music,sfx}/...`: staged working copies (never touches `--project` originals).
- `<out_dir>/audio/*.wav`: 48 kHz mono PCM16 WAV before-independent edited music and SFX.
- `<out_dir>/spectrograms/{music,sfx}_spectrogram.svg`: CPU-rendered spectrograms.
- `<out_dir>/resource_smoke_report.json`: ids, peaks, frame counts, FNV-1a hashes, `music_changed`/`sfx_changed`.

### `--resource-e2e-smoke` outputs and safety

Default `<out_dir>` is `<workspace_root>/target/audio-diagnostics/editor/resource-e2e/`.
The orchestrator copies the game and `syringa-p` crates into `<out_dir>/ws` (never the
real `content/`), adds an `embed_probe` helper crate with an 8 MiB MSVC stack, and runs
nested `cargo build` commands with a dedicated cache target directory
`<workspace_root>/target/editor-resource-e2e-cache` so outer `cargo test` locks never
deadlock nested builds. Cargo uses `--offline` first and retries once without
`--offline` only if offline index/lock resolution is unavailable.

It builds and plays baseline resources first, edits and atomically saves resources in
the copy via `EditorApp`, rebuilds incrementally, then moves `<ws>` `content/` aside and
runs both the rebuilt game binary (`--embedded-audio-smoke`) and the probe from an empty
working directory. Afterward `content/` in the copy is restored. Artifacts live in:

- `<out_dir>/baseline/` and `<out_dir>/edited/`: `embedded_music.wav` (via `MusicDirector`),
  `embedded_sfx.wav` (via game `SfxDirector`), `direct_sfx.wav` (direct engine render of
  the embedded SFX model), spectrogram SVG and PNG files, `probe_report.json`.
- `<out_dir>/resource_e2e_report.json`: hashes, peaks, dominant frequencies, max abs diff,
  RMS diff, Pearson correlation against baseline and against renders of the saved JSON
  resources, and all boolean proof flags.
- `<out_dir>/build_logs/`: stdout/stderr logs of every cargo build and child run.

## Tests

```bash
# Fast default suite (no nested cargo builds; heavy test shows as ignored: 1)
cargo test -p syringa-audio-editor

# Explicit end-to-end nested game rebuild test (shares the warm cache target dir)
cargo test -p syringa-audio-editor --test resource_e2e -- --ignored --nocapture
```

## Resource browser and hotkeys

- `--project <dir>` loads resources and opens the resource browser on `Overview`.
- `O` on `Overview` toggles the resource browser (row 15 `Resource browser` also opens
  it via `RightTrigger` on gamepad). `O` on `Patches` keeps its preset-save behavior.
- In the browser: `ArrowUp`/`ArrowDown` or `DPadUp`/`DPadDown` select rows;
  `ArrowRight`/`D` or `RightTrigger` opens a file or runs an action row (`Save active
  resource`, `Revert unsaved changes`, `Close resource browser`). `Backspace` closes
  the browser.
- `Ctrl+S` on any panel atomically saves the active resource document to its file.
  Validation errors block saving, keep the file unchanged on disk, and are shown in
  `status` and `last_resource_errors` without closing the window. Unchanged files are
  never rewritten (mtime and formatting preserved). Stable `id` and `schema_version: 1`
  are preserved for existing documents.
- `Ctrl+R` on any panel (including Sequencer grid) reverts unsaved edits back to the
  last saved state without touching disk. Plain `S` and plain `R` keep their normal
  row-navigation and grid note-toggle behavior.
