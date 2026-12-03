# Waterfall debug screen — plan

Adds a new Waterfall diagnostic page to the Settings menu. It is separate from Live
Session (`AppState::Gameplay`, `src/screens/live/`) and does not replace or remove that
screen. The page uses three vertical columns, with one instrument slot at a time:

## Implementation status
- [x] Phase 1 — Diagnostic data model
- [x] Phase 2 — Worker plumbing
- [x] Phase 3 — Waterfall screen
- [ ] Phase 4 — Live Session and shared UI integration
- [ ] Phase 5 — Tests and documentation
- [ ] Phase 6 — Raw-input views and detector bypass controls

Phases 1–3 are implemented. Phase 1 added the spectrum/snapshot frame model and FFT
helpers, Phase 2 added the bounded worker-to-Bevy diagnostic channel, and Phase 3 added
the Settings-page Waterfall UI. Validation currently passes `cargo test` with 184 tests
passing, 0 failing, and 2 ignored; focused Waterfall bookkeeping and initial app startup
have also been verified.

Subsequent display improvements are complete: historical rows retain their original
noise-floor reference, and a **Noise floor** button switches the entire history
to a fixed -60 to 0 dB magnitude scale. The button now also disables the detectors'
adaptive noise-floor tracking through a shared worker flag, leaving only the fixed
minimum thresholds active while OFF; the choice persists across screen visits and
worker restarts for the lifetime of the app. The latest full regression run passed
190 tests with 0 failures and 2 ignored; toggle/rendering behavior is
regression-tested and application
startup was checked, but interactive Waterfall validation remains outstanding.
Editor activation handlers are now attached only to their own buttons; the Waterfall
toggle regression also runs with editor controls present but no editor document, covering
the cross-screen missing-resource crash.

| Left (≈25%)              | Center (≈50%)                          | Right (≈25%)                       |
|--------------------------|----------------------------------------|------------------------------------|
| Raw detector internals   | Waterfall: log-pitch (x) × time (y),   | Detector output: active notes,     |
| (level, noise floor, YIN | newest row on top, open-string/note    | sustain duration, recent start/end |
| confidence, per-string   | name labels along the x-axis           | event log                          |
| energy ratios, …)        |                                        |                                    |

## Decisions (confirmed)
- Live Session remains on the Home menu and keeps `AppState::Gameplay`.
- The Waterfall opens from Settings as a new `[5] WATERFALL` option.
- Waterfall navigation uses `Left`/`Right` to cycle slots and `Esc` to return to Settings.
- The existing `[6] BACK` option remains in the Settings menu.
- The Waterfall page should reuse the Settings menu's existing navigation and mouse-hover
  conventions where practical, including keyboard number shortcuts and the shared menu styling.
- Log/semitone pitch axis (~30–1400 Hz), labeled with note names + the slot's open strings.
- Worker computes diagnostics only while the Waterfall is open (shared `AtomicBool`).

## The core problem: data access
Bevy currently only sees `InstrumentEvent` (detector *output*). The waterfall and left
panel need the spectrum and detector *internals*, which exist only on the worker thread
inside `AudioDetector` (`src/audio/detector.rs`). So the worker must publish a second,
diagnostic stream. Keep the callback → worker → Bevy boundary: DSP stays on the worker.

## Phase 1 — Diagnostic data model (`src/audio/`)
- `src/audio/mod.rs`: add framework-independent types:
  - `SpectrumFrame { slot, sample_rate, bins: Vec<f32> }` — magnitudes resampled onto a
    fixed log-pitch grid (e.g. 1/3-semitone bins from 30 Hz to 1400 Hz ≈ 200 bins).
  - `DetectorSnapshot` enum per detector kind:
    - `Mono { level, average, noise_floor, yin_pitch_hz, yin_confidence, pending_pitch_hz, pending_count, active_pitch_hz }`
    - `Poly { level, noise_floor, peak_threshold, peaks: Vec<(hz, strength)>, tracks: Vec<(hz, strength, missed_windows)> }`
    - `Bass { mono: Mono…, level, per_string: Vec<(target_hz, energy, baseline, ratio)>, active_lane, pending_lane, pending_count }`
  - `DiagnosticFrame { slot, spectrum: SpectrumFrame, snapshot: DetectorSnapshot }`.
  - Pure helper `log_pitch_bins(magnitudes, sample_rate, fft_size) -> Vec<f32>` + `bin_to_hz` / `hz_to_bin`.
- `src/audio/detector.rs`:
  - Factor the windowed-FFT part of `spectral_peaks` into `magnitude_spectrum(window, sample_rate)`
    so the waterfall and polyphonic detector share one FFT implementation.
  - Have each detector record its last-window internals (cheap field copies) and expose
    `AudioDetector::diagnostics(&self) -> Option<DiagnosticFrame>` for the most recent 4096-sample
    window (all detectors already hop 2048 samples, so one frame per hop ≈ 21 fps @ 44.1 kHz).
  - Spectrum is computed only when requested (flag below), not on every hop.

## Phase 2 — Worker plumbing (`src/input/mod.rs`)
- Add to `InstrumentStream`: `diagnostics: Mutex<Receiver<DiagnosticFrame>>`,
  `diagnostics_enabled: Arc<AtomicBool>`; pass the sender + flag into `spawn_instrument_thread`.
- Use a bounded `sync_channel` + `try_send` for diagnostics so a slow/absent consumer
  never blocks or grows memory; dropping frames is acceptable.
- In the worker loop and `run_recording_input`: after `send_detected_events`, if the flag is
  set, push `detector.diagnostics()`. MIDI slots produce no spectrum (right column still
  shows their events).
- Recreate the channel/flag wherever the worker is restarted (Input Setup commit path in
  `src/screens/settings/mod.rs`).

## Phase 3 — Waterfall screen (`src/screens/waterfall/mod.rs`, new)
- Add `AppState::Waterfall` to `src/app/state.rs`.
- Add `[5] WATERFALL` to the Settings menu in `src/screens/home.rs`.
- Add `AppState::Waterfall` to `setup_destination()`; add registration for the page in
  `src/app/mod.rs`.
- Back from the page returns to `AppState::Settings`, not Home.
- Settings menu `Back` and mouse navigation continue to resolve to Home.
- Resources (screen-owned):
  - `WaterfallView { slot: usize, history: VecDeque<WaterfallRow> (≈ 10 s of rows), last_snapshot, active_notes: HashMap<note key, ActiveNote{pitch_hz, started, duration, strength}>, event_log: VecDeque<String>, noise_floor_enabled: bool }`.
    Each `WaterfallRow` stores spectrum bins and the noise floor captured with that row.
  - `WaterfallImage(Handle<Image>)` — a `width = bin count`, `height = history rows` RGBA texture.
- Systems:
  - `setup_waterfall` (OnEnter): spawn a root `Node` row with three column `Node`s: left `Text`,
    center `ImageNode` (+ an absolute-positioned x-axis label row), right `Text`. Set
    `diagnostics_enabled = true`; drain stale frames.
  - `waterfall_input`: `NavigationMessage::Left/Right` cycle through configured slots
    (clearing history), `Back` → Settings.
  - `receive_waterfall_data`: drain `InstrumentEvent`s (update active notes / sustain /
    end + event log; filter by selected slot) and `DiagnosticFrame`s (push rows, keep latest snapshot).
  - `paint_waterfall`: write history into the image, newest row at the top; map magnitude
    → color with a dB scale relative to each row's original noise floor (dark blue → yellow
    → white), or a fixed reference when **Noise floor** is OFF.
    Rewrite when new rows arrive, history clears, or the display toggle changes.
  - `waterfall_text_display`: render left (snapshot) and right (active notes + sustain + recent log).
  - `cleanup_waterfall` (OnExit): despawn, `diagnostics_enabled = false`, drop resources.
- Axis labels: note names at each C plus the slot's open strings (via `slot.open_frequencies()`),
  highlighted with `lane_color`.
- Navigation: add `AppState::Waterfall` to `system_note_to_navigation`'s allowed states **only if**
  instrument navigation is wanted here. Caution: that system drains the shared event channel, which
  would compete with `receive_waterfall_data` — recommended to leave Waterfall out of that list.

## Phase 4 — Live Session and shared UI integration
- Keep `src/screens/live/`, `Score`, `DebugInputData`, `FallingNote`, F3 debug window,
  and `A S D F G` keyboard lanes intact until separately redesigned or removed.
- Live Session continues to be registered under `AppState::Gameplay` and remains reachable
  from the Home menu.
- Move `lane_color` / `instrument_color` to a shared place (e.g. `src/screens/mod.rs` or a
  small `src/screens/palette.rs`) only if both the Tuner, Songs, and Waterfall benefit from
  reuse; do not otherwise alter Live Session behavior.
- `bass_debug_details` logic (string / note name breakdown) should be reused or factored
  into a shared helper, then presented in the waterfall left panel.
- Keep the Settings menu screen count synchronized:
  - Add the Waterfall option before Back.
  - Use six menu entries total: Input Setup, Tuner, Latency Calibration, Recording,
    Waterfall, and Back.
  - Update keyboard slots, modulo navigation, mouse hit regions, and selection rendering.

## Phase 5 — Tests, docs
- Unit tests (`src/tests.rs`):
  - log-pitch binning: a pure 110 Hz sine lands its peak in the A2 bin; bins are monotonic in Hz.
  - `magnitude_spectrum` refactor keeps `polyphonic_detector_tracks_chord_duration` passing.
  - `AudioDetector::diagnostics()` returns the right snapshot variant per profile, and a
    per-string `Bass` snapshot shows the plucked string with the highest ratio.
  - Active-note bookkeeping (Start → Sustain → End) as a pure function.
- `README.md`: document the Waterfall in the Settings menu and retain the existing Live
  Session/F3/A-S-D-F-G documentation. Add the Waterfall controls and panel descriptions.
- `AGENTS.md`: add `src/screens/waterfall/mod.rs` alongside `src/screens/live/mod.rs` and
  note the diagnostic channel in the Runtime Flow diagram.
- Validate: `cargo test`, then `cargo run` and check with a live instrument and with
  `BAND_HERO_RECORDING=tests/recordings/<file>.wav`.

## Phase 6 — Raw-input views and detector bypass controls (planned)

The existing spectrum is captured before note gating, but still uses a windowed FFT
and log-pitch resampling. The Waterfall **Noise floor** button now bypasses the
detectors' adaptive noise-floor tracking (holding it at zero), but minimum-level/peak
thresholds, pitch-confidence rejection, and onset debouncing remain active, and raw
waveform samples are still not exposed.

- [ ] **Raw waveform view:** show pre-detector audio samples, with signal level and
  clipping indicators, to inspect hum, distortion, and input amplitude without pitch
  estimation or log-frequency resampling. Publish bounded, downsampled display data
  from the worker; do not move audio processing into Bevy or the device callback.
- [ ] **Detector amplitude-gate bypass:** adaptive noise-floor bypass is implemented via
  the Waterfall **Noise floor** button and a shared worker flag; a separate bypass for
  minimum-level/peak thresholds remains open. Expose which gates apply to
  each profile so quiet-signal tests do not leave an undocumented threshold active.
- [ ] **Pitch-confidence bypass:** expose otherwise rejected pitch estimates alongside
  their confidence, with an explicit option to bypass confidence rejection for diagnostic
  note output. Label untrusted estimates clearly; this is separate from amplitude gating.
- [ ] **Onset/debounce bypass:** inspect candidate detections before onset requirements,
  repeat-event cooldowns, and multi-window pitch-change confirmation. Preserve normal
  Start/Sustain/End semantics or show candidates in a separate diagnostic stream rather
  than emitting malformed events.

### Safety, lifecycle, and validation
- Keep future bypass controls clearly distinguished from the noise-floor toggle. Clearly
  distinguish raw samples, spectrum magnitudes, candidate estimates, and accepted notes.
- Bypass controls are temporary, selected-slot, Waterfall-only settings, not persisted
  configuration. Show active bypasses prominently; restore normal detection on screen exit
  and worker restart, and restore the old slot before switching to another.
- Apply detector changes on the worker through explicit shared controls/commands, retaining
  the callback → worker → Bevy boundary. Reset affected tracking state when changing modes
  so notes do not remain stuck or leak into gameplay.
- Add focused tests for each gate independently, combined bypasses, and restoration after
  leaving Waterfall, switching slots, or restarting the worker. Verify bounded waveform
  delivery and that ordinary gameplay/detection remains unchanged with bypasses disabled.
- Document controls and limitations in `README.md`; run `cargo test` and manually validate
  with a live input and a known recording.

## Risks / open points
- FFT resolution: a 4096-sample window at 44.1 kHz gives ~10.8 Hz bins; below ~100 Hz
  that is wider than a semitone, so low bass rows will look smeared even with 4× zero-padding.
  Acceptable for diagnostics; a longer window could be offered later.
- Image updates: upload cost for a ~200×200 RGBA texture at ~21 fps is negligible.
- Bevy 0.20 RC API for `ImageNode`/`Image` asset mutation should be checked against the
  version in `Cargo.toml` while implementing.
