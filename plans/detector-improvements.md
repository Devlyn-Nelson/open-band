## Detector improvements

### Goal and principles

Make note detection reliable enough for gameplay with bass, guitar, voice, and
percussion. Start calibration and evaluation with bass because it is available for
testing, not because the other instruments are out of scope.

- Each instrument has its own input. Select or configure detection for the input
  and instrument: for example, voice does not need polyphonic detection.
- Keep detection independent of the chart by default. Consider chart-aware
  assistance only if independent detection cannot reach the desired results.
  The expected note must never count as evidence that the player performed it.
- Separate detector sensitivity and confidence from gameplay judgment. Make
  accuracy and judgment thresholds configurable so an easy mode can be forgiving
  and MIDI instruments can use stricter judgment when appropriate.
- Support MIDI guitar and bass as well as audio instruments and existing MIDI
  percussion. MIDI avoids audio pitch estimation, but still requires correct
  timing, note lifecycle, and expressive-message handling.
- Preserve the callback/worker/Bevy boundary: callbacks enqueue input, the worker
  performs detection, and Bevy handles gameplay and presentation.

### Current baseline

- The string detector includes a YIN-style monophonic path and an open-string
  energy tracker. The polyphonic profile tracks FFT peaks, which can mistake
  harmonics for notes.
- A 4,096-sample analysis window takes about 93 ms at 44.1 kHz; pitch-change
  confirmation and event gating can add delay.
- Gameplay currently judges string notes using event-consumption time and a
  90-cent pitch tolerance, almost a semitone.
- Existing bass recording tests expose false positives and are currently ignored.
- The standalone recorder mixes armed audio inputs into a single mono WAV and
  cannot record MIDI; it does not provide isolated gameplay takes.

### Approaches to evaluate

| Approach | Advantages | Limitations |
| --- | --- | --- |
| Improved YIN and separate attack detection | Builds on existing code; inexpensive and interpretable | Monophonic; low notes and overlapping strings are difficult |
| Harmonic spectral analysis | Uses evidence from multiple harmonics and may support chords | Harmonics overlap; distortion and ringing can create false notes |
| Chart-aware assistance | Can focus analysis on likely candidates | Can bias judgment toward a note not played; use only if needed |
| Machine-learning model | May improve difficult timbres or chords | Licensing, deployment, latency, CPU use, and generalization require evaluation |
| Per-string pickup or MIDI instrument | Provides more direct note or string information | Requires special hardware and cannot replace ordinary audio input |

First benchmark an improved monophonic pitch and attack pipeline, with harmonic
analysis as additional evidence. Compare other approaches against labeled
recordings rather than choosing an algorithm based on assumptions about another
game's implementation.

### 1. Gameplay recording and annotation

The first milestone is an end-to-end workflow for playing a song in game,
recording the performance, and manually annotating it while viewing its waveform.

An initial offline developer tool can annotate WAVs and overlay exported detector
events. Opt-in gameplay capture now saves bound audio slots separately and reports
known loss, but its callback-based timing is approximate and MIDI is not captured.
Verified alignment, chart references, and a complete in-game workflow remain outstanding.
The annotation tool also provides an initial configurable note-onset comparison;
held-out labeled recordings and the broader benchmark measurements remain outstanding.

- [ ] Let the player opt in to recording before a song. Record selected audio
  inputs separately instead of mixing them, and preserve timestamped MIDI events
  for selected MIDI inputs.
- [ ] Save enough metadata to associate a take with the chart, bound input slots,
  instrument configuration, sample rates, and gameplay timeline. Preserve timing
  alignment and report dropped or incomplete data rather than silently presenting
  an unreliable take.
- [ ] Keep recordings local and separate from the authored chart. Preserve the
  existing standalone recorder and its behavior.
- [ ] Add a developer-only annotation menu behind a build feature. Open a take and
  display its raw waveform with zoom, scrolling, and playback.
- [ ] Allow manual marking and editing of note onsets and pitches, with optional
  note endings and uncertain regions. Support the relevant event labels for the
  selected instrument or MIDI input.
- [ ] Offer the chart as an optional timing reference, not as ground-truth labels.
  Store annotations separately from both the original take and chart, and allow
  them to be saved and reopened.
- [ ] Verify the complete workflow with an in-game performance: record, reopen,
  annotate, save, reopen again, and check alignment against the captured input.

### 2. Benchmark and improve detection

An initial annotated Iron Man bass take exposed duplicate fallback-to-mono starts
and octave-low estimates. A short same-pitch handoff now preserves one note
lifecycle. On this single tuning take, with a 0-200 ms window and 50-cent pitch
tolerance, starts fell from 30 to 25 while matches remained 9 of 15; provisional
precision rose from 30% to 36% and recall stayed at 60%. This is not a held-out
evaluation. Octave errors, late detections, and repeated-note behavior remain
open, and a short same-pitch retrigger could still be mistaken for a handoff.
Rejected unconfident onsets no longer start the mono detector's debounce timer.
The per-string mono path also requires two consistent initial pitch windows;
this rejects a transient false start in an existing G-first bass recording, at
the cost of one analysis hop (about 43 ms at 48 kHz). On the same Iron Man take,
the 200 ms comparison improved from 9 matches and 25 starts to 12 matches and 19
starts; at 250 ms, matches decreased from 13 to 12. Seven unmatched starts still
remain, including low fallback pitches. The broader ignored bass fixture check
still reports its seven existing failing recordings. These results are not
held-out evaluation and short/repeated notes and other instruments need testing.
The open-string fallback now requires its fundamental-frequency energy to be at
least 10% of its summed harmonic energy. On the same take, starts fell from 19
to 18 with the same 12 matches in the 200 ms comparison. The ignored recording
check continues to report the same seven failing fixtures. This can miss notes
with very weak fundamentals; validate on held-out instruments and recordings.

- [ ] Use annotated takes and existing recordings to measure note precision and
  recall, false notes during silence and ringing, pitch and octave errors,
  repeated-note misses, attack timing error, and detection latency.
- [ ] Include quiet and noisy playing, different frets, repeated notes, ringing
  strings, wrong notes, and varying tempos. Add guitar, voice, percussion, and
  different players and interfaces as recordings become available.
- [ ] Keep complete performances and instruments out of tuning data for held-out
  evaluation. Add a small dependable regression set to normal tests and retain
  broader recordings as a benchmark.
- [ ] Improve bass and guitar attack detection independently of pitch tracking,
  including repeated plucks at the same pitch. Evaluate harmonic evidence,
  confidence, and confirmation delays against the benchmark.
- [ ] Tune instrument-specific paths without regressing voice, percussion, or
  existing input behavior. Expose uncertain detections rather than inventing notes.

An initial, provisional clean single-note bass goal is at least 95% recall and
98% precision on held-out takes. Measure attack error and end-to-end latency
separately; establish their targets after measuring the baseline. These figures
are evaluation goals, not claims about current performance.

### 3. Gameplay judgment and MIDI

- [ ] Carry input-relative attack timestamps through the event pipeline, align
  them with gameplay time, and apply measured calibration. Distinguish detector
  delay from the player's timing.
- [ ] Make pitch and timing tolerances configurable independently of detector
  thresholds. Define easy and stricter judgment without treating an uncertain
  detection as a confirmed wrong performance.
- [ ] Test adjacent wrong pitches, early and late notes, repeated notes, and
  uncertainty independently.
- [ ] Extend MIDI input selection and handling to guitar and bass. Handle
  note-on/off and relevant expressive messages, and retain existing percussion
  mappings. Allow MIDI-specific judgment settings.

### 4. Polyphony and difficult passages

- [ ] Evaluate harmonic-aware tracking on labeled chords and overlapping notes,
  including missing chord tones, extra notes, distortion, and sympathetic ringing.
- [ ] Do not claim a physical string or fret based solely on a pitch that can be
  played in more than one position.
- [ ] Revisit chart-aware assistance only if chart-independent detection falls
  short of agreed goals. Compare against held-out correct and incorrect playing,
  and require evidence of the played note before accepting a hit.
- [ ] Validate complete passages on real hardware at varied tempos and use the
  resulting recordings to guide further improvements.
