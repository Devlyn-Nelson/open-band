# 3D Song Gameplay Highways

Replace the song gameplay screen's 2D falling-note highways with perspective 3D
highways inspired by Rock Band and Clone Hero. Notes appear in the distance and
approach a fixed hit line, giving players a longer view of upcoming targets.
This plan expands the future 3D highway section of [gameplay-overlay.md](gameplay-overlay.md).

## 1. Separate gameplay from presentation

- [x] Keep the compiled performance, song clock, input matching, hit windows, and
  scoring independent of the renderer.
- [x] Refactor song gameplay in `src/screens/songs/mod.rs` so matching and scoring
  do not depend on 2D `Sprite` components or visibility. Targets outside the visible
  highway must remain scoreable.
- [x] Preserve runtime track and slot bindings, source references, required and
  optional targets, hit and miss feedback, and sustain behavior.

Gameplay targets retain their source references and matching state independently of
the current 2D presentation. Separate systems update note motion, colors, visibility,
and feedback; removing render components or hiding a target does not prevent scoring.

## 2. Build the 3D highway

- [x] Replace the 2D geometry in `src/screens/songs/highway.rs` with a perspective
  runway, lane dividers, receptors, and a fixed hit line. Keep lane positions and
  widths stable in highway coordinates.
- [ ] Derive each target's distance from its scheduled time and the shared song
  clock. Its head must reach the hit line exactly at its scheduled time, regardless
  of frame rate. Start with a tunable three-second lookahead and adjust through
  playtesting.
- [ ] Add a gameplay-only 3D camera and appropriate render ordering or layers while
  retaining the existing 2D HUD and vocal strips. Clean up the camera and scene when
  leaving gameplay without affecting other screens.
- [ ] Render sustain guidance along the highway, including tails that extend beyond
  the visible area, without changing sustain scoring.

## 3. Add extensible note shapes

- [ ] Select note shapes in the presentation layer using compiled runtime targets;
  do not couple chart data or scoring to meshes.
- [ ] Render **blocks** for string plucks and strums and standard drum hits such as
  toms. String blocks must show the existing fret number or note-name guidance.
- [ ] Render a visually distinct **cymbal** shape for cymbal and hi-hat hits.
- [ ] Render a full-width **bar** for lane-spanning percussion such as kick drums.
- [ ] Use percussion `symbol` and `lane_span` metadata for shape selection, with a
  deterministic generic shape for unrecognized symbols. Keep shape selection easy to
  extend with X and circle shapes later, without implementing those shapes now.
- [ ] Preserve guidance and distinguish required from optional targets without
  relying on color alone for cymbal versus block identification.

## 4. Preserve multiplayer and readability

- [ ] Build one highway per active bound non-vocal part, using the existing runtime
  lane counts, colors, labels, and player identities. Keep vocals in their existing
  separate presentation.
- [ ] Frame or tile highways for solo, mixed, and crowded lineups. Keep notes and
  labels inside their own play area and prevent them from obscuring the HUD or vocals.
- [ ] Preserve simultaneous notes, chords, sustain guidance, and input feedback.
  Ensure string labels are legible near the hit line and assess readability at
  distance.
- [ ] Handle window resizing and aspect ratios without changing note timing or lane
  identity. Reuse meshes and materials and restrict rendered targets to the visible
  time window without changing gameplay or scoring.

## 5. Validation

- [ ] Add focused tests for shape selection, lane placement, simultaneous notes,
  lane-spanning bar width, and hit-line timing before, at, and after the target time.
- [ ] Run the relevant gameplay tests and `cargo test`; verify existing input
  routing, scoring, sustains, optional targets, and vocals still work.
- [ ] Run the app and playtest solo strings, drums, mixed players, vocals, crowded
  lineups, and window resizing. Check visual clarity, frame rate, and timing against
  real input, then tune the camera and lookahead as needed.
