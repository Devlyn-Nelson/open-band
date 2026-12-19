## Score-to-Performance Compilation

### Known gameplay bug

- [ ] In the Iron Man chart, some notes in the third bar (the second bar with
  notes) appear in the wrong gameplay string lanes even though their authored
  string assignments display correctly in the editor. Reproduce against the
  authored chart and trace the score-to-runtime-to-highway mapping; the affected
  notes and cause have not yet been confirmed.

Depends on the score-centric Part A schema. This part creates a runtime-specific model;
gameplay systems do not read authored score JSON directly.

**Progress: All parts complete for prototype gameplay, including Part 7.** The compiler lives in `src/performance/mod.rs`;
the authored chart remains unchanged.

### 1. Runtime model — Complete

- [x] Add a `performance`/compiler module with runtime event types for absolute time,
  duration, target pitch/string/fret, percussion piece/lane, vocal target, input rule, and
  source score event ID.
- [x] Preserve source references so runtime hits and diagnostics can point back to score
  events.
- [x] Keep authored spelling, notation relationships, and score structure out of runtime
  events unless they affect compiled performance behavior.

### 2. Score expansion — Complete

- [x] Expand nested repeats and repeat counts, numbered endings, segno, coda, da capo, dal
  segno, fine, and rehearsal marks into a linear runtime timeline.
- [x] Detect malformed navigation, reject ambiguous navigation structures, and cap
  expansion work; surface errors through chart validation and refuse to compile a partial
  performance.
- [x] Resolve rests as gaps, retain simultaneous voices and chord groups, merge explicit
  and legacy tie chains, time tuplets, schedule grace notes, and expand vocal/Star Power
  phrase spans without changing the authored score.

The current navigation model accepts one D.C. or D.S. instruction per chart; unsupported
or ambiguous marker combinations are surfaced as validation warnings rather than guessed.

### 3. Tempo and expression compilation — Complete

- [x] Convert tempo text, accelerando, and ritardando ranges into the runtime tempo curve.
- [x] Add an optional performance tempo scale without modifying the authored score. A player can
  slow down or speed up the compiled runtime while preserving the score's written tempo
  markings and beat/tick positions.
- [x] Add an optional performance key transposition in semitones. The score keeps its original
  written key and spelling; the runtime compiler applies the selected interval to string
  and vocal pitches while preserving percussion kit mappings.
- [x] Keep score-level key signatures separate from runtime transposition so the editor displays
  the original sheet music while gameplay can present a player-friendly key.
- [x] Carry dynamics, articulations, and expressive ranges into runtime input/scoring hints only
  where gameplay needs them.
- [x] Keep the score's written tempo markings and dynamic markings available to the editor.

Runtime timing integrates constant-tempo steps and linear-BPM ramps; malformed or
conflicting tempo data is surfaced by chart validation and prevents compilation. String and
vocal pitches are transposed in the runtime model, with source-referenced warnings when a
target becomes unplayable. Percussion kit triggers are left unchanged because they identify
kit/device mappings rather than score pitches.

### 4. Instrument performance hints — Complete

- [x] Resolve embedded score tunings and kits into playable string/fret and percussion targets.
- [x] Apply optional `performance` hints for preferred string/fret, attack, transition, bend,
  roll, droll, lane, difficulty, and required/optional status.
- [x] Define deterministic defaults when hints are absent, based on pitch, tuning, kit, and
  instrument kind.

The runtime compiler honors preferred string/fret pairs and valid percussion lane overrides,
and preserves difficulty and required status on each runtime event. Unavailable string/fret
preferences and invalid lane overrides produce source-referenced warnings and fall back to
the deterministic tuning or kit mapping. Difficulty is retained for later event selection;
events default to required unless explicitly marked optional.

### 4.1. Chart-track to runtime-instrument binding

- [x] Add an explicit runtime binding step from each score track to an `InstrumentSlot`; gameplay
  must never guess a device solely from a track name.
- [x] Match candidates by instrument kind, optional explicit track role/ID, and compatible
  tuning or kit.
- [x] Report missing, ambiguous, or incompatible bindings before gameplay starts, including the
  expected score tuning/kit and the available runtime slots.
- [x] Allow the caller to supply a player-selected override when multiple compatible instruments
  are configured,
  while retaining the score's expected tuning/kit as the conversion target.
- [x] Keep physical device identity, detector profile, and input calibration in runtime settings;
  do not write them into the score chart.

The runtime binding report keeps the score's embedded tuning/kit separate from the selected
slot's runtime setup. String binding validates both tunings; individual pitch compatibility
and best-effort adaptation are reported by Part 4.2. Percussion matching requires the runtime
kit to contain the score pieces and roll targets used by the track. Ambiguous choices require
an explicit track-to-slot override, which still undergoes kind and configuration checks.
Optional track/slot IDs and roles are matching metadata; display names are never used as
identity.

### 4.2. Best-effort tuning conversion

- [x] Treat the score tuning as the intended instrument setup, not as a requirement that the
  player owns that exact tuning.
- [x] Compare the score tuning with the selected runtime tuning and calculate a compatibility
  report: playable notes, notes requiring alternate strings/frets, notes outside the target
  range, and notes requiring transposition.
- [x] For a song authored in a tuning such as five-string A0-D1-G1-C2-F2, provide a best-effort
  conversion to a standard tuning such as B0-E1-A1-D2-G2. Preserve the sounding pitch when
  the target tuning can play it; otherwise choose the nearest playable octave/pitch and
  report the deviation rather than silently changing it.
- [x] Prefer a deterministic optimization over ad hoc per-note guesses: minimize total pitch
  deviation first, then fret displacement, then unnecessary string changes. Preserve
  explicit performance string/fret hints when they remain playable.
- [x] Keep the original score pitches and tuning unchanged. Store conversion decisions only in
  the compiled runtime chart, with source-event references and a user-visible warning list.
- [x] Support a user-selected global transposition as a fallback when the target tuning cannot
  cover the score's range. Choose the smallest semitone shift that maximizes playable notes,
  then allow the player to accept or adjust it.
- [x] Make conversion policy configurable: exact-pitch preference, octave-preserving preference,
  or maximum-playability preference. The default should favor preserving sounding pitch.

The compiled report retains each authored pitch and source reference alongside the selected
runtime pitch/string/fret, exact-pitch coverage, conversion counts, and pitch deviations.
The default exact-pitch policy minimizes total semitone deviation, then fingering displacement;
the octave-preserving policy favors keeping the written octave. Maximum-playability recommends
and applies the smallest absolute global shift that maximizes exact-pitch coverage, unless the
caller supplies an explicit shift override or already selected a nonzero performance
transposition. The report exposes that recommendation so callers can accept it or recompile
with an adjusted shift. Remaining fingering ties are resolved by minimizing string changes
across the performed note sequence.

### 4.3. Optional tuning-change workflow

- [x] Add an optional pre-play tuning menu when the score tuning and selected runtime tuning are
  incompatible. Show the expected tuning, current runtime tuning, compatibility summary, and
  proposed transposition/conversion.
- [x] Let the player continue without changing physical tuning, accept the best-effort runtime
  conversion, or choose a compatible tuning preset when the instrument supports it.
- [x] Do not require this menu for compatible tunings; it should be an opt-in setup step rather
  than an interruption for every song.
- [x] Distinguish a real physical retuning from a software conversion. Open Band can recommend or
  record a tuning choice, but it must not assume the application can retune a physical string.
- [x] Add a later hardware integration point for automatic tuners or MIDI-controlled instruments
  without coupling the score format to a specific device.

The pre-play screen appears only when a bound string track has pitches outside the selected
runtime tuning's playable range or requires pitch changes. It summarizes score/runtime tuning,
playable and converted notes, and any recommended global shift. Players can keep the current
physical setup, accept a software transposition recommendation, or confirm that they manually
retuned before applying a matching named preset to Open Band's input configuration. Applying a
preset updates the software detector configuration; it does not control or retune an instrument.
The selected action is used to compile and retain a runtime performance with the chosen
conversion in the chart session; the authored chart remains unchanged.
Compatible tunings skip the screen. The explicit manual-retune confirmation is the integration
seam for future automatic tuners or MIDI-controlled instruments; device control remains outside
the chart format.

Focused tests cover compatible-tuning bypass, incompatible conversion/preset choices, applying a
selected transposition to the runtime performance, and the absence of physical-retuning choices
for the debug keyboard.

### 5. Gameplay feature integration — Complete

- [x] Notes and rests: emit playable targets only for notes; preserve rests as intentional
  gaps in the runtime timeline.
- [x] Tuplets and voices: compile exact event times per voice without flattening written
  rhythm incorrectly.
- [x] Chords: emit grouped simultaneous runtime targets with one source group ID.
- [x] Ties and slurs: sustain or connect runtime targets according to score relationships;
  do not treat a slur as a gameplay attack by itself.
- [x] Dynamics and articulations: map only the markings that affect teaching or scoring,
  while preserving all written markings for notation.
- [x] Strings: convert written pitches plus optional performance hints into string/fret
  targets, then apply pluck, tap, hammer-on, pull-off, slide, bend, and trill guidance.
- [x] Percussion: convert named kit pieces into lanes and apply `roll`, `droll`, grace-note,
  sticking, and cymbal/hi-hat hints when those schema features are available.
- [x] Voice: convert lyric phrase notes, syllable boundaries, melismas, and vocal targets
  into runtime singing prompts.
- [x] Score navigation: expand repeats and endings before hit windows are calculated so
  gameplay timing follows the performed order rather than the unexpanded score order.

Chart gameplay now creates string, percussion, and vocal visuals from the compiled runtime
performance, routes each target through its explicit runtime slot binding, and matches
detected string/voice pitch or the configured percussion MIDI trigger within the gameplay
timing window. Required targets contribute to scoring; optional targets remain playable
without affecting required-hit totals. Rests remain gaps, ties remain sustained events, and
slurred targets can be matched through a continuing pitch event rather than requiring a new
attack. Runtime hints and lyric syllable/melisma/breath metadata are shown as player guidance.
Dynamic multi-part highways are implemented in Part 7.

### 6. Tests

- [x] Test repeat and ending expansion, navigation errors, tempo curves, tuplets, voices, rests,
  chord timing, score-to-runtime source references, and hint fallback behavior.
- [x] Test key transposition and tempo scaling without mutating the authored score.
- [x] Test preferred-string/fret resolution, kit-lane overrides and fallbacks, and
  difficulty/required defaults.
- [x] Test score-track/runtime-slot binding for compatible, ambiguous, missing, and incompatible
  instruments.
- [x] Test tuning conversion with A0-D1-G1-C2-F2 to B0-E1-A1-D2-G2, including exact playable
  notes, octave fallback, pitch-deviation reporting, global transposition, and preservation
  of source-event references, deterministic fingering optimization, and explicit hint
  preservation.
- [x] Test tuning-menu decisions separately from conversion so choosing a runtime preset does not
  alter the score's embedded tuning.
- [x] Test runtime gameplay target counts and slot routing across strings, percussion, and
  voice, including configured MIDI kit triggers; test slur continuation and vocal phrase
  syllable metadata.

### 7. Dynamic instrument highway model — Complete

- [x] Build the gameplay presentation from the compiled runtime instrument bindings rather than
  hardcoding one string highway plus a side-mounted drum strip.
- [x] Create one highway model per active non-vocal instrument track or runtime player part.
  The number of highways is dynamic and must support one instrument, multiple string parts,
  multiple percussion parts, and mixed string/percussion sessions.
- [x] Give every highway the same construction pipeline: runtime targets determine lane count,
  lane semantics, colors, labels, hit line, note shapes, sustain treatment, input feedback,
  and source-track identity. Instrument-specific differences should be data supplied to the
  shared builder, not separate layout implementations.
- [x] Derive the required lane count from the bound runtime part. Examples include one lane per
  playable string, kit lanes plus lane-spanning kick pieces, and future controller-specific
  lane layouts. Do not assume five string lanes or four drum lanes globally.
- [x] Define a layout policy for multiple highways: available screen width, minimum lane width,
  stacking or tiling, focus/player emphasis, and a readable fallback when too many parts are
  active. Preserve stable lane geometry so notes and labels never resize during play.
- [x] Keep highway identity linked to the runtime binding and source score track so feedback can
  identify the instrument, tuning/kit conversion, and originating chart event.
- [x] Add runtime tests for one, many, mixed, and zero active instrument bindings, including lane
  counts that differ from the default guitar/bass/drum layouts.

The prototype supports three active string parts, one active drum part, and two active vocal
parts. Multi-part songs open a Players menu for explicit slot assignments, with `Not playing`
available for any unwanted part. Only selected parts require bindings; at least one must be
selected. Incompatible, duplicate, or unsupported active assignments block play. Inactive
tracks are excluded from runtime targets, highways, vocal strips, tuning checks, and scoring.
Original score track indices and source references remain intact, and player limits apply
only to the active lineup. Assignments remain in effect through tuning conversion and physical
preset confirmation. Freak On A Leash can therefore be played with only its Bass part selected.

Every bound physical string instrument then passes an open-string check in its configured
runtime tuning: each string must stay within 15 cents for 0.6 seconds, with fresh detector
events from the correct input. Debug keyboard parts are explicitly exempt. Only after all
strings pass does the five-second count-in start. This verifies physical tuning separately
from software pitch conversion and does not attempt to retune hardware.

Strings and drums use one shared lane builder with colored receptors and downward-scrolling
targets. String targets always include fret numbers; kit-spanning pieces use full-width bars.
Lane widths are proportional to each part's runtime string/kit count; a 36-pixel target
minimum selects a two-row fallback for crowded lineups. Geometry is fixed at song entry.
Targets are clipped to their part's play area. Vocalists receive separate horizontal pitch,
duration, and lyric strips above the instrument highways. Runtime source references remain
in the retained performance, and each highway is identified by source track and bound slot.

Tests exercise empty/solo/crowded geometry, runtime lane counts, full six-player scene
construction and motion, input routing, invalid active rosters, stable physical tuning evidence,
and the actual Freak On A Leash bass-only scene with inactive tracks excluded from scoring.
Physical-device accuracy and the visual feel remain manual hardware playtesting concerns;
this completes the prototype, not a production-ready scoring or presentation system.