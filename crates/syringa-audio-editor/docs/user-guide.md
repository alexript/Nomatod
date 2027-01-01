# Music & SFX Editor User Guide

`syringa-audio-editor` is the standalone editor for music, FM patches, and sound
effects produced by the `syringa-p` engine. It can edit an in-memory project or open
versioned `MusicResource`, `PatchResource`, and `SfxResource` JSON files from a content
workspace.

The interactive editor uses a native window and a vector `wgpu` renderer. Music and
SFX are synthesized as FM instructions; no recorded audio files are used as source
assets. Keyboard and gamepad cover the complete workflow. A mouse is optional.

## 1. Start the editor

Run commands from the workspace root:

```bash
cargo run -p syringa-audio-editor
```

Open a resource workspace:

```bash
cargo run -p syringa-audio-editor -- --project crates/nomatod/content
```

The workspace expects `music/*.json`, `sfx/*.json`, and `patches/*.json` where those
directories are present. The resource browser opens on **Overview**. Use a working copy
when experimenting or running write-capable acceptance scripts.

The editor starts without an unsolicited native audition note. The initial graph is an
offline preview. Press `P` to start the transport, or audition explicitly with
`Space`/`Enter`.

## 2. Panels and everyday workflow

Use `Tab`, `Shift+Tab`, number keys `1`–`6`, or a mouse click on a tab:

| Key | Panel | Purpose |
| --- | --- | --- |
| `1` | Overview | Transport, live/recorded signal graphs, export, resource browser |
| `2` | FM Patch | Four FM operators, modulation, global patch settings, preset library |
| `3` | Sequencer | Tracks, notes, patterns, sections, variations, transitions, loops |
| `4` | FX & Mixer | Music/SFX buses, effects, sends, bypass, volumes, voice limits |
| `5` | SFX Lab | SFX resource fields, patch source, ADSR override, variation and cooldown |
| `6` | API Checklist | Executable engine capability bindings and their current values |

In a parameter list, `ArrowUp`/`ArrowDown` (or `W`/`S`) select a row and
`ArrowRight`/`ArrowLeft` (or `D`/`A`) increase/decrease its value. `Space`, `Enter`, or
the gamepad South/Start button auditions the current patch or SFX. `M` toggles mute.

### 2.1 Create or edit a track

1. Open **Sequencer** (`3`).
2. Use the parameter list for track count, active track, patch, mute/solo, grid step,
   pattern, section, transition, and loop settings. Activate or adjust the selected row
   with Left/Right.
3. Press `G` to switch between the parameter list and note grid.
4. In grid mode, use arrows (or `W`/`A`/`S`/`D`) to choose a track and tick.
5. Press `R` to toggle a note at the cursor and `Backspace` to delete the current note.
6. Use `Q`/`E` for pitch, `F` for the next duration, `U` for velocity, and `Shift+U` to
   decrease velocity.
7. Use `Ctrl+Z` to undo and `Ctrl+Y` or `Ctrl+Shift+Z` to redo.

Patterns have their own note lists. Sections order and repeat patterns, can select a
variation, and use transitions to define the form. Fragment looping can be enabled from
the sequencer's loop controls; the transport then repeats the selected tick range.

Mouse editing in the grid:

- Left-click an empty cell to select it and add a note. Click a note to select it.
- Right-click a note to delete it.
- Drag a note horizontally to move it to another tick.
- Drag its right edge to change duration.
- Hold `Shift` and drag vertically to change velocity.
- Use the wheel to move through ticks and scroll the visible window.
- Hold `Shift` and use the wheel, including a horizontal wheel delta, to zoom the grid.
- Press `Esc` during a drag to cancel without changing the project. A completed drag
  creates one undo history entry.

### 2.2 Create or edit an FM patch

1. Open **FM Patch** (`2`).
2. Use `Q`/`E` to change inspector scope and `F` to select the next operator.
3. Edit ratio, detune, level, feedback, noise, ADSR, routing, LFO, pitch envelope, pan,
   sends, and global parameters through the visible rows.
4. In **Matrix** scope, use the 4×4 modulation matrix. Click or drag within a cell to set
   its weight in `-8..+8`; the corresponding row, column, and ModWeight row are selected.
5. In **Library** scope, select an entry and press `L` to load it. `O` saves the current
   patch to the user library. `B` assigns the patch to the current track.
6. `J` exports patch JSON, `N` imports it, `Y` validates a JSON round trip, and `V`
   toggles live audition after edits.

Numeric rows and library/operator controls also accept mouse clicks, drags, and wheel
input. ADSR, modulation, and RMS curves are generated from the actual patch model.

### 2.3 Create or edit an SFX resource

1. Open **SFX Lab** (`5`).
2. Edit the stable resource ID, patch reference or inline source, frequency, volume,
   velocity, duration, tick rate, cooldown, priority, category, pitch/velocity variation,
   ADSR override, and polyphony through the parameter rows.
3. Audition with `Space`/`Enter`. Each interactive audition has a finite duration and
   replaces the previous audition voice rather than accumulating an infinite tone.
4. Press `J` to save SFX JSON, `N` to load it, `Y` to check round-trip serialization,
   `B` to use the current inspector patch, and `T` to cycle the polyphony limit.

Mouse drag and wheel input edit the same validated fields.

### 2.4 Mix music and effects

Open **FX & Mixer** (`4`). Select the Music or SFX bus, then adjust:

- Delay time, feedback, and mix. Feedback is limited to `0..=0.85`.
- Reverb size, damping, and mix.
- Distortion drive and mix.
- Per-bus delay/reverb/distortion sends and bypass switches.
- Music/SFX volume, master mute, per-track mute/solo, stereo width, pan, and bus level.
- Polyphony limit (4–8) and the voice-stealing demonstration controls.

The voice panel shows active/releasing voices and stealing counters. Mouse drag edits
numeric values; clicks operate bus selection, mute/solo, and bypass controls.

### 2.5 Inspect and export the signal

**Overview → Signal** contains waveform, FFT spectrum, spectrogram, and voice history.
**Overview → Tracks & FX** contains note timeline, effects mixer, output load, and
envelope graphs. Switch pages through the Overview view controls.

- `F4` switches between **Live** and **Recording**.
- On the recording timeline, click or drag to seek, use the wheel to pan, and hold
  `Shift` with the wheel to zoom. `Esc` cancels an in-progress timeline drag.
- `X` exports WAV plus SVG/PNG diagnostics. The Overview `Export WAV` row and its mouse
  control invoke the same export.
- `P` plays/pauses, `H` stops, and `C` toggles the sample-accurate metronome.

Native audio production runs on an engine-owned worker. Expensive graph refresh, vector
tessellation, and GPU submission therefore do not synthesize audio on the UI thread.
The UI consumes only the latest bounded visualization snapshot.

### 2.6 Use the API Checklist

Open **API Checklist** (`6`). Use `Q`/`E` to change capability group, arrows to select a
bound control, and the normal adjust/audition action to apply it. Mouse wheel moves the
selection; clicking a row applies its capability. The panel reports the current value
and the number of activations that changed the model, audio, or graphs.

## 3. Resource files and safe saving

Every resource is UTF-8 JSON with `schema_version: 1` and a stable string `id`.
Production game binaries embed the resources at compile time; the editor works with the
external source files.

Canonical locations:

```text
crates/syringa-p/assets/patches/*.json       Shared engine presets
crates/nomatod/content/patches/*.json       Game FM patches
crates/nomatod/content/music/*.json         Game music forms and notes
crates/nomatod/content/sfx/*.json           Game SFX instructions
```

Important validation includes schema version, stable ID syntax, finite parameter ranges,
patch references, polyphony and track limits, pattern/section links, note timing, and
SFX patch source. SFX must have exactly one of `patch_id` or inline `patch`.

### Resource browser

- Press `O` on Overview or activate the `Resource browser` row.
- `ArrowUp`/`ArrowDown` or D-pad select a file/action row.
- `ArrowRight`, `D`, or RightTrigger opens a file or runs the selected action.
- Mouse click opens a file or activates **Save active resource**, **Revert unsaved
  changes**, or **Close resource browser**.
- `O` or `Backspace` closes the browser.
- `Ctrl+S` saves the active document on any panel. `Ctrl+R` reverts unsaved changes to
  the last saved state without writing to disk.

Files are opened leniently so validation errors can be inspected. Invalid values block
saving and appear in the status/error area without closing the window. Writes are atomic
through a temporary file and rename. An unchanged file is not rewritten. Independent
file drafts remain independent while switching documents.

## 4. Command-line reference

| Flag | Purpose |
| --- | --- |
| `--project <dir>` | Open the external resource workspace in interactive or supported smoke modes |
| `--window-smoke` | Present 24 native vector frames across four panels with the transport playing |
| `--pointer-smoke` | Run 37 hover/click/drag/wheel checks across all six panels; writes a JSON report |
| `--overview-audio-smoke` | Stress native audio for 120 intensive Overview frames and check tempo/continuity |
| `--scenario-smoke` | Run the headless eight-track acceptance scenario and export WAV/SVG/PNG |
| `--ui-snapshot <dir>` | Export offscreen PNG snapshots of all tabs and selected panel variants |
| `--resource-smoke <out_dir>` | Run CPU-only resource editing, strict rereading, WAV and SVG export |
| `--resource-e2e-smoke [out_dir]` | Rebuild an isolated game copy and verify edited resources embedded in its binary |
| `--music-id <id>` | Select a music resource for resource smoke/e2e smoke |
| `--sfx-id <id>` | Select an SFX resource for resource smoke/e2e smoke |
| `--version` | Print the editor and engine version |
| `--help`, `-h` | Print CLI usage |

`--music-id` and `--sfx-id` require a resource smoke or resource e2e mode. Explicit run
modes are mutually exclusive.

Examples:

```bash
# Native window smoke
cargo run -p syringa-audio-editor -- --window-smoke

# Full pointer acceptance on a disposable resource copy
cargo run -p syringa-audio-editor -- --pointer-smoke --project <content_copy>

# Native Overview/audio continuity check
cargo run -p syringa-audio-editor -- --overview-audio-smoke

# Headless user workflow and exports
cargo run -p syringa-audio-editor -- --scenario-smoke

# CPU-only resource workflow; originals supplied by --project are not modified
cargo run -p syringa-audio-editor -- --resource-smoke target/audio-diagnostics/my-resource-check --project <content_dir>

# Explicit heavy embedded-resource verification
cargo run -p syringa-audio-editor -- --resource-e2e-smoke
```

Diagnostic output is written below `target/audio-diagnostics/`, not into game assets.
Pointer smoke writes `pointer-smoke/report.json`; Overview audio smoke writes
`overview-worker/native_overview_smoke.json`. The resource e2e mode uses a separate
`target/editor-resource-e2e-cache` for nested builds.

## 5. Keyboard and gamepad quick reference

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Next/previous panel | `Tab` / `Shift+Tab`, or `1`–`6` | RightShoulder / D-pad outside grid |
| Select row/cell | Arrows or `W`/`A`/`S`/`D` | D-pad |
| Increase/decrease | Right/Left or `D`/`A` | RightTrigger / LeftTrigger |
| Audition | `Space` / `Enter` | South or Start |
| Play/pause | `P` | Select |
| Stop | `H` | LeftShoulder |
| Metronome | `C` | — |
| Live/Recording | `F4` | — |
| Export WAV and graphs | `X` | RightTrigger on the export row |
| Mute | `M` | North |
| Sequencer grid focus | `G` | — |
| Toggle note / delete | `R` / `Backspace` | West / — |
| Pitch down/up | `E` / `Q` | — |
| Next duration | `F` | North or RightTrigger in grid |
| Previous duration | — | LeftTrigger in grid |
| Velocity up/down | `U` / `Shift+U` | — |
| Undo | `Ctrl+Z` | — |
| Redo | `Ctrl+Y` or `Ctrl+Shift+Z` | — |
| Save/revert active resource | `Ctrl+S` / `Ctrl+R` | Save/Revert action rows |
| Resource browser | `O` on Overview; `Backspace` closes | Overview row, then D-pad/RightTrigger |
| Patch scope/operator | `Q`/`E`, `F` | Row controls |
| Library load/save | `L` / `O` on FM Patch | Row controls |
| Assign patch / export / import / round trip | `B` / `J` / `N` / `Y` | Row controls |
| Patch live audition toggle | `V` | Row control |
| SFX save/load/round trip/use patch | `J`/`N`/`Y`/`B` on SFX Lab | Row controls |
| SFX polyphony cycle | `T` on SFX Lab | Row control |
| API capability group | `Q`/`E` on API Checklist | Row controls |
| Cancel drag / exit | `Esc` during a drag / otherwise `Esc` | East exits; Esc is needed for mouse drag cancel |

A mouse click changes panel focus consistently with tab/keyboard selection. The custom
cursor and hover highlight are vector geometry. No mouse action is required to complete
any editor workflow.

## 6. Troubleshooting

### No resource files are visible

Pass `--project <content_dir>` and check for `music/`, `sfx/`, and `patches/` JSON
subdirectories. Without a workspace the editor still supports the in-memory project,
but there is no external active resource to save or revert.

### A file opens with `!ERR` or saving is blocked

Read the field path in the validation panel. Correct schema, ID, references, ranges, and
note/form structure. Saving remains blocked until validation passes; the previous file
is preserved. Revert discards only unsaved editor changes.

### A saved edit is not visible in another file

Each file has an independent draft. Activate that resource, then save it explicitly.
Use `Ctrl+R` only for the active document.

### Native audio is unavailable

The editor falls back to deterministic offline rendering. Interactive native playback
and native-only smoke checks require a working default output device. Startup remains
silent until transport or audition is explicitly requested.

### PNG export or interactive rendering fails

These paths require a compatible `wgpu` adapter/device. CPU-only resource smoke does
not create a window or GPU device. SVG and WAV paths remain available in their supported
headless workflows.

### Audio must remain continuous during heavy graphics

Run `--overview-audio-smoke`. It checks native callback underruns/rebuffering, production
repeats, PCM accounting, steady-state tempo, and latest-snapshot behavior. Pointer smoke
additionally checks native audio metrics while editing all panels.

### A drag was started by mistake

Press `Esc` before releasing the mouse button. Sequencer, parameter/matrix, and timeline
drags support cancellation; releasing after cancellation does not apply the edit.
Pressing `Esc` outside a drag requests editor exit.

## 7. Development verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p syringa-audio-editor -- --scenario-smoke
cargo run -p syringa-audio-editor -- --window-smoke
```

The nested resource e2e test is intentionally ignored by default. Run it explicitly:

```bash
cargo test -p syringa-audio-editor --test resource_e2e -- --ignored --nocapture
```
