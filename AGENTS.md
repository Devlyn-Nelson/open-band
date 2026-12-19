# Agent Guide

## Start Here

- `src/main.rs`: minimal process entry point; delegates to `open_band::run()`.
- `src/lib.rs`: crate root, module declarations, and public application entry point.
- `src/app/mod.rs`: Bevy app construction, resource initialization, and system registration.
- `src/app/state.rs`: top-level Bevy application states.
- `src/model/mod.rs`: framework-independent chart, instrument, tuning, and percussion data.
- `src/audio/mod.rs`: pure pitch estimation and pitch-to-lane mapping; no device or Bevy lifecycle code.
- `src/audio/detector.rs`: stateful audio detectors and spectral analysis.
- `src/detector_export.rs`: feature-gated offline WAV detector event export; `src/bin/detector-export.rs` provides its developer CLI.
- `tools/annotation.html`: standalone local waveform and note annotation tool for developer WAV analysis.
- `tools/annotation-benchmark.js`: independent note-to-detector comparison; `node --test tools/annotation-benchmark.test.js` runs its focused tests.
- `src/input/mod.rs`: worker-owned event channel and CPAL/MIDI/recording input lifecycle.
- `src/input/take.rs`: isolated gameplay audio take writers, callback timing, and completeness metadata.
- `src/settings/mod.rs`: persisted settings, device configuration, and input slot models.
- `src/screens/setup/mod.rs`: device selection, calibration, tuner, and latency screens.
- `src/screens/navigation.rs`: instrument-driven navigation, latency tap routing, and shared mouse hover/click interaction for text menus.
- `src/screens/songs/mod.rs`: song menu, chart countdown/gameplay/review systems and chart-owned UI state.
- `src/screens/songs/binding.rs`: explicit pre-play chart-part/player input assignment.
- `src/screens/songs/tuning.rs`: physical open-string verification before the count-in.
- `src/screens/songs/highway.rs`: shared binding-driven highway geometry and lane construction.
- `src/screens/home.rs`: Home screen systems and components.
- `src/screens/live/mod.rs`: live-session rendering, event consumption, diagnostics, note motion, and scoring.
- `src/screens/editor/mod.rs`: in-app chart editor (chart browse/create/load, track list add/remove/rename/reorder, tuning/kit cycling, save).
- `src/screens/editor/sheet.rs`: graphical sheet staff, notation controls, and pointer-to-score interaction.
- `src/screens/editor/inspector.rs`: keyboard field menus for event notation and performance/guidance, transactional drafts, and scalar field input.
- `src/screens/editor/playback.rs`: editor preview transport, tempo/meter-aware metronome timing, and generated click audio assets.
- `src/screens/editor/bulk.rs`: shared sheet/tab range selection, transactional bulk pitch/string/fret/kit mapping, measure-snapped repeat-barline insertion, and the bulk-edit draft menu.
- `src/screens/editor/references.rs`: paged, timing-only other-track reference data and navigation shared by sheet/tab renderers.
- `src/notation/mod.rs`: framework-agnostic sheet-music layout (measures, ties, beaming, rest inference, clef selection); consumed by the chart editor's future sheet view and the future live gameplay notation overlay.
- `src/performance/mod.rs`: score-to-performance compiler and runtime event model (absolute-time string/fret, percussion-lane, and vocal targets with input rules and source-event references); gameplay plays this compiled model instead of the authored score.
- `charts/`: built-in chart data loaded at compile time.
- `tunings/`: named string tunings loaded at runtime for Input Setup and the chart editor (embedded fallback if missing).
- `kits/`: named percussion kits loaded at runtime for Input Setup and the chart editor (embedded fallback if missing).
- `tests/recordings/`: WAV fixtures used by detector tests and manual DSP playback.
- `recordings/`: WAV files produced by the in-app recorder.
- `README.md`: user-facing controls, device setup, chart format, and current limitations.

Read only the owning section first. The executable is intentionally split so chart changes do not require loading the input pipeline, and vice versa.

## Runtime Flow

```text
CPAL/MIDI callbacks -> instrument worker -> InstrumentEvent channel -> Bevy systems -> calibration/gameplay UI
chart JSON -> model/content data -> song countdown/gameplay/review systems
```

The worker performs detection off the Bevy thread. Bevy owns state transitions, rendering, scoring, and event consumption.

## Ownership Boundaries

- Chart schema and instrument data belong in `src/model/mod.rs`; screen resources and marker components stay with their owning screen.
- Top-level screen identifiers belong in `src/app/state.rs`.
- Home, Set Up, song, live, and editor systems belong in their respective files under `src/screens/`.
- Pitch estimation and pitch-to-lane mapping belong in `src/audio/mod.rs`; stateful detector implementations belong in `src/audio/detector.rs`.
- Input lifecycle resources and CPAL/MIDI setup belong in `src/input/mod.rs`.
- Device selection, input slot models, and persisted settings belong in `src/settings/mod.rs` and `src/screens/setup.rs`.
- Chart editing (document/track management) belongs in `src/screens/editor.rs`; it reads the shared chart model and settings libraries, but owns no gameplay or input-device state.
- Sheet-music layout logic belongs in `src/notation/mod.rs`, independent of any rendering framework or UI; it must not depend on screen modules so both editor and gameplay can consume it.
- Score-to-performance compilation and runtime event types belong in `src/performance/mod.rs`; it reads the chart model without mutating it and must not depend on screen, input, or Bevy code.
- Bevy systems should consume normalized `InstrumentEvent` values rather than reaching into audio callbacks.
- Keep constants local to the module that owns the behavior; avoid adding new global configuration without a user-facing need.

## Validation

- Fast regression check: `cargo test`
- Include ignored recording fixtures when tuning DSP: `cargo test supplied_bass_recordings_detect_expected_open_strings -- --ignored`
- Run the app manually with `cargo run` after changes to Bevy state wiring, device setup, or rendering.

## Change Discipline

1. Identify the owning module before editing.
2. Provide in line and function documentation for code.
3. Functions, Structures, and Enums create by non-human agents shall be marked with `AI_CODE` at the end of the header comments.
4. Code additions or modifications by non-human agents to areas that where not written by non-human agents shall be marked with `\/ AI_CODE \/` above and `/\ AI_CODE /\` bellow the code snippet.
5. Preserve the callback/worker/Bevy thread boundary.
6. Add or update a focused test for detector, mapping, chart parsing, or settings behavior.
7. Run the narrowest relevant command, then `cargo test` before handing off.
8. Update `README.md` when introducing new features or updating existing ones.
9. Update `AGENTS.md` when changing, removing or adding to the project structure.
