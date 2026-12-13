//! Score-to-performance runtime model (plans/gameplay.md, Part 1).
//!
//! Gameplay plays a compiled, runtime-specific timeline instead of reading the authored
//! score directly. This module owns the runtime event types — absolute time in seconds,
//! duration, string/fret targets, percussion piece/lane targets, vocal targets, and input
//! rules — plus the compiler that turns a saved `Chart` into them. Every runtime event
//! carries a `SourceRef` back to the authored score event so hits and diagnostics can
//! point at the score. Authored spelling, stems, beaming, voices/staves, and other
//! notation-only data intentionally never reach the runtime events.
//!
//! Score navigation is expanded into a linear sequence of source spans before events
//! are timed. Bound string tracks can then be adapted to runtime tunings with
//! source-referenced compatibility reports.

// Consumed only by its own tests until gameplay systems adopt the compiled
// performance in later plan steps (plans/gameplay.md §5-§7).
#![allow(dead_code)]

use crate::model::{
    Articulation, BendSpec, Chart, ChartEvent, ChartTrack, DynamicLevel, EventRelation, GraceKind,
    HarmonicKind, HiHatState, InstrumentKind, Kit, NoteAttack, NoteContent, NoteDynamics,
    NoteTransition, PercussionGrace, PercussionTechnique, PerformanceDifficulty, PitchMotion,
    ScoreExpression, ScoreMarker, Sticking, SyllableKind, Tuning, VibratoKind, VocalPhrase,
    best_string_fret, midi_note_name, midi_to_frequency, resolve_string_fret,
    resolved_duration_ticks, tie_content_matches,
};
use crate::settings::InstrumentSlot;

/// Where in the authored score a compiled runtime event came from.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceLocation {
    /// `chart.tracks[track_index].notes[note_index]`.
    TrackNote { note_index: usize },
    /// `chart.tracks[track_index].phrases[phrase_index].notes[note_index]`.
    PhraseNote {
        phrase_index: usize,
        note_index: usize,
    },
    /// `chart.tracks[track_index].lyric_verses[verse_index].phrases[phrase_index].notes[note_index]`.
    VersePhraseNote {
        verse_index: usize,
        phrase_index: usize,
        note_index: usize,
    },
}

/// Reference from a runtime event (or a compile warning) back to the authored score
/// event it was compiled from, so gameplay hits and diagnostics can identify the
/// originating chart event.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SourceRef {
    pub(crate) track_index: usize,
    pub(crate) location: SourceLocation,
    /// The authored stable event ID, when the score event has one.
    pub(crate) event_id: Option<String>,
}

/// A playable string/fret target resolved from a written pitch, the track tuning, capo,
/// and any `preferred_string` performance hint.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StringTarget {
    pub(crate) midi: u8,
    pub(crate) note_name: String,
    pub(crate) frequency_hz: f32,
    /// Zero-based string index, low string first (matching `Tuning::strings` order).
    pub(crate) string: usize,
    pub(crate) fret: u8,
}

/// A percussion target resolved from a named kit piece to its highway lane data.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PercussionTarget {
    pub(crate) piece: String,
    pub(crate) lane: Option<usize>,
    /// Lane-spanning color name for pieces such as kick that cover every lane.
    pub(crate) lane_span: Option<String>,
    pub(crate) symbol: Option<String>,
}

/// A sung pitch target, optionally carrying the lyric text of its owning phrase.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VocalTarget {
    pub(crate) midi: u8,
    pub(crate) frequency_hz: f32,
    pub(crate) lyric: Option<String>,
    pub(crate) syllable: Option<SyllableKind>,
    pub(crate) melisma: bool,
    pub(crate) hyphen_after: bool,
    pub(crate) breath_after: bool,
}

/// What the player must produce for one runtime event.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RuntimeTarget {
    Strings(StringTarget),
    Percussion(PercussionTarget),
    Voice(VocalTarget),
}

/// How the target must be played, compiled from performance hints with deterministic
/// defaults when hints are absent. Only hints that affect gameplay input or scoring are
/// carried; purely notational data stays in the score model.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RuntimeInputRule {
    Strings {
        attack: NoteAttack,
        transition: Option<NoteTransition>,
        bend: Option<BendSpec>,
        motion: Option<PitchMotion>,
        harmonic: Option<HarmonicKind>,
        palm_mute: bool,
        vibrato: Option<VibratoKind>,
    },
    Percussion {
        dynamics: NoteDynamics,
        /// Kit piece name of a single-stroke roll target, when the event is a roll.
        roll: Option<String>,
        /// Kit piece name of a double-stroke roll target, when the event is a roll.
        droll: Option<String>,
        grace: Option<PercussionGrace>,
        technique: Option<PercussionTechnique>,
        sticking: Option<Sticking>,
        hi_hat: Option<HiHatState>,
    },
    /// Match the sung pitch against the vocal target for the event's duration.
    Voice,
}

/// One compiled playable target on the runtime timeline. Rests compile to gaps, not
/// events, and tie chains compile to a single sustained event at the chain start.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuntimeEvent {
    /// Absolute start time in seconds from the beginning of the performance.
    pub(crate) start_seconds: f32,
    /// Sustain length in seconds, including the full tie chain begun by this event.
    pub(crate) duration_seconds: f32,
    pub(crate) target: RuntimeTarget,
    pub(crate) rule: RuntimeInputRule,
    /// Grace-note kind when this target is performed as a grace note.
    pub(crate) grace: Option<GraceKind>,
    /// Written dynamic and articulations retained when gameplay/scoring needs them.
    pub(crate) dynamic: Option<DynamicLevel>,
    pub(crate) articulations: Vec<Articulation>,
    /// Linear expressive level at the event onset, when inside a dynamic expression.
    pub(crate) expressive_level: Option<f32>,
    /// Optional chart difficulty for downstream event selection.
    pub(crate) difficulty: Option<PerformanceDifficulty>,
    /// Whether this event is mandatory for scoring; defaults to true.
    pub(crate) required: bool,
    /// Authored chord group ID shared by simultaneous targets compiled from one chord.
    pub(crate) chord: Option<String>,
    /// True when this target continues a slur from an earlier runtime event.
    pub(crate) slurred_from_previous: bool,
    pub(crate) source: SourceRef,
}

/// The compiled runtime timeline for one score track, ordered by start time.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct RuntimeTrack {
    /// Index of the originating track in `chart.tracks`.
    pub(crate) track_index: usize,
    pub(crate) name: String,
    pub(crate) kind: InstrumentKind,
    pub(crate) events: Vec<RuntimeEvent>,
}

/// An explicit association between a score track and one configured input slot.
///
/// The score's tuning/kit remains the interpretation target; runtime configuration is
/// retained separately so later conversion can report or adapt differences.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct RuntimeTrackBinding {
    pub(crate) track_index: usize,
    pub(crate) slot_index: usize,
    pub(crate) overridden: bool,
    pub(crate) score_tuning: Option<Tuning>,
    pub(crate) runtime_tuning: Option<Tuning>,
    pub(crate) score_kit: Option<Kit>,
    pub(crate) runtime_kit: Option<Kit>,
}

/// Why an automatic or explicitly requested runtime binding could not be made.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuntimeBindingIssueKind {
    Missing,
    Ambiguous,
    Incompatible,
    InvalidOverride,
}

/// A pre-play binding problem with candidate slots and user-readable diagnostics.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct RuntimeBindingIssue {
    pub(crate) track_index: usize,
    pub(crate) kind: RuntimeBindingIssueKind,
    pub(crate) message: String,
    pub(crate) candidate_slot_indices: Vec<usize>,
}

/// Player-selected slot for a score track, keyed by its current chart index.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TrackBindingOverride {
    pub(crate) track_index: usize,
    pub(crate) slot_index: usize,
}

/// Results for every score track; gameplay may start only when this report is ready.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct RuntimeBindingReport {
    pub(crate) track_count: usize,
    pub(crate) bindings: Vec<RuntimeTrackBinding>,
    pub(crate) issues: Vec<RuntimeBindingIssue>,
}

impl RuntimeBindingReport {
    /// True only when each score track has exactly one compatible input slot.
    ///
    /// AI_CODE
    pub(crate) fn is_ready(&self) -> bool {
        self.issues.is_empty() && self.bindings.len() == self.track_count
    }
}

/// Preference used when a score pitch is not playable at exact pitch on the runtime tuning.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum TuningConversionPolicy {
    /// Minimize absolute semitone deviation, then fret displacement.
    #[default]
    ExactPitch,
    /// Prefer remaining in the written octave before minimizing pitch deviation.
    OctavePreserving,
    /// Apply the recommended global shift (unless overridden) to maximize exact-pitch hits.
    MaximumPlayability,
}

/// Player-selected policy for adapting string targets to a bound runtime tuning.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TuningConversionOptions {
    pub(crate) policy: TuningConversionPolicy,
    /// Overrides the performance shift for all pitched targets. Otherwise, a nonzero
    /// performance shift is retained, and `MaximumPlayability` may apply its recommendation
    /// when the performance shift is zero.
    pub(crate) global_transposition_semitones: Option<i16>,
}

/// One source-referenced decision made while adapting a score note to a runtime tuning.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TuningConversionDecision {
    pub(crate) source: SourceRef,
    pub(crate) written_midi: u8,
    pub(crate) requested_midi: Option<u8>,
    pub(crate) runtime_midi: Option<u8>,
    /// Difference between the runtime pitch and the authored score pitch.
    pub(crate) pitch_deviation_semitones: Option<i16>,
    /// Difference introduced by tuning conversion after the selected global transposition.
    pub(crate) tuning_deviation_semitones: Option<i16>,
    pub(crate) score_string: usize,
    pub(crate) score_fret: u8,
    pub(crate) runtime_string: Option<usize>,
    pub(crate) runtime_fret: Option<u8>,
}

/// Compatibility and conversion results for one bound string track.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TuningConversionReport {
    pub(crate) track_index: usize,
    pub(crate) selected_policy: TuningConversionPolicy,
    pub(crate) selected_global_transposition_semitones: i16,
    pub(crate) exact_pitch_playable_notes: usize,
    pub(crate) converted_notes: usize,
    pub(crate) outside_target_range_notes: usize,
    pub(crate) notes_requiring_transposition: usize,
    pub(crate) alternate_positions: usize,
    pub(crate) total_absolute_pitch_deviation: usize,
    pub(crate) recommended_global_transposition_semitones: Option<i16>,
    pub(crate) recommended_playable_notes: usize,
    pub(crate) decisions: Vec<TuningConversionDecision>,
}

/// A non-fatal problem found while compiling, pointing at the score event it concerns
/// when one is identifiable.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct PerformanceWarning {
    pub(crate) message: String,
    pub(crate) source: Option<SourceRef>,
}

/// A chart compiled into an absolute-time runtime performance. The authored `Chart` is
/// never modified; gameplay systems read this model instead of the score.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct Performance {
    pub(crate) title: String,
    /// Total performance length in seconds, including expanded repeats.
    pub(crate) duration_seconds: f32,
    pub(crate) tracks: Vec<RuntimeTrack>,
    pub(crate) warnings: Vec<PerformanceWarning>,
    pub(crate) rehearsal_marks: Vec<RuntimeRehearsalMark>,
    pub(crate) phrase_spans: Vec<RuntimePhraseSpan>,
    pub(crate) expression_spans: Vec<RuntimeExpressionSpan>,
    pub(crate) tempo_curve: Option<PerformanceTempoCurve>,
    pub(crate) options: PerformanceOptions,
    /// `None` when the caller has not requested input-slot binding.
    ///
    /// AI_CODE
    pub(crate) binding_report: Option<RuntimeBindingReport>,
    /// Per-string-track compatibility and conversion decisions when slot binding is used.
    ///
    /// AI_CODE
    pub(crate) tuning_conversion_reports: Vec<TuningConversionReport>,
}

/// Performance-only tempo and key choices. These values are never written back to the
/// authored chart.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PerformanceOptions {
    /// Multiplies every compiled tempo; values above one play faster.
    pub(crate) tempo_scale: f32,
    /// Semitone interval applied to pitched runtime targets, within -127..=127.
    pub(crate) transposition_semitones: i16,
}

impl Default for PerformanceOptions {
    fn default() -> Self {
        Self {
            tempo_scale: 1.0,
            transposition_semitones: 0,
        }
    }
}

/// Runtime tempo-change point. Tempo-map changes are step changes; accelerando and
/// ritardando ranges are represented separately as linear-BPM ramps.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RuntimeTempoChange {
    pub(crate) start_tick: u32,
    pub(crate) bpm: f32,
}

/// Runtime linear-BPM tempo ramp compiled from an accelerando or ritardando expression.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RuntimeTempoRamp {
    pub(crate) start_tick: u32,
    pub(crate) end_tick: u32,
    pub(crate) from_bpm: f32,
    pub(crate) to_bpm: f32,
}

/// Immutable tempo curve used for runtime tick-to-seconds conversion.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PerformanceTempoCurve {
    pub(crate) resolution: u32,
    pub(crate) tempo_scale: f32,
    pub(crate) changes: Vec<RuntimeTempoChange>,
    pub(crate) ramps: Vec<RuntimeTempoRamp>,
}

impl PerformanceTempoCurve {
    /// Constant default curve used only to validate navigation when tempo data itself is
    /// malformed.
    ///
    /// AI_CODE
    fn constant(resolution: u32, tempo_scale: f32) -> Self {
        Self {
            resolution: resolution.max(1),
            tempo_scale,
            changes: vec![RuntimeTempoChange {
                start_tick: 0,
                bpm: 120.0,
            }],
            ramps: Vec::new(),
        }
    }

    /// Return the effective BPM at a score tick, including performance tempo scaling.
    ///
    /// AI_CODE
    pub(crate) fn bpm_at_tick(&self, tick: u32) -> f32 {
        if let Some(ramp) = self
            .ramps
            .iter()
            .find(|ramp| tick >= ramp.start_tick && tick < ramp.end_tick)
        {
            let progress =
                (tick - ramp.start_tick) as f32 / (ramp.end_tick - ramp.start_tick) as f32;
            return (ramp.from_bpm + (ramp.to_bpm - ramp.from_bpm) * progress) * self.tempo_scale;
        }
        let bpm = self
            .changes
            .iter()
            .take_while(|change| change.start_tick <= tick)
            .last()
            .map_or(120.0, |change| change.bpm);
        bpm * self.tempo_scale
    }

    /// Convert a score tick to elapsed runtime seconds by integrating constant-tempo
    /// segments and linear-BPM ramps.
    ///
    /// AI_CODE
    pub(crate) fn seconds_at_tick(&self, tick: u32) -> f32 {
        if tick == 0 {
            return 0.0;
        }
        let mut boundaries = vec![0, tick];
        boundaries.extend(
            self.changes
                .iter()
                .map(|change| change.start_tick)
                .filter(|change_tick| *change_tick > 0 && *change_tick < tick),
        );
        for ramp in &self.ramps {
            if ramp.start_tick > 0 && ramp.start_tick < tick {
                boundaries.push(ramp.start_tick);
            }
            if ramp.end_tick > 0 && ramp.end_tick < tick {
                boundaries.push(ramp.end_tick);
            }
        }
        boundaries.sort_unstable();
        boundaries.dedup();
        let mut seconds = 0.0f64;
        for pair in boundaries.windows(2) {
            let start = pair[0];
            let end = pair[1];
            if let Some(ramp) = self
                .ramps
                .iter()
                .find(|ramp| start >= ramp.start_tick && end <= ramp.end_tick)
            {
                let ramp_duration = (ramp.end_tick - ramp.start_tick) as f64;
                let start_progress = (start - ramp.start_tick) as f64 / ramp_duration;
                let end_progress = (end - ramp.start_tick) as f64 / ramp_duration;
                let start_bpm =
                    ramp.from_bpm as f64 + (ramp.to_bpm - ramp.from_bpm) as f64 * start_progress;
                let end_bpm =
                    ramp.from_bpm as f64 + (ramp.to_bpm - ramp.from_bpm) as f64 * end_progress;
                let bpm_delta = end_bpm - start_bpm;
                let beat_seconds = 60.0 / self.resolution.max(1) as f64 / self.tempo_scale as f64;
                seconds += if bpm_delta.abs() < f64::EPSILON {
                    (end - start) as f64 * beat_seconds / start_bpm
                } else {
                    (end - start) as f64 * beat_seconds * (end_bpm / start_bpm).ln() / bpm_delta
                };
            } else {
                let bpm = self.bpm_at_tick(start) as f64;
                seconds += (end - start) as f64 * 60.0 / self.resolution.max(1) as f64 / bpm;
            }
        }
        seconds as f32
    }
}

/// Compile written tempo changes/text and accelerando/ritardando ranges into a
/// piecewise-constant and linear-BPM runtime curve.
///
/// AI_CODE
fn compile_tempo_curve(
    chart: &Chart,
    tempo_scale: f32,
) -> Result<PerformanceTempoCurve, Vec<String>> {
    let mut errors = Vec::new();
    if !tempo_scale.is_finite() || tempo_scale <= 0.0 {
        return Err(vec![
            "performance tempo scale must be finite and greater than zero".into(),
        ]);
    }
    let score_end = chart.total_ticks();
    let mut changes = std::collections::BTreeMap::<u32, f32>::new();
    let mut map_ticks = std::collections::HashSet::new();
    for change in &chart.tempo_map {
        if change.start > score_end {
            errors.push(format!(
                "tempo change at tick {} is beyond the end of the score",
                change.start
            ));
        }
        if !change.bpm.is_finite() || change.bpm <= 0.0 {
            errors.push(format!(
                "tempo change at tick {} has an invalid BPM",
                change.start
            ));
            continue;
        }
        if !map_ticks.insert(change.start)
            && changes
                .get(&change.start)
                .is_some_and(|existing| (*existing - change.bpm).abs() > f32::EPSILON)
        {
            errors.push(format!(
                "tempo map has conflicting changes at tick {}",
                change.start
            ));
        } else {
            changes.insert(change.start, change.bpm);
        }
    }
    changes.entry(0).or_insert(120.0);

    let mut text_ticks = std::collections::HashSet::new();
    for tempo in &chart.tempo_text {
        if tempo.tick > score_end {
            errors.push(format!(
                "tempo text at tick {} is beyond the end of the score",
                tempo.tick
            ));
        }
        let Some(bpm) = tempo.bpm else {
            continue;
        };
        if !bpm.is_finite() || bpm <= 0.0 {
            errors.push(format!(
                "tempo text at tick {} has an invalid BPM",
                tempo.tick
            ));
            continue;
        }
        if map_ticks.contains(&tempo.tick)
            && changes
                .get(&tempo.tick)
                .is_some_and(|existing| (*existing - bpm).abs() > 0.01)
        {
            errors.push(format!(
                "tempo text conflicts with the tempo map at tick {}",
                tempo.tick
            ));
        }
        if !text_ticks.insert(tempo.tick)
            && changes
                .get(&tempo.tick)
                .is_some_and(|existing| (*existing - bpm).abs() > f32::EPSILON)
        {
            errors.push(format!(
                "tempo text has conflicting BPM values at tick {}",
                tempo.tick
            ));
        }
        changes.insert(tempo.tick, bpm);
    }

    let mut ramps = Vec::new();
    for expression in &chart.expressions {
        let ramp = match expression {
            ScoreExpression::Accelerando {
                start,
                duration_ticks,
                from_bpm,
                to_bpm,
            }
            | ScoreExpression::Ritardando {
                start,
                duration_ticks,
                from_bpm,
                to_bpm,
            } => RuntimeTempoRamp {
                start_tick: *start,
                end_tick: start.saturating_add(*duration_ticks),
                from_bpm: *from_bpm,
                to_bpm: *to_bpm,
            },
            ScoreExpression::Crescendo { .. } | ScoreExpression::Diminuendo { .. } => continue,
        };
        if ramp.end_tick <= ramp.start_tick || ramp.end_tick > score_end {
            errors.push(format!(
                "score expression at tick {} has an invalid range",
                ramp.start_tick
            ));
            continue;
        }
        if !ramp.from_bpm.is_finite()
            || !ramp.to_bpm.is_finite()
            || ramp.from_bpm <= 0.0
            || ramp.to_bpm <= 0.0
        {
            errors.push(format!(
                "tempo expression at tick {} has an invalid BPM range",
                ramp.start_tick
            ));
            continue;
        }
        if changes
            .range((
                std::ops::Bound::Excluded(ramp.start_tick),
                std::ops::Bound::Excluded(ramp.end_tick),
            ))
            .next()
            .is_some()
        {
            errors.push(format!(
                "tempo expression at tick {} overlaps a tempo change",
                ramp.start_tick
            ));
        }
        for (tick, expected_bpm) in [
            (ramp.start_tick, ramp.from_bpm),
            (ramp.end_tick, ramp.to_bpm),
        ] {
            if changes
                .get(&tick)
                .is_some_and(|actual| (*actual - expected_bpm).abs() > 0.01)
            {
                errors.push(format!(
                    "tempo expression at tick {} conflicts with the tempo marking at tick {tick}",
                    ramp.start_tick
                ));
            }
        }
        ramps.push(ramp);
    }
    ramps.sort_by_key(|ramp| ramp.start_tick);
    if ramps
        .windows(2)
        .any(|pair| pair[0].end_tick > pair[1].start_tick)
    {
        errors.push("accelerando and ritardando ranges overlap".into());
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for ramp in &ramps {
        changes.insert(ramp.start_tick, ramp.from_bpm);
        changes.insert(ramp.end_tick, ramp.to_bpm);
    }
    Ok(PerformanceTempoCurve {
        resolution: chart.resolution.max(1),
        tempo_scale,
        changes: changes
            .into_iter()
            .map(|(start_tick, bpm)| RuntimeTempoChange { start_tick, bpm })
            .collect(),
        ramps,
    })
}

/// A dynamic expression range placed on the expanded runtime timeline.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RuntimeExpressionKind {
    Crescendo,
    Diminuendo,
}

/// Runtime timing and kind for a score crescendo or diminuendo.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuntimeExpressionSpan {
    pub(crate) start_seconds: f32,
    pub(crate) duration_seconds: f32,
    pub(crate) kind: RuntimeExpressionKind,
}

/// Rehearsal label at its performed position. A mark may appear more than once when
/// its score section is repeated.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuntimeRehearsalMark {
    pub(crate) label: String,
    pub(crate) source_tick: u32,
    pub(crate) start_seconds: f32,
}

/// A score phrase/range placed on the expanded playback timeline.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RuntimePhraseSpan {
    pub(crate) track_index: usize,
    pub(crate) start_seconds: f32,
    pub(crate) duration_seconds: f32,
    pub(crate) kind: RuntimePhraseKind,
}

/// Gameplay-relevant phrase span category.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RuntimePhraseKind {
    Vocal { text: String },
    StarPower,
    Lyric { verse: u16, text: String },
}

/// A contiguous performed occurrence of a source-score tick range.
///
/// AI_CODE
#[derive(Clone, Copy, Debug)]
struct TimelineSpan {
    source_start_tick: u32,
    source_end_tick: u32,
    performed_start_seconds: f32,
}

/// The maximum number of source intervals processed during navigation expansion.
/// This prevents malformed navigation from consuming unbounded time or memory.
const MAX_TIMELINE_INTERVALS: usize = 100_000;

/// Paired repeat start/end boundaries and performed pass count.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct RepeatRange {
    start_tick: u32,
    end_tick: u32,
    times: u16,
}

/// Matched numbered-ending boundary range.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EndingRange {
    start_tick: u32,
    end_tick: u32,
    number: u16,
}

/// Expanded score timeline prior to runtime target compilation.
///
/// AI_CODE
struct ExpandedTimeline {
    spans: Vec<TimelineSpan>,
    duration_seconds: f32,
    rehearsal_marks: Vec<RuntimeRehearsalMark>,
}

/// Compile a chart using the default performance tempo scale and no transposition.
///
/// Invalid chart navigation or tempo data is returned as explicit performance warnings;
/// the compiled tracks remain empty instead of implying playback can proceed.
///
/// AI_CODE
pub(crate) fn compile_performance(chart: &Chart) -> Performance {
    let options = PerformanceOptions::default();
    compile_performance_with_options(chart, options)
        .unwrap_or_else(|errors| failed_performance(chart, options, errors))
}

/// Compile a chart with player-selected tempo scaling and key transposition.
///
/// Performance options affect only this runtime result; authored tempo markings,
/// pitches, key signatures, and notation remain unchanged.
///
/// AI_CODE
pub(crate) fn compile_performance_with_options(
    chart: &Chart,
    options: PerformanceOptions,
) -> Result<Performance, Vec<String>> {
    if !(-127..=127).contains(&options.transposition_semitones) {
        return Err(vec![
            "performance transposition must be between -127 and 127 semitones".into(),
        ]);
    }
    let tempo_curve = compile_tempo_curve(chart, options.tempo_scale)?;
    let timeline = expand_timeline(chart, &tempo_curve)?;
    let mut tracks = Vec::new();
    let mut warnings = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        let score_events = match track.kind {
            InstrumentKind::Strings => {
                compile_strings_track(chart, track, track_index, &mut warnings, &tempo_curve)
            }
            InstrumentKind::Percussion => {
                compile_percussion_track(chart, track, track_index, &mut warnings, &tempo_curve)
            }
            InstrumentKind::Voice => {
                compile_voice_track(chart, track, track_index, &mut warnings, &tempo_curve)
            }
        };
        let events = expand_runtime_events(
            chart,
            track_index,
            score_events,
            &timeline.spans,
            &tempo_curve,
        );
        let mut events = apply_transposition(
            chart,
            track_index,
            events,
            options.transposition_semitones,
            &mut warnings,
        );
        events.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
        mark_slurred_targets(&mut events, &track.slurs);
        tracks.push(RuntimeTrack {
            track_index,
            name: track.name.clone(),
            kind: track.kind,
            events,
        });
    }

    Ok(Performance {
        title: chart.title.clone(),
        duration_seconds: timeline.duration_seconds,
        tracks,
        warnings,
        rehearsal_marks: timeline.rehearsal_marks,
        phrase_spans: compile_phrase_spans(chart, &timeline.spans, &tempo_curve),
        expression_spans: compile_expression_spans(chart, &timeline.spans, &tempo_curve),
        tempo_curve: Some(tempo_curve),
        options,
        // \/ AI_CODE \/
        binding_report: None,
        tuning_conversion_reports: Vec::new(),
        // /\ AI_CODE /\
    })
}

/// Mark targets connected to an earlier note by a score slur, without adding attacks.
///
/// AI_CODE
fn mark_slurred_targets(events: &mut [RuntimeEvent], slurs: &[EventRelation]) {
    for index in 0..events.len() {
        let Some(target_id) = events[index].source.event_id.as_deref() else {
            continue;
        };
        let Some(relation) = slurs.iter().find(|relation| relation.to == target_id) else {
            continue;
        };
        let start = events[index].start_seconds;
        if events[..index].iter().rev().any(|previous| {
            previous.source.event_id.as_deref() == Some(relation.from.as_str())
                && previous.start_seconds < start
        }) {
            events[index].slurred_from_previous = true;
        }
    }
}

/// Compile gameplay data and bind every score track to a configured instrument slot.
///
/// The returned report must be ready before gameplay starts. Binding issues remain
/// attached to the performance so the caller can present them without losing the compiled
/// score timeline.
///
/// AI_CODE
pub(crate) fn compile_performance_with_bindings(
    chart: &Chart,
    options: PerformanceOptions,
    slots: &[InstrumentSlot],
    overrides: &[TrackBindingOverride],
) -> Result<Performance, Vec<String>> {
    compile_performance_with_tuning_conversion(
        chart,
        options,
        slots,
        overrides,
        TuningConversionOptions::default(),
    )
}

/// Compile and bind gameplay data, converting string targets to each slot's tuning.
///
/// The selected `PerformanceOptions::transposition_semitones` is applied against the
/// runtime tuning for bound strings, so notes are not dropped merely because the same
/// pitch cannot be played in the score's intended tuning.
///
/// AI_CODE
pub(crate) fn compile_performance_with_tuning_conversion(
    chart: &Chart,
    options: PerformanceOptions,
    slots: &[InstrumentSlot],
    overrides: &[TrackBindingOverride],
    conversion_options: TuningConversionOptions,
) -> Result<Performance, Vec<String>> {
    compile_performance_for_tracks(chart, options, slots, overrides, conversion_options, None)
}

/// Compile only selected player parts while preserving original score indices and timing. AI_CODE
pub(crate) fn compile_performance_for_tracks(
    chart: &Chart,
    options: PerformanceOptions,
    slots: &[InstrumentSlot],
    overrides: &[TrackBindingOverride],
    conversion_options: TuningConversionOptions,
    selected_tracks: Option<&[usize]>,
) -> Result<Performance, Vec<String>> {
    if !(-127..=127).contains(&options.transposition_semitones) {
        return Err(vec![
            "performance transposition must be between -127 and 127 semitones".into(),
        ]);
    }
    let score_options = PerformanceOptions {
        tempo_scale: options.tempo_scale,
        transposition_semitones: 0,
    };
    let mut performance = compile_performance_with_options(chart, score_options)?;
    let mut binding_report = bind_score_tracks(chart, slots, overrides);
    if let Some(selected) = selected_tracks {
        if selected.iter().any(|index| *index >= chart.tracks.len()) {
            return Err(vec![
                "Selected gameplay part does not exist in the score".into(),
            ]);
        }
        binding_report
            .bindings
            .retain(|binding| selected.contains(&binding.track_index));
        binding_report
            .issues
            .retain(|issue| selected.contains(&issue.track_index));
        binding_report.track_count = selected
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len();
        performance
            .tracks
            .retain(|track| selected.contains(&track.track_index));
        performance
            .phrase_spans
            .retain(|phrase| selected.contains(&phrase.track_index));
        performance.warnings.retain(|warning| {
            warning
                .source
                .as_ref()
                .is_none_or(|source| selected.contains(&source.track_index))
        });
    }
    let (recommended_shift, recommended_count) =
        recommend_global_transposition(chart, &performance, &binding_report.bindings);
    let global_transposition = conversion_options
        .global_transposition_semitones
        .unwrap_or_else(|| {
            if conversion_options.policy == TuningConversionPolicy::MaximumPlayability
                && options.transposition_semitones == 0
            {
                recommended_shift.unwrap_or(0)
            } else {
                options.transposition_semitones
            }
        });
    if !(-127..=127).contains(&global_transposition) {
        return Err(vec![
            "tuning conversion transposition must be between -127 and 127 semitones".into(),
        ]);
    }
    if global_transposition != 0 {
        performance.warnings.push(PerformanceWarning {
            message: format!(
                "global transposition of {global_transposition:+} semitones applied to runtime performance"
            ),
            source: None,
        });
    }
    let mut converted_tracks = std::collections::HashSet::new();
    for binding in &binding_report.bindings {
        if chart
            .tracks
            .get(binding.track_index)
            .is_none_or(|track| track.kind != InstrumentKind::Strings)
        {
            continue;
        }
        let Some(runtime_tuning) = binding.runtime_tuning.as_ref() else {
            continue;
        };
        let Ok(runtime_open_midi) = runtime_tuning.open_midi() else {
            continue;
        };
        let Some(runtime_track) = performance
            .tracks
            .iter_mut()
            .find(|track| track.track_index == binding.track_index)
        else {
            continue;
        };
        let (report, warnings) = convert_string_track(
            chart,
            binding.track_index,
            &runtime_open_midi,
            runtime_tuning,
            &mut runtime_track.events,
            global_transposition,
            conversion_options.policy,
            recommended_shift,
            recommended_count,
        );
        performance.warnings.extend(warnings);
        performance.tuning_conversion_reports.push(report);
        converted_tracks.insert(binding.track_index);
    }
    for track in &mut performance.tracks {
        if converted_tracks.contains(&track.track_index) {
            continue;
        }
        let events = std::mem::take(&mut track.events);
        track.events = apply_transposition(
            chart,
            track.track_index,
            events,
            global_transposition,
            &mut performance.warnings,
        );
    }
    performance.options = PerformanceOptions {
        tempo_scale: options.tempo_scale,
        transposition_semitones: global_transposition,
    };
    performance.binding_report = Some(binding_report);
    Ok(performance)
}

/// Build an explicit failed result for the compatibility wrapper that exposes warnings.
///
/// AI_CODE
fn failed_performance(
    chart: &Chart,
    options: PerformanceOptions,
    errors: Vec<String>,
) -> Performance {
    Performance {
        title: chart.title.clone(),
        duration_seconds: 0.0,
        tracks: chart
            .tracks
            .iter()
            .enumerate()
            .map(|(track_index, track)| RuntimeTrack {
                track_index,
                name: track.name.clone(),
                kind: track.kind,
                events: Vec::new(),
            })
            .collect(),
        warnings: errors
            .into_iter()
            .map(|message| PerformanceWarning {
                message,
                source: None,
            })
            .collect(),
        rehearsal_marks: Vec::new(),
        phrase_spans: Vec::new(),
        expression_spans: Vec::new(),
        tempo_curve: None,
        options,
        // \/ AI_CODE \/
        binding_report: None,
        tuning_conversion_reports: Vec::new(),
        // /\ AI_CODE /\
    }
}

/// Match score tracks to configured input slots without inferring identity from track names.
///
/// Tracks with several compatible candidates remain unbound until the player supplies an
/// override. A slot can serve at most one score track in a performance.
///
/// AI_CODE
fn bind_score_tracks(
    chart: &Chart,
    slots: &[InstrumentSlot],
    overrides: &[TrackBindingOverride],
) -> RuntimeBindingReport {
    let mut bindings = Vec::new();
    let mut issues = Vec::new();
    let mut overrides_by_track = std::collections::HashMap::<usize, Vec<usize>>::new();
    for override_ in overrides {
        overrides_by_track
            .entry(override_.track_index)
            .or_default()
            .push(override_.slot_index);
    }

    for track_index in overrides_by_track
        .keys()
        .filter(|track_index| **track_index >= chart.tracks.len())
    {
        issues.push(RuntimeBindingIssue {
            track_index: *track_index,
            kind: RuntimeBindingIssueKind::InvalidOverride,
            message: format!(
                "binding override references missing score track {track_index}; available runtime slots: {}",
                describe_available_slots(slots)
            ),
            candidate_slot_indices: Vec::new(),
        });
    }

    let mut explicit_candidates = Vec::new();
    let mut override_tracks = std::collections::HashSet::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        let Some(requested) = overrides_by_track.get(&track_index) else {
            continue;
        };
        override_tracks.insert(track_index);
        if requested.len() != 1 {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::InvalidOverride,
                format!("multiple binding overrides were supplied for score track {track_index}"),
                Vec::new(),
                slots,
            ));
            continue;
        }
        let slot_index = requested[0];
        let Some(slot) = slots.get(slot_index) else {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::InvalidOverride,
                format!("binding override selects nonexistent slot {slot_index}"),
                Vec::new(),
                slots,
            ));
            continue;
        };
        if let Err(reason) = slot_compatibility(track, slot) {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Incompatible,
                format!("selected slot {slot_index} is incompatible: {reason}"),
                vec![slot_index],
                slots,
            ));
            continue;
        }
        explicit_candidates.push((track_index, slot_index));
    }

    let mut explicit_slot_users = std::collections::HashMap::<usize, Vec<usize>>::new();
    for (track_index, slot_index) in &explicit_candidates {
        explicit_slot_users
            .entry(*slot_index)
            .or_default()
            .push(*track_index);
    }
    let mut reserved_slots = std::collections::HashSet::new();
    for (slot_index, track_indices) in explicit_slot_users {
        if track_indices.len() > 1 {
            for track_index in track_indices {
                issues.push(binding_issue(
                    track_index,
                    &chart.tracks[track_index],
                    RuntimeBindingIssueKind::InvalidOverride,
                    format!("slot {slot_index} is explicitly assigned to multiple score tracks"),
                    vec![slot_index],
                    slots,
                ));
            }
            continue;
        }
        let track_index = track_indices[0];
        reserved_slots.insert(slot_index);
        bindings.push(make_binding(
            track_index,
            slot_index,
            &chart.tracks[track_index],
            &slots[slot_index],
            true,
        ));
    }

    let mut automatic_candidates = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        if override_tracks.contains(&track_index) {
            continue;
        }
        let kind_candidates = slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.kind == track.kind)
            .collect::<Vec<_>>();
        if kind_candidates.is_empty() {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Missing,
                format!("no runtime slot has instrument kind {:?}", track.kind),
                Vec::new(),
                slots,
            ));
            continue;
        }
        let selector_candidates = kind_candidates
            .iter()
            .copied()
            .filter(|(_, slot)| explicit_selector_matches(track, slot))
            .collect::<Vec<_>>();
        if selector_candidates.is_empty() {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Missing,
                "no same-kind runtime slot matches the track's explicit ID/role".into(),
                kind_candidates.iter().map(|(index, _)| *index).collect(),
                slots,
            ));
            continue;
        }

        let mut compatible = Vec::new();
        let mut incompatibilities = Vec::new();
        let mut incompatible_slot_indices = Vec::new();
        for (slot_index, slot) in selector_candidates {
            match slot_compatibility(track, slot) {
                Ok(()) => compatible.push((slot_index, slot)),
                Err(reason) => {
                    incompatible_slot_indices.push(slot_index);
                    incompatibilities.push(format!("slot {slot_index}: {reason}"));
                }
            }
        }
        if compatible.is_empty() {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Incompatible,
                format!(
                    "no candidate can support the score track ({})",
                    incompatibilities.join("; ")
                ),
                incompatible_slot_indices,
                slots,
            ));
            continue;
        }

        let free = compatible
            .iter()
            .filter(|(slot_index, _)| !reserved_slots.contains(slot_index))
            .copied()
            .collect::<Vec<_>>();
        if free.is_empty() {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Incompatible,
                format!(
                    "all compatible slots are already explicitly bound: {}",
                    compatible
                        .iter()
                        .map(|(index, _)| index.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                compatible.iter().map(|(index, _)| *index).collect(),
                slots,
            ));
        } else if free.len() > 1 {
            issues.push(binding_issue(
                track_index,
                track,
                RuntimeBindingIssueKind::Ambiguous,
                format!(
                    "multiple compatible slots match: {}",
                    free.iter()
                        .map(|(index, _)| index.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                free.iter().map(|(index, _)| *index).collect(),
                slots,
            ));
        } else {
            automatic_candidates.push((track_index, free[0].0));
        }
    }

    let mut automatic_slot_users = std::collections::HashMap::<usize, Vec<usize>>::new();
    for (track_index, slot_index) in &automatic_candidates {
        automatic_slot_users
            .entry(*slot_index)
            .or_default()
            .push(*track_index);
    }
    for (slot_index, track_indices) in automatic_slot_users {
        if track_indices.len() > 1 {
            for track_index in track_indices {
                issues.push(binding_issue(
                    track_index,
                    &chart.tracks[track_index],
                    RuntimeBindingIssueKind::Ambiguous,
                    format!(
                        "slot {slot_index} is the only compatible candidate for multiple score tracks; choose explicit bindings"
                    ),
                    vec![slot_index],
                    slots,
                ));
            }
            continue;
        }
        let track_index = track_indices[0];
        bindings.push(make_binding(
            track_index,
            slot_index,
            &chart.tracks[track_index],
            &slots[slot_index],
            false,
        ));
    }

    bindings.sort_by_key(|binding| binding.track_index);
    issues.sort_by_key(|issue| issue.track_index);
    RuntimeBindingReport {
        track_count: chart.tracks.len(),
        bindings,
        issues,
    }
}

/// Match only explicit track ID/role metadata; display names are intentionally ignored.
///
/// AI_CODE
fn explicit_selector_matches(track: &ChartTrack, slot: &InstrumentSlot) -> bool {
    track
        .id
        .as_ref()
        .is_none_or(|track_id| slot.id.as_ref() == Some(track_id))
        && track
            .role
            .as_ref()
            .is_none_or(|track_role| slot.role.as_ref() == Some(track_role))
}

/// Validate instrument kind and setup data; pitch adaptation is handled after binding.
///
/// AI_CODE
fn slot_compatibility(track: &ChartTrack, slot: &InstrumentSlot) -> Result<(), String> {
    if track.kind != slot.kind {
        return Err(format!(
            "score kind {:?} does not match slot kind {:?}",
            track.kind, slot.kind
        ));
    }
    match track.kind {
        InstrumentKind::Strings => {
            let expected = track
                .tuning
                .as_ref()
                .ok_or_else(|| "score track has no embedded tuning".to_string())?;
            let score_open_midi = expected
                .open_midi()
                .map_err(|error| format!("score tuning is invalid: {error}"))?;
            if score_open_midi.is_empty() {
                return Err("score tuning has no strings".into());
            }
            let runtime = slot
                .tuning
                .as_ref()
                .ok_or_else(|| "runtime slot has no tuning".to_string())?;
            let runtime_open_midi = runtime
                .open_midi()
                .map_err(|error| format!("runtime tuning is invalid: {error}"))?;
            if runtime_open_midi.is_empty() {
                return Err("runtime tuning has no strings".into());
            }
            Ok(())
        }
        InstrumentKind::Percussion => {
            let expected = track
                .kit
                .as_ref()
                .ok_or_else(|| "score track has no embedded kit".to_string())?;
            let runtime = slot
                .kit
                .as_ref()
                .ok_or_else(|| "runtime slot has no kit".to_string())?;
            let mut required_pieces = std::collections::BTreeSet::new();
            for event in &track.notes {
                if let NoteContent::Percussive { piece } = &event.content {
                    if expected.piece(piece).is_none() {
                        return Err(format!(
                            "score event references piece \"{piece}\" missing from its expected kit"
                        ));
                    }
                    required_pieces.insert(piece.clone());
                    if let Some(hints) = &event.performance {
                        required_pieces.extend(hints.roll.iter().cloned());
                        required_pieces.extend(hints.droll.iter().cloned());
                    }
                }
            }
            for piece in required_pieces {
                if runtime.piece(&piece).is_none() {
                    return Err(format!("runtime kit is missing required piece \"{piece}\""));
                }
            }
            Ok(())
        }
        InstrumentKind::Voice => Ok(()),
    }
}

/// One candidate fingering on a runtime tuning.
///
/// AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TuningPositionCandidate {
    midi: u8,
    string: usize,
    fret: u8,
}

/// A compiled event and the equally ranked runtime positions it may use.
///
/// AI_CODE
struct PendingTuningConversion {
    event: RuntimeEvent,
    written_midi: u8,
    requested_midi: u8,
    decision_index: usize,
    candidates: Vec<TuningPositionCandidate>,
}

/// Dynamic-programming state used to minimize string changes after pitch and fret costs.
///
/// AI_CODE
struct TuningPathState {
    string_changes: usize,
    choices: Vec<usize>,
}

/// Convert each string target to a runtime tuning and retain source-referenced decisions.
///
/// AI_CODE
#[allow(clippy::too_many_arguments)]
fn convert_string_track(
    chart: &Chart,
    track_index: usize,
    runtime_open_midi: &[u8],
    runtime_tuning: &Tuning,
    events: &mut Vec<RuntimeEvent>,
    global_transposition: i16,
    policy: TuningConversionPolicy,
    recommended_global_transposition: Option<i16>,
    recommended_playable_notes: usize,
) -> (TuningConversionReport, Vec<PerformanceWarning>) {
    let score_track = &chart.tracks[track_index];
    let capo = score_track.capo.unwrap_or(0);
    let mut warnings = Vec::new();
    let mut passthrough = Vec::new();
    let mut pending = Vec::new();
    let mut decisions = Vec::new();
    let mut exact_pitch_playable_notes = 0;
    let mut outside_target_range_notes = 0;

    for event in std::mem::take(events) {
        let RuntimeTarget::Strings(target) = &event.target else {
            passthrough.push(event);
            continue;
        };
        let written_midi = source_note_pitch(chart, &event.source).unwrap_or(target.midi);
        let requested_midi = shift_midi(target.midi, global_transposition);
        let decision_index = decisions.len();
        let decision = TuningConversionDecision {
            source: event.source.clone(),
            written_midi,
            requested_midi,
            runtime_midi: None,
            pitch_deviation_semitones: None,
            tuning_deviation_semitones: None,
            score_string: target.string,
            score_fret: target.fret,
            runtime_string: None,
            runtime_fret: None,
        };

        let Some(requested_midi) = requested_midi else {
            outside_target_range_notes += 1;
            warnings.push(PerformanceWarning {
                message: format!(
                    "selected global transposition moves score pitch {} outside MIDI range",
                    midi_note_name(target.midi)
                ),
                source: Some(event.source.clone()),
            });
            decisions.push(decision);
            continue;
        };
        let candidates = runtime_tuning_positions(runtime_open_midi, capo);
        let exact_pitch_playable = candidates
            .iter()
            .any(|candidate| candidate.midi == requested_midi);
        if exact_pitch_playable {
            exact_pitch_playable_notes += 1;
        } else {
            outside_target_range_notes += 1;
        }
        let hints = source_string_hints(chart, &event.source);
        let mut ranked = candidates
            .into_iter()
            .map(|candidate| {
                let rank = tuning_candidate_rank(candidate, requested_midi, target.fret, policy);
                (rank, candidate)
            })
            .collect::<Vec<_>>();
        let hint_position = exact_pitch_playable
            .then(|| hinted_runtime_positions(&ranked, requested_midi, hints))
            .flatten();
        if let Some(position) = hint_position {
            ranked.retain(|(_, candidate)| {
                candidate.midi == requested_midi
                    && candidate.string == position.string
                    && candidate.fret == position.fret
            });
        } else if let Some(best_rank) = ranked.iter().map(|(rank, _)| *rank).min() {
            ranked.retain(|(rank, _)| *rank == best_rank);
        }
        let mut candidates = ranked
            .into_iter()
            .map(|(_, candidate)| candidate)
            .collect::<Vec<_>>();
        candidates.sort_by_key(|candidate| (candidate.string, candidate.fret, candidate.midi));

        if candidates.is_empty() {
            warnings.push(PerformanceWarning {
                message: format!(
                    "runtime tuning {} has no playable target for score pitch {}",
                    runtime_tuning.strings.join("-"),
                    midi_note_name(requested_midi)
                ),
                source: Some(event.source.clone()),
            });
            decisions.push(decision);
            continue;
        }

        pending.push(PendingTuningConversion {
            event,
            written_midi,
            requested_midi,
            decision_index,
            candidates,
        });
        decisions.push(decision);
    }

    let choices = choose_tuning_path(&pending);
    let mut converted = Vec::with_capacity(pending.len() + passthrough.len());
    let mut converted_notes = 0;
    let mut notes_requiring_transposition = 0;
    let mut alternate_positions = 0;
    let mut total_absolute_pitch_deviation = 0;
    for (pending_index, mut note) in pending.into_iter().enumerate() {
        let Some(candidate_index) = choices.get(pending_index).copied() else {
            continue;
        };
        let candidate = note.candidates[candidate_index];
        let old_midi = match &note.event.target {
            RuntimeTarget::Strings(target) => target.midi,
            _ => continue,
        };
        let tuning_deviation = i16::from(candidate.midi) - i16::from(note.requested_midi);
        let pitch_deviation = i16::from(candidate.midi) - i16::from(note.written_midi);
        let total_shift = i16::from(candidate.midi) - i16::from(old_midi);
        if tuning_deviation != 0 {
            converted_notes += 1;
            warnings.push(PerformanceWarning {
                message: format!(
                    "runtime tuning converted {} to {} ({:+} semitones)",
                    midi_note_name(note.requested_midi),
                    midi_note_name(candidate.midi),
                    tuning_deviation
                ),
                source: Some(note.event.source.clone()),
            });
        }
        if pitch_deviation != 0 {
            notes_requiring_transposition += 1;
        }
        total_absolute_pitch_deviation += pitch_deviation.unsigned_abs() as usize;
        if let RuntimeTarget::Strings(target) = &mut note.event.target {
            if target.string != candidate.string || target.fret != candidate.fret {
                alternate_positions += 1;
            }
            target.midi = candidate.midi;
            target.note_name = midi_note_name(candidate.midi);
            target.frequency_hz = midi_to_frequency(candidate.midi);
            target.string = candidate.string;
            target.fret = candidate.fret;
        }
        if let RuntimeInputRule::Strings {
            motion: Some(motion),
            ..
        } = &mut note.event.rule
        {
            if let Some(motion_midi) = shift_midi(motion.target, total_shift) {
                motion.target = motion_midi;
            } else {
                warnings.push(PerformanceWarning {
                    message:
                        "runtime tuning conversion moves pitch-motion target outside MIDI range"
                            .into(),
                    source: Some(note.event.source.clone()),
                });
                if let RuntimeInputRule::Strings {
                    motion: converted_motion,
                    ..
                } = &mut note.event.rule
                {
                    *converted_motion = None;
                }
            }
        }
        let decision = &mut decisions[note.decision_index];
        decision.runtime_midi = Some(candidate.midi);
        decision.pitch_deviation_semitones = Some(pitch_deviation);
        decision.tuning_deviation_semitones = Some(tuning_deviation);
        decision.runtime_string = Some(candidate.string);
        decision.runtime_fret = Some(candidate.fret);
        converted.push(note.event);
    }
    converted.extend(passthrough);
    converted.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
    *events = converted;

    (
        TuningConversionReport {
            track_index,
            selected_policy: policy,
            selected_global_transposition_semitones: global_transposition,
            exact_pitch_playable_notes,
            converted_notes,
            outside_target_range_notes,
            notes_requiring_transposition,
            alternate_positions,
            total_absolute_pitch_deviation,
            recommended_global_transposition_semitones: recommended_global_transposition,
            recommended_playable_notes,
            decisions,
        },
        warnings,
    )
}

/// Enumerate playable notes on every runtime string through fret 24.
///
/// AI_CODE
fn runtime_tuning_positions(open_midi: &[u8], capo: u8) -> Vec<TuningPositionCandidate> {
    let mut candidates = Vec::new();
    for (string, open) in open_midi.iter().enumerate() {
        for fret in 0..=24_u8 {
            let midi = u16::from(*open) + u16::from(capo) + u16::from(fret);
            if midi <= 127 {
                candidates.push(TuningPositionCandidate {
                    midi: midi as u8,
                    string,
                    fret,
                });
            }
        }
    }
    candidates
}

/// Rank candidate pitches by policy, pitch deviation, then fingering displacement.
///
/// AI_CODE
fn tuning_candidate_rank(
    candidate: TuningPositionCandidate,
    requested_midi: u8,
    score_fret: u8,
    policy: TuningConversionPolicy,
) -> (u16, u16, u16) {
    let deviation = (i16::from(candidate.midi) - i16::from(requested_midi)).unsigned_abs();
    let octave_distance =
        (i16::from(candidate.midi / 12) - i16::from(requested_midi / 12)).unsigned_abs();
    let preference = match policy {
        TuningConversionPolicy::ExactPitch => 0,
        TuningConversionPolicy::OctavePreserving => octave_distance,
        TuningConversionPolicy::MaximumPlayability => u16::from(deviation != 0),
    };
    (
        preference,
        deviation,
        u16::from(candidate.fret.abs_diff(score_fret)),
    )
}

/// Return an exact-pitch position if it satisfies an authored string or fret preference.
///
/// AI_CODE
fn hinted_runtime_positions(
    candidates: &[((u16, u16, u16), TuningPositionCandidate)],
    requested_midi: u8,
    hints: (Option<usize>, Option<u8>),
) -> Option<TuningPositionCandidate> {
    let exact = candidates
        .iter()
        .map(|(_, candidate)| *candidate)
        .filter(|candidate| candidate.midi == requested_midi)
        .collect::<Vec<_>>();
    if let Some(string) = hints.0
        && let Some(candidate) = exact.iter().find(|candidate| candidate.string == string)
    {
        return Some(*candidate);
    }
    if let Some(fret) = hints.1
        && let Some(candidate) = exact.iter().find(|candidate| candidate.fret == fret)
    {
        return Some(*candidate);
    }
    None
}

/// Select the minimum-change sequence among candidates tied on pitch and fret costs.
///
/// AI_CODE
fn choose_tuning_path(notes: &[PendingTuningConversion]) -> Vec<usize> {
    let Some(first) = notes.first() else {
        return Vec::new();
    };
    let mut states = first
        .candidates
        .iter()
        .enumerate()
        .map(|(candidate_index, _)| TuningPathState {
            string_changes: 0,
            choices: vec![candidate_index],
        })
        .collect::<Vec<_>>();
    for note_index in 1..notes.len() {
        let previous = &notes[note_index - 1];
        let current = &notes[note_index];
        let same_chord = previous.event.chord.is_some()
            && previous.event.chord == current.event.chord
            && previous.event.start_seconds == current.event.start_seconds;
        let mut next_states = Vec::with_capacity(current.candidates.len());
        for (candidate_index, candidate) in current.candidates.iter().enumerate() {
            let best_previous = states
                .iter()
                .enumerate()
                .min_by_key(|(previous_index, state)| {
                    let previous_candidate = previous.candidates[state.choices[note_index - 1]];
                    (
                        state.string_changes
                            + usize::from(
                                !same_chord && previous_candidate.string != candidate.string,
                            ),
                        &state.choices,
                        *previous_index,
                    )
                });
            if let Some((_, state)) = best_previous {
                let previous_candidate = previous.candidates[state.choices[note_index - 1]];
                let mut choices = state.choices.clone();
                choices.push(candidate_index);
                next_states.push(TuningPathState {
                    string_changes: state.string_changes
                        + usize::from(!same_chord && previous_candidate.string != candidate.string),
                    choices,
                });
            }
        }
        states = next_states;
    }
    states
        .into_iter()
        .min_by(|left, right| {
            left.string_changes
                .cmp(&right.string_changes)
                .then_with(|| left.choices.cmp(&right.choices))
        })
        .map_or_else(Vec::new, |state| state.choices)
}

/// Read the original authored pitch referenced by a compiled event.
///
/// AI_CODE
fn source_note_pitch(chart: &Chart, source: &SourceRef) -> Option<u8> {
    let SourceLocation::TrackNote { note_index } = source.location else {
        return None;
    };
    let event = chart
        .tracks
        .get(source.track_index)?
        .notes
        .get(note_index)?;
    match &event.content {
        NoteContent::Pitched { note, .. } => Some(*note),
        _ => None,
    }
}

/// Read authored string/fret preferences for a compiled source event.
///
/// AI_CODE
fn source_string_hints(chart: &Chart, source: &SourceRef) -> (Option<usize>, Option<u8>) {
    let SourceLocation::TrackNote { note_index } = source.location else {
        return (None, None);
    };
    chart
        .tracks
        .get(source.track_index)
        .and_then(|track| track.notes.get(note_index))
        .and_then(|event| event.performance.as_ref())
        .map_or((None, None), |hints| {
            (hints.preferred_string, hints.preferred_fret)
        })
}

/// Recommend the smallest global shift that maximizes exact-pitch playability.
///
/// AI_CODE
fn recommend_global_transposition(
    chart: &Chart,
    performance: &Performance,
    bindings: &[RuntimeTrackBinding],
) -> (Option<i16>, usize) {
    let mut bound_tracks = Vec::new();
    for binding in bindings {
        let Some(track) = chart.tracks.get(binding.track_index) else {
            continue;
        };
        if track.kind != InstrumentKind::Strings {
            continue;
        }
        let Some(tuning) = binding.runtime_tuning.as_ref() else {
            continue;
        };
        let Ok(open_midi) = tuning.open_midi() else {
            continue;
        };
        let Some(runtime_track) = performance
            .tracks
            .iter()
            .find(|runtime_track| runtime_track.track_index == binding.track_index)
        else {
            continue;
        };
        bound_tracks.push((track, open_midi, runtime_track));
    }
    if bound_tracks.is_empty() {
        return (None, 0);
    }
    let mut best_shift = 0;
    let mut best_count = 0;
    let mut best_distance = i16::MAX;
    for shift in -127_i16..=127 {
        let playable = bound_tracks
            .iter()
            .map(|(track, open_midi, runtime_track)| {
                runtime_track
                    .events
                    .iter()
                    .filter(|event| {
                        let RuntimeTarget::Strings(target) = &event.target else {
                            return false;
                        };
                        let Some(pitch) = shift_midi(target.midi, shift) else {
                            return false;
                        };
                        best_string_fret(pitch, open_midi, track.capo.unwrap_or(0), None).is_some()
                    })
                    .count()
            })
            .sum::<usize>();
        let distance = shift.abs();
        if playable > best_count || (playable == best_count && distance < best_distance) {
            best_count = playable;
            best_shift = shift;
            best_distance = distance;
        }
    }
    (Some(best_shift), best_count)
}

/// Capture score-side and runtime-side setup without mutating either configuration.
///
/// AI_CODE
fn make_binding(
    track_index: usize,
    slot_index: usize,
    track: &ChartTrack,
    slot: &InstrumentSlot,
    overridden: bool,
) -> RuntimeTrackBinding {
    RuntimeTrackBinding {
        track_index,
        slot_index,
        overridden,
        score_tuning: track.tuning.clone(),
        runtime_tuning: slot.tuning.clone(),
        score_kit: track.kit.clone(),
        runtime_kit: slot.kit.clone(),
    }
}

/// Format a binding diagnostic with score requirements and all configured slots.
///
/// AI_CODE
fn binding_issue(
    track_index: usize,
    track: &ChartTrack,
    kind: RuntimeBindingIssueKind,
    reason: String,
    candidate_slot_indices: Vec<usize>,
    slots: &[InstrumentSlot],
) -> RuntimeBindingIssue {
    RuntimeBindingIssue {
        track_index,
        kind,
        message: format!(
            "Score track {track_index} ({}) {}. Expected {}. Available runtime slots: {}.",
            track_identity(track),
            reason,
            expected_instrument_config(track),
            describe_available_slots(slots)
        ),
        candidate_slot_indices,
    }
}

/// Describe a score track using its display name and any stable identity metadata.
///
/// AI_CODE
fn track_identity(track: &ChartTrack) -> String {
    let mut parts = vec![format!("\"{}\"", track.name)];
    if let Some(id) = &track.id {
        parts.push(format!("id={id:?}"));
    }
    if let Some(role) = &track.role {
        parts.push(format!("role={role:?}"));
    }
    parts.join(", ")
}

/// Format the score-side tuning, kit, or voice requirement.
///
/// AI_CODE
fn expected_instrument_config(track: &ChartTrack) -> String {
    match track.kind {
        InstrumentKind::Strings => format!(
            "score tuning {}",
            track
                .tuning
                .as_ref()
                .map_or_else(|| "(missing)".into(), |tuning| tuning.strings.join("-"))
        ),
        InstrumentKind::Percussion => format!(
            "score kit {}",
            track.kit.as_ref().map_or_else(
                || "(missing)".into(),
                |kit| kit
                    .pieces
                    .iter()
                    .map(|piece| piece.name.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        ),
        InstrumentKind::Voice => "voice input".into(),
    }
}

/// Format the runtime input choices included in binding diagnostics.
///
/// AI_CODE
fn describe_available_slots(slots: &[InstrumentSlot]) -> String {
    if slots.is_empty() {
        return "none configured".into();
    }
    slots
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let mut description = format!("#{index} {:?}", slot.kind);
            if let Some(id) = &slot.id {
                description.push_str(&format!(" id={id:?}"));
            }
            if let Some(role) = &slot.role {
                description.push_str(&format!(" role={role:?}"));
            }
            if let Some(device) = &slot.device {
                description.push_str(&format!(" device={device:?}"));
            }
            if let Some(tuning) = &slot.tuning {
                description.push_str(&format!(" tuning={}", tuning.strings.join("-")));
            }
            if let Some(kit) = &slot.kit {
                description.push_str(&format!(
                    " kit={}",
                    kit.pieces
                        .iter()
                        .map(|piece| piece.name.as_str())
                        .collect::<Vec<_>>()
                        .join(",")
                ));
            }
            description
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Return navigation expansion errors for the chart editor's validation report.
///
/// AI_CODE
pub(crate) fn navigation_validation_errors(chart: &Chart) -> Vec<String> {
    let curve = compile_tempo_curve(chart, 1.0)
        .unwrap_or_else(|_| PerformanceTempoCurve::constant(chart.resolution, 1.0));
    expand_timeline(chart, &curve).err().unwrap_or_default()
}

/// Return tempo-curve errors for the chart editor's validation report.
///
/// AI_CODE
pub(crate) fn tempo_curve_validation_errors(chart: &Chart) -> Vec<String> {
    compile_tempo_curve(chart, 1.0).err().unwrap_or_default()
}

/// Expand score navigation markers into finite, ordered source-score spans.
///
/// Markers are applied at interval boundaries. Repeats may be nested; numbered endings
/// are selected by the pass number of the nearest associated repeat. A single D.C. or
/// D.S. jump is supported; if a coda marker exists, the jump's second encounter goes
/// to it. Fine ends playback after the jump when no coda is present.
///
/// AI_CODE
fn expand_timeline(
    chart: &Chart,
    tempo_curve: &PerformanceTempoCurve,
) -> Result<ExpandedTimeline, Vec<String>> {
    let score_end = chart.total_ticks();
    let (repeats, endings, segno_tick, coda_tick, jump_marker, fine_ticks, rehearsal) =
        navigation_structure(chart, score_end)?;

    let mut boundaries = vec![0, score_end];
    for marker in &chart.structure {
        let tick = marker_tick(marker);
        if tick <= score_end {
            boundaries.push(tick);
        }
    }
    boundaries.sort_unstable();
    boundaries.dedup();
    if boundaries.len() < 2 {
        let rehearsal_marks = rehearsal
            .into_iter()
            .filter(|(tick, _)| *tick == 0)
            .map(|(_, label)| RuntimeRehearsalMark {
                label,
                source_tick: 0,
                start_seconds: 0.0,
            })
            .collect();
        return Ok(ExpandedTimeline {
            spans: Vec::new(),
            duration_seconds: 0.0,
            rehearsal_marks,
        });
    }

    let repeat_at_end = repeats
        .iter()
        .map(|repeat| (repeat.end_tick, *repeat))
        .collect::<std::collections::HashMap<_, _>>();
    let mut repeat_passes = std::collections::HashMap::<RepeatRange, u16>::new();
    let mut spans = Vec::new();
    let mut rehearsal_marks = Vec::new();
    let mut performed_seconds = 0.0f32;
    let mut boundary_index = 0usize;
    let mut jump_executed = false;
    let mut coda_taken = false;
    let mut steps = 0usize;

    while boundary_index < boundaries.len() {
        steps += 1;
        if steps > MAX_TIMELINE_INTERVALS {
            return Err(vec![format!(
                "score navigation exceeds the limit of {MAX_TIMELINE_INTERVALS} timeline intervals"
            )]);
        }
        let start = boundaries[boundary_index];

        if let Some(repeat) = repeat_at_end.get(&start).copied() {
            let pass = repeat_passes.entry(repeat).or_insert(1);
            let repeat_again = *pass < repeat.times;
            if repeat_again {
                *pass += 1;
            }
            if repeat_again {
                for nested in repeats.iter().filter(|nested| {
                    **nested != repeat
                        && nested.start_tick >= repeat.start_tick
                        && nested.end_tick <= repeat.end_tick
                }) {
                    repeat_passes.remove(nested);
                }
                boundary_index = boundaries
                    .binary_search(&repeat.start_tick)
                    .expect("repeat start is included in timeline boundaries");
                continue;
            }
        }

        if let Some((_, ending_end)) = endings
            .iter()
            .filter(|ending| start >= ending.start_tick && start < ending.end_tick)
            .filter_map(|ending| {
                let pass = ending_repeat(ending, &repeats)
                    .and_then(|repeat| repeat_passes.get(&repeat).copied())
                    .unwrap_or(1);
                (pass != ending.number).then_some((ending.number, ending.end_tick))
            })
            .min_by_key(|(_, ending_end)| *ending_end)
        {
            boundary_index = boundaries
                .binary_search(&ending_end)
                .expect("ending end is included in timeline boundaries");
            continue;
        }

        if let Some((_, marker)) = jump_marker.as_ref().filter(|(tick, _)| *tick == start) {
            if !jump_executed {
                jump_executed = true;
                repeat_passes.clear();
                let target = match marker {
                    ScoreMarker::DaCapo { .. } => 0,
                    ScoreMarker::DalSegno { .. } => {
                        segno_tick.expect("validated dal segno has a segno target")
                    }
                    _ => unreachable!("only D.C. and D.S. are jump markers"),
                };
                boundary_index = boundaries
                    .binary_search(&target)
                    .expect("navigation target is included in timeline boundaries");
                continue;
            }
            if let Some(target) = coda_tick.filter(|_| !coda_taken) {
                coda_taken = true;
                repeat_passes.clear();
                boundary_index = boundaries
                    .binary_search(&target)
                    .expect("coda target is included in timeline boundaries");
                continue;
            }
        }

        if jump_executed && (!coda_tick.is_some() || coda_taken) && fine_ticks.contains(&start) {
            break;
        }

        for marker in rehearsal.iter().filter(|(tick, _)| *tick == start) {
            rehearsal_marks.push(RuntimeRehearsalMark {
                label: marker.1.clone(),
                source_tick: start,
                start_seconds: performed_seconds,
            });
        }
        if let Some(repeat) = repeats.iter().find(|repeat| repeat.start_tick == start) {
            repeat_passes.entry(*repeat).or_insert(1);
        }

        if boundary_index + 1 == boundaries.len() {
            break;
        }
        let end = boundaries[boundary_index + 1];
        let interval_seconds =
            tempo_curve.seconds_at_tick(end) - tempo_curve.seconds_at_tick(start);
        if interval_seconds > 0.0 {
            spans.push(TimelineSpan {
                source_start_tick: start,
                source_end_tick: end,
                performed_start_seconds: performed_seconds,
            });
            performed_seconds += interval_seconds;
        }
        boundary_index += 1;
    }

    Ok(ExpandedTimeline {
        spans,
        duration_seconds: performed_seconds,
        rehearsal_marks,
    })
}

/// Validate marker structure and pair repeat/ending ranges used by the expander.
///
/// AI_CODE
fn navigation_structure(
    chart: &Chart,
    score_end: u32,
) -> Result<
    (
        Vec<RepeatRange>,
        Vec<EndingRange>,
        Option<u32>,
        Option<u32>,
        Option<(u32, ScoreMarker)>,
        Vec<u32>,
        Vec<(u32, String)>,
    ),
    Vec<String>,
> {
    let mut errors = Vec::new();
    let mut markers = chart.structure.iter().collect::<Vec<_>>();
    markers.sort_by_key(|marker| marker_tick(marker));

    let mut repeats = Vec::new();
    let mut repeat_starts = Vec::new();
    let mut ending_starts = std::collections::HashMap::<u16, u32>::new();
    let mut endings = Vec::new();
    let mut segno = None;
    let mut coda = None;
    let mut jump_marker = None;
    let mut jump_count = 0usize;
    let mut fine_ticks = Vec::new();
    let mut rehearsal = Vec::new();
    for marker in markers {
        let tick = marker_tick(marker);
        if tick > score_end {
            errors.push(format!(
                "score marker at tick {tick} is beyond the end of the score"
            ));
            continue;
        }
        match marker {
            ScoreMarker::RepeatStart { tick } => repeat_starts.push(*tick),
            ScoreMarker::RepeatEnd { tick, times } => {
                if *times < 2 {
                    errors.push(format!("repeat end at tick {tick} must have times >= 2"));
                    continue;
                }
                let start_tick = repeat_starts.pop().unwrap_or(0);
                if start_tick >= *tick {
                    errors.push(format!(
                        "repeat at tick {tick} has an empty or reversed range"
                    ));
                    continue;
                }
                repeats.push(RepeatRange {
                    start_tick,
                    end_tick: *tick,
                    times: *times,
                });
            }
            ScoreMarker::EndingStart { tick, number } => {
                if *number == 0 {
                    errors.push(format!(
                        "numbered ending at tick {tick} must have number >= 1"
                    ));
                }
                if ending_starts.insert(*number, *tick).is_some() {
                    errors.push(format!(
                        "numbered ending {number} starts more than once without a matching end"
                    ));
                }
            }
            ScoreMarker::EndingEnd { tick, number } => {
                let Some(start_tick) = ending_starts.remove(number) else {
                    errors.push(format!(
                        "ending {number} at tick {tick} has no matching start"
                    ));
                    continue;
                };
                if start_tick >= *tick {
                    errors.push(format!("ending {number} has an empty or reversed range"));
                } else {
                    endings.push(EndingRange {
                        start_tick,
                        end_tick: *tick,
                        number: *number,
                    });
                }
            }
            ScoreMarker::Segno { tick } => {
                if segno.replace(*tick).is_some() {
                    errors.push("score contains more than one segno marker".into());
                }
            }
            ScoreMarker::Coda { tick } => {
                if coda.replace(*tick).is_some() {
                    errors.push("score contains more than one coda marker".into());
                }
            }
            ScoreMarker::Fine { tick } => fine_ticks.push(*tick),
            ScoreMarker::DaCapo { tick } | ScoreMarker::DalSegno { tick } => {
                jump_count += 1;
                if jump_marker.is_none() {
                    jump_marker = Some((*tick, marker.clone()));
                }
            }
            ScoreMarker::Rehearsal { tick, label } => rehearsal.push((*tick, label.clone())),
        }
    }
    if let Some(start_tick) = repeat_starts.first() {
        errors.push(format!(
            "repeat start at tick {start_tick} has no matching repeat end"
        ));
    }
    for number in ending_starts.keys() {
        errors.push(format!("ending {number} has no matching ending end"));
    }
    if jump_count > 1 {
        errors.push("score may contain only one D.C. or D.S. navigation instruction".into());
    }
    if let Some((tick, ScoreMarker::DalSegno { .. })) = &jump_marker
        && segno.is_none()
    {
        errors.push(format!("dal segno at tick {tick} has no segno marker"));
    }
    if let Some((tick, _)) = &jump_marker
        && let Some(coda_tick) = coda
        && coda_tick <= *tick
    {
        errors.push(format!(
            "coda at tick {coda_tick} must follow the D.C./D.S. marker at tick {tick}"
        ));
    }
    if let Some((tick, ScoreMarker::DalSegno { .. })) = &jump_marker
        && segno.is_some_and(|segno_tick| segno_tick >= *tick)
    {
        errors.push(format!("segno must precede dal segno at tick {tick}"));
    }
    if fine_ticks.len() > 1 {
        errors.push("score contains more than one fine marker".into());
    }
    if repeats
        .iter()
        .map(|repeat| repeat.start_tick)
        .collect::<std::collections::HashSet<_>>()
        .len()
        != repeats.len()
        || repeats
            .iter()
            .map(|repeat| repeat.end_tick)
            .collect::<std::collections::HashSet<_>>()
            .len()
            != repeats.len()
    {
        errors.push("repeat markers have ambiguous shared start or end ticks".into());
    }
    if repeats.iter().any(|outer| {
        repeats.iter().any(|inner| {
            outer != inner
                && inner.start_tick < outer.start_tick
                && outer.start_tick < inner.end_tick
                && inner.end_tick < outer.end_tick
        })
    }) {
        errors.push("repeat ranges are crossed instead of properly nested".into());
    }
    if endings.iter().any(|left| {
        endings.iter().any(|right| {
            left != right
                && left.start_tick < right.start_tick
                && right.start_tick < left.end_tick
                && left.end_tick < right.end_tick
        })
    }) {
        errors.push("numbered ending ranges overlap or cross".into());
    }
    for ending in &endings {
        match ending_repeat(ending, &repeats) {
            None => errors.push(format!(
                "ending {} at tick {} is not associated with a repeat",
                ending.number, ending.start_tick
            )),
            Some(repeat) if ending.number > repeat.times => errors.push(format!(
                "ending {} at tick {} exceeds its repeat count {}",
                ending.number, ending.start_tick, repeat.times
            )),
            Some(_) => {}
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    repeats.sort_by_key(|repeat| (repeat.start_tick, std::cmp::Reverse(repeat.end_tick)));
    endings.sort_by_key(|ending| ending.start_tick);
    fine_ticks.sort_unstable();
    rehearsal.sort_by_key(|(tick, _)| *tick);
    Ok((
        repeats,
        endings,
        segno,
        coda,
        jump_marker,
        fine_ticks,
        rehearsal,
    ))
}

/// Return a numbered ending's nearest repeat section, if one is structurally adjacent.
///
/// AI_CODE
fn ending_repeat(ending: &EndingRange, repeats: &[RepeatRange]) -> Option<RepeatRange> {
    repeats
        .iter()
        .copied()
        .filter(|repeat| repeat.start_tick <= ending.start_tick)
        .filter(|repeat| {
            (ending.start_tick < repeat.end_tick && ending.end_tick <= repeat.end_tick)
                || ending.start_tick == repeat.end_tick
        })
        .min_by_key(|repeat| repeat.end_tick.abs_diff(ending.start_tick))
}

/// Read a marker's score tick.
///
/// AI_CODE
fn marker_tick(marker: &ScoreMarker) -> u32 {
    match marker {
        ScoreMarker::RepeatStart { tick }
        | ScoreMarker::RepeatEnd { tick, .. }
        | ScoreMarker::EndingStart { tick, .. }
        | ScoreMarker::EndingEnd { tick, .. }
        | ScoreMarker::Segno { tick }
        | ScoreMarker::Coda { tick }
        | ScoreMarker::Fine { tick }
        | ScoreMarker::DaCapo { tick }
        | ScoreMarker::DalSegno { tick }
        | ScoreMarker::Rehearsal { tick, .. } => *tick,
    }
}

/// Replicate score events into every performed occurrence, suppressing tie continuations
/// only when their tied predecessor is also inside the same contiguous occurrence.
///
/// AI_CODE
fn expand_runtime_events(
    chart: &Chart,
    track_index: usize,
    events: Vec<RuntimeEvent>,
    spans: &[TimelineSpan],
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimeEvent> {
    let Some(track) = chart.tracks.get(track_index) else {
        return Vec::new();
    };
    let mut expanded = Vec::new();
    for mut runtime_event in events {
        let Some((source_events, note_index)) =
            source_events_for_location(track, &runtime_event.source.location)
        else {
            continue;
        };
        let source_event = &source_events[note_index];
        let tie_relations = &track.ties;
        let tied_duration =
            tie_chain_duration_ticks(track, source_events, note_index, chart.resolution);
        let grace_principal = source_event
            .grace
            .as_ref()
            .and_then(|grace| grace.principal.as_deref())
            .and_then(|principal_id| find_track_event(track, principal_id));

        for span in spans {
            let (start_tick, duration_ticks) = if let Some(principal) = grace_principal {
                if principal.start < span.source_start_tick
                    || principal.start >= span.source_end_tick
                {
                    continue;
                }
                let principal_ticks = principal.duration_ticks(chart.resolution).max(1);
                let grace_ticks = (principal_ticks / 8).max(1);
                (
                    principal
                        .start
                        .saturating_sub(grace_ticks)
                        .max(span.source_start_tick),
                    grace_ticks.min(
                        principal.start.saturating_sub(
                            principal
                                .start
                                .saturating_sub(grace_ticks)
                                .max(span.source_start_tick),
                        ),
                    ),
                )
            } else {
                if source_event.start < span.source_start_tick
                    || source_event.start >= span.source_end_tick
                {
                    continue;
                }
                if is_tie_continuation(track, source_events, note_index, span) {
                    continue;
                }
                (source_event.start, tied_duration)
            };
            if duration_ticks == 0 {
                continue;
            }
            let end_tick = start_tick
                .saturating_add(duration_ticks)
                .min(span.source_end_tick);
            let span_offset = tempo_curve.seconds_at_tick(span.source_start_tick);
            let performed_start = span.performed_start_seconds
                + tempo_curve.seconds_at_tick(start_tick)
                - span_offset;
            let performed_end =
                span.performed_start_seconds + tempo_curve.seconds_at_tick(end_tick) - span_offset;
            runtime_event.start_seconds = performed_start;
            runtime_event.duration_seconds = (performed_end - performed_start).max(0.0);
            runtime_event.expressive_level = expressive_level_at_tick(chart, start_tick);
            expanded.push(runtime_event.clone());
        }
    }
    expanded
}

/// Return the authored event list and index described by a source location.
///
/// AI_CODE
fn source_events_for_location<'a>(
    track: &'a ChartTrack,
    location: &SourceLocation,
) -> Option<(&'a [ChartEvent], usize)> {
    match *location {
        SourceLocation::TrackNote { note_index } => Some((track.notes.as_slice(), note_index)),
        SourceLocation::PhraseNote {
            phrase_index,
            note_index,
        } => Some((
            track.phrases.get(phrase_index)?.notes.as_slice(),
            note_index,
        )),
        SourceLocation::VersePhraseNote {
            verse_index,
            phrase_index,
            note_index,
        } => Some((
            track
                .lyric_verses
                .get(verse_index)?
                .phrases
                .get(phrase_index)?
                .notes
                .as_slice(),
            note_index,
        )),
    }
    .filter(|(events, index)| *index < events.len())
}

/// Resolve a tie chain using stable-ID relations, with legacy adjacent `tied` flags as
/// the fallback. The return value is the total duration in score ticks.
///
/// AI_CODE
fn tie_chain_duration_ticks(
    track: &ChartTrack,
    events: &[ChartEvent],
    index: usize,
    resolution: u32,
) -> u32 {
    let mut duration = events[index].duration_ticks(resolution);
    let mut current = &events[index];
    let mut seen = std::collections::HashSet::new();
    if let Some(id) = &current.id {
        seen.insert(id.clone());
    }
    for _ in 0..track_events(track).len() {
        let Some(next) = tied_successor(track, events, index, current) else {
            break;
        };
        if next.id.as_ref().is_some_and(|id| !seen.insert(id.clone())) {
            break;
        }
        duration = duration.saturating_add(next.duration_ticks(resolution));
        current = next;
    }
    duration
}

/// Return the event that continues a tie from `index`, if present and compatible.
///
/// AI_CODE
fn tied_successor<'a>(
    track: &'a ChartTrack,
    local_events: &'a [ChartEvent],
    original_index: usize,
    current: &'a ChartEvent,
) -> Option<&'a ChartEvent> {
    let explicit = current.id.as_deref().and_then(|id| {
        track
            .ties
            .iter()
            .find(|relation| relation.from == id)
            .and_then(|relation| find_track_event(track, &relation.to))
    });
    explicit.or_else(|| {
        let next = local_events.get(original_index + 1)?;
        (current.tied && tie_content_matches(current, next)).then_some(next)
    })
}

/// True if an authored event continues a tie whose predecessor is performed earlier in
/// the same timeline span.
///
/// AI_CODE
fn is_tie_continuation(
    track: &ChartTrack,
    events: &[ChartEvent],
    index: usize,
    span: &TimelineSpan,
) -> bool {
    let Some(event) = events.get(index) else {
        return false;
    };
    let Some(event_id) = event.id.as_deref() else {
        return index > 0
            && events[index - 1].start >= span.source_start_tick
            && events[index - 1].start < event.start
            && tied_successor(track, events, index - 1, &events[index - 1])
                .is_some_and(|next| std::ptr::eq(next, event));
    };
    track.ties.iter().any(|relation| {
        relation.to == event_id
            && find_track_event(track, &relation.from).is_some_and(|previous| {
                previous.start >= span.source_start_tick && previous.start < event.start
            })
    }) || events.iter().enumerate().any(|(previous, candidate)| {
        candidate.start >= span.source_start_tick
            && candidate.start < event.start
            && tied_successor(track, events, previous, candidate)
                .is_some_and(|next| std::ptr::eq(next, event))
    })
}

/// Look up an authored event ID anywhere on a score track, including vocal phrases.
///
/// AI_CODE
fn find_track_event<'a>(track: &'a ChartTrack, event_id: &str) -> Option<&'a ChartEvent> {
    track
        .notes
        .iter()
        .chain(track.phrases.iter().flat_map(|phrase| &phrase.notes))
        .chain(
            track
                .lyric_verses
                .iter()
                .flat_map(|verse| &verse.phrases)
                .flat_map(|phrase| &phrase.notes),
        )
        .find(|event| event.id.as_deref() == Some(event_id))
}

/// Return every event on a track for bounded tie traversal.
///
/// AI_CODE
fn track_events(track: &ChartTrack) -> Vec<&ChartEvent> {
    track
        .notes
        .iter()
        .chain(track.phrases.iter().flat_map(|phrase| &phrase.notes))
        .chain(
            track
                .lyric_verses
                .iter()
                .flat_map(|verse| &verse.phrases)
                .flat_map(|phrase| &phrase.notes),
        )
        .collect()
}

/// Compile score phrase, vocal-lyric, and star-power ranges into every performed span.
///
/// AI_CODE
fn compile_phrase_spans(
    chart: &Chart,
    spans: &[TimelineSpan],
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimePhraseSpan> {
    let mut runtime_phrases = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        for phrase in &track.phrases {
            push_phrase_span(
                spans,
                tempo_curve,
                track_index,
                phrase.start,
                phrase.duration_ticks,
                RuntimePhraseKind::Vocal {
                    text: phrase.text.clone(),
                },
                &mut runtime_phrases,
            );
        }
        for phrase in &track.star_power_phrases {
            push_phrase_span(
                spans,
                tempo_curve,
                track_index,
                phrase.start,
                phrase.duration_ticks,
                RuntimePhraseKind::StarPower,
                &mut runtime_phrases,
            );
        }
        for verse in &track.lyric_verses {
            for phrase in &verse.phrases {
                push_phrase_span(
                    spans,
                    tempo_curve,
                    track_index,
                    phrase.start,
                    phrase.duration_ticks,
                    RuntimePhraseKind::Lyric {
                        verse: verse.number,
                        text: phrase.text.clone(),
                    },
                    &mut runtime_phrases,
                );
            }
        }
    }
    runtime_phrases.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
    runtime_phrases
}

/// Add the intersection of one score phrase with each performed source span.
///
/// AI_CODE
fn push_phrase_span(
    spans: &[TimelineSpan],
    tempo_curve: &PerformanceTempoCurve,
    track_index: usize,
    source_start: u32,
    duration_ticks: u32,
    kind: RuntimePhraseKind,
    output: &mut Vec<RuntimePhraseSpan>,
) {
    let source_end = source_start.saturating_add(duration_ticks);
    for span in spans {
        let start = source_start.max(span.source_start_tick);
        let end = source_end.min(span.source_end_tick);
        if start >= end {
            continue;
        }
        let span_offset = tempo_curve.seconds_at_tick(span.source_start_tick);
        let performed_start =
            span.performed_start_seconds + tempo_curve.seconds_at_tick(start) - span_offset;
        let performed_end =
            span.performed_start_seconds + tempo_curve.seconds_at_tick(end) - span_offset;
        output.push(RuntimePhraseSpan {
            track_index,
            start_seconds: performed_start,
            duration_seconds: performed_end - performed_start,
            kind: kind.clone(),
        });
    }
}

/// Compile dynamic expression ranges into every performed occurrence.
///
/// AI_CODE
fn compile_expression_spans(
    chart: &Chart,
    spans: &[TimelineSpan],
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimeExpressionSpan> {
    let mut output = Vec::new();
    for expression in &chart.expressions {
        let (source_start, duration_ticks, kind) = match expression {
            ScoreExpression::Crescendo {
                start,
                duration_ticks,
            } => (*start, *duration_ticks, RuntimeExpressionKind::Crescendo),
            ScoreExpression::Diminuendo {
                start,
                duration_ticks,
            } => (*start, *duration_ticks, RuntimeExpressionKind::Diminuendo),
            ScoreExpression::Accelerando { .. } | ScoreExpression::Ritardando { .. } => continue,
        };
        let source_end = source_start.saturating_add(duration_ticks);
        for span in spans {
            let start = source_start.max(span.source_start_tick);
            let end = source_end.min(span.source_end_tick);
            if start >= end {
                continue;
            }
            let span_offset = tempo_curve.seconds_at_tick(span.source_start_tick);
            let performed_start =
                span.performed_start_seconds + tempo_curve.seconds_at_tick(start) - span_offset;
            let performed_end =
                span.performed_start_seconds + tempo_curve.seconds_at_tick(end) - span_offset;
            output.push(RuntimeExpressionSpan {
                start_seconds: performed_start,
                duration_seconds: performed_end - performed_start,
                kind,
            });
        }
    }
    output.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
    output
}

/// Return the normalized crescendo/diminuendo level at a score tick, if any applies.
///
/// AI_CODE
fn expressive_level_at_tick(chart: &Chart, tick: u32) -> Option<f32> {
    chart
        .expressions
        .iter()
        .filter_map(|expression| {
            let (start, duration, is_crescendo) = match expression {
                ScoreExpression::Crescendo {
                    start,
                    duration_ticks,
                } => (*start, *duration_ticks, true),
                ScoreExpression::Diminuendo {
                    start,
                    duration_ticks,
                } => (*start, *duration_ticks, false),
                ScoreExpression::Accelerando { .. } | ScoreExpression::Ritardando { .. } => {
                    return None;
                }
            };
            let end = start.saturating_add(duration);
            if duration == 0 || tick < start || tick > end {
                return None;
            }
            let progress = (tick - start) as f32 / duration as f32;
            Some(if is_crescendo {
                progress
            } else {
                1.0 - progress
            })
        })
        .last()
}

/// Shift pitched runtime targets and rebuild string/fret positions without touching the
/// authored chart. Percussion kit triggers are device mappings, not score pitches.
///
/// AI_CODE
fn apply_transposition(
    chart: &Chart,
    track_index: usize,
    events: Vec<RuntimeEvent>,
    semitones: i16,
    warnings: &mut Vec<PerformanceWarning>,
) -> Vec<RuntimeEvent> {
    if semitones == 0 {
        return events;
    }
    let Some(track) = chart.tracks.get(track_index) else {
        return Vec::new();
    };
    let mut transposed = Vec::with_capacity(events.len());
    for mut event in events {
        match &mut event.target {
            RuntimeTarget::Percussion(_) => transposed.push(event),
            RuntimeTarget::Voice(target) => {
                let Some(midi) = shift_midi(target.midi, semitones) else {
                    warnings.push(PerformanceWarning {
                        message: format!(
                            "transposition moves vocal target outside MIDI range: {} semitones",
                            semitones
                        ),
                        source: Some(event.source),
                    });
                    continue;
                };
                target.midi = midi;
                target.frequency_hz = midi_to_frequency(midi);
                transposed.push(event);
            }
            RuntimeTarget::Strings(target) => {
                let Some(midi) = shift_midi(target.midi, semitones) else {
                    warnings.push(PerformanceWarning {
                        message: format!(
                            "transposition moves string target outside MIDI range: {} semitones",
                            semitones
                        ),
                        source: Some(event.source),
                    });
                    continue;
                };
                let Some(tuning) = track.tuning.as_ref() else {
                    warnings.push(PerformanceWarning {
                        message: "cannot transpose string target without a track tuning".into(),
                        source: Some(event.source),
                    });
                    continue;
                };
                let Ok(open_midi) = tuning.open_midi() else {
                    warnings.push(PerformanceWarning {
                        message: "cannot transpose string target with an invalid track tuning"
                            .into(),
                        source: Some(event.source),
                    });
                    continue;
                };
                let Some((string, fret)) = best_string_fret(
                    midi,
                    &open_midi,
                    track.capo.unwrap_or(0),
                    Some(target.string),
                ) else {
                    warnings.push(PerformanceWarning {
                        message: format!(
                            "transposed string target {} is unplayable with the track tuning",
                            midi_note_name(midi)
                        ),
                        source: Some(event.source),
                    });
                    continue;
                };
                if let RuntimeInputRule::Strings {
                    motion: Some(motion),
                    ..
                } = &mut event.rule
                {
                    let Some(motion_target) = shift_midi(motion.target, semitones) else {
                        warnings.push(PerformanceWarning {
                            message: "transposition moves pitch-motion target outside MIDI range"
                                .into(),
                            source: Some(event.source),
                        });
                        continue;
                    };
                    motion.target = motion_target;
                }
                target.midi = midi;
                target.note_name = midi_note_name(midi);
                target.frequency_hz = midi_to_frequency(midi);
                target.string = string;
                target.fret = fret;
                transposed.push(event);
            }
        }
    }
    transposed
}

/// Apply a semitone shift only when the result remains in the MIDI note range.
///
/// AI_CODE
fn shift_midi(midi: u8, semitones: i16) -> Option<u8> {
    let shifted = i16::from(midi) + semitones;
    if !(0..=127).contains(&shifted) {
        return None;
    }
    u8::try_from(shifted).ok()
}

/// Build the source reference for one authored score event.
///
/// AI_CODE
fn source_ref(track_index: usize, location: SourceLocation, event: &ChartEvent) -> SourceRef {
    SourceRef {
        track_index,
        location,
        event_id: event.id.clone(),
    }
}

/// True when `events[index]` continues the tie begun by the previous event, meaning the
/// chain start already emitted one sustained runtime event covering it.
///
/// AI_CODE
/// Absolute start time and sustain duration in seconds for `events[index]`, following
/// the tie chain forward and walking the tempo map for both endpoints.
///
/// AI_CODE
fn event_window(
    chart: &Chart,
    events: &[ChartEvent],
    index: usize,
    tempo_curve: &PerformanceTempoCurve,
) -> (f32, f32) {
    let duration_ticks = resolved_duration_ticks(events, index, chart.resolution);
    let start = tempo_curve.seconds_at_tick(events[index].start);
    let end = tempo_curve.seconds_at_tick(events[index].start.saturating_add(duration_ticks));
    (start, end - start)
}

/// Compile a strings track's pitched events into string/fret runtime targets.
///
/// AI_CODE
fn compile_strings_track(
    chart: &Chart,
    track: &ChartTrack,
    track_index: usize,
    warnings: &mut Vec<PerformanceWarning>,
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimeEvent> {
    let Some(tuning) = track.tuning.as_ref() else {
        warnings.push(PerformanceWarning {
            message: format!("strings track \"{}\" has no tuning; skipping", track.name),
            source: None,
        });
        return Vec::new();
    };
    let open_midi = match tuning.open_midi() {
        Ok(open_midi) => open_midi,
        Err(error) => {
            warnings.push(PerformanceWarning {
                message: format!(
                    "strings track \"{}\" has an invalid tuning: {error}",
                    track.name
                ),
                source: None,
            });
            return Vec::new();
        }
    };
    let mut events = Vec::new();
    for (index, event) in track.notes.iter().enumerate() {
        let location = SourceLocation::TrackNote { note_index: index };
        let NoteContent::Pitched { note, .. } = &event.content else {
            if let NoteContent::Percussive { piece } = &event.content {
                warnings.push(PerformanceWarning {
                    message: format!(
                        "strings track \"{}\" has percussive event \"{piece}\"; skipping",
                        track.name
                    ),
                    source: Some(source_ref(track_index, location, event)),
                });
            }
            continue; // Rests stay as intentional gaps in the runtime timeline.
        };
        let hints = event.performance.as_ref();
        let preferred_string = hints.and_then(|hints| hints.preferred_string);
        let preferred_fret = hints.and_then(|hints| hints.preferred_fret);
        let Some((string, fret)) = resolve_string_fret(
            *note,
            &open_midi,
            track.capo.unwrap_or(0),
            preferred_string,
            preferred_fret,
        ) else {
            warnings.push(PerformanceWarning {
                message: format!(
                    "strings track \"{}\" has unplayable note {}; skipping",
                    track.name,
                    midi_note_name(*note)
                ),
                source: Some(source_ref(track_index, location, event)),
            });
            continue;
        };
        if preferred_string.is_some_and(|preferred| preferred != string)
            || preferred_fret.is_some_and(|preferred| preferred != fret)
        {
            warnings.push(PerformanceWarning {
                message: format!(
                    "strings track \"{}\" cannot honor the preferred string/fret; using string {string}, fret {fret}",
                    track.name
                ),
                source: Some(source_ref(track_index, location, event)),
            });
        }
        let (start_seconds, duration_seconds) =
            event_window(chart, &track.notes, index, tempo_curve);
        events.push(RuntimeEvent {
            start_seconds,
            duration_seconds,
            target: RuntimeTarget::Strings(StringTarget {
                midi: *note,
                note_name: midi_note_name(*note),
                frequency_hz: midi_to_frequency(*note),
                string,
                fret,
            }),
            rule: RuntimeInputRule::Strings {
                attack: hints
                    .and_then(|hints| hints.attack)
                    .unwrap_or(NoteAttack::Pluck),
                transition: hints.and_then(|hints| hints.transition),
                bend: hints.and_then(|hints| hints.bend.clone()),
                motion: hints.and_then(|hints| hints.motion.clone()),
                harmonic: hints.and_then(|hints| hints.harmonic),
                palm_mute: hints.is_some_and(|hints| hints.palm_mute),
                vibrato: hints.and_then(|hints| hints.vibrato),
            },
            grace: event.grace.as_ref().map(|grace| grace.kind),
            dynamic: event.dynamic,
            articulations: event.articulations.clone(),
            expressive_level: None,
            difficulty: hints.and_then(|hints| hints.difficulty),
            required: hints.and_then(|hints| hints.required).unwrap_or(true),
            chord: event.chord.clone(),
            slurred_from_previous: false,
            source: source_ref(track_index, location, event),
        });
    }
    events
}

/// Compile a percussion track's events into piece/lane runtime targets.
///
/// AI_CODE
fn compile_percussion_track(
    chart: &Chart,
    track: &ChartTrack,
    track_index: usize,
    warnings: &mut Vec<PerformanceWarning>,
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimeEvent> {
    let Some(kit) = track.kit.as_ref() else {
        warnings.push(PerformanceWarning {
            message: format!("percussion track \"{}\" has no kit; skipping", track.name),
            source: None,
        });
        return Vec::new();
    };
    let mut events = Vec::new();
    for (index, event) in track.notes.iter().enumerate() {
        let location = SourceLocation::TrackNote { note_index: index };
        let NoteContent::Percussive { piece } = &event.content else {
            if let NoteContent::Pitched { note, .. } = &event.content {
                warnings.push(PerformanceWarning {
                    message: format!(
                        "percussion track \"{}\" has pitched event {}; skipping",
                        track.name,
                        midi_note_name(*note)
                    ),
                    source: Some(source_ref(track_index, location, event)),
                });
            }
            continue; // Rests stay as intentional gaps in the runtime timeline.
        };
        let Some(kit_piece) = kit.piece(piece) else {
            warnings.push(PerformanceWarning {
                message: format!(
                    "percussion track \"{}\" references unknown piece \"{piece}\"; skipping",
                    track.name
                ),
                source: Some(source_ref(track_index, location, event)),
            });
            continue;
        };
        let hints = event.performance.as_ref();
        if let Some(target) = hints
            .into_iter()
            .flat_map(|hints| hints.roll.iter().chain(hints.droll.iter()))
            .find(|target| kit.piece(target).is_none())
        {
            warnings.push(PerformanceWarning {
                message: format!(
                    "percussion track \"{}\" roll targets unknown piece \"{target}\"; skipping",
                    track.name
                ),
                source: Some(source_ref(track_index, location, event)),
            });
            continue;
        }
        let lane = hints.and_then(|hints| hints.lane);
        let lane = match lane {
            Some(lane) if lane >= kit.lanes => {
                warnings.push(PerformanceWarning {
                    message: format!(
                        "percussion lane hint {lane} is outside the track kit's {} lanes; using the kit lane",
                        kit.lanes
                    ),
                    source: Some(source_ref(track_index, location, event)),
                });
                kit_piece.lane
            }
            Some(_) if kit_piece.lane_span.is_some() => {
                warnings.push(PerformanceWarning {
                    message: format!(
                        "percussion lane hint cannot override lane-spanning piece \"{piece}\""
                    ),
                    source: Some(source_ref(track_index, location, event)),
                });
                kit_piece.lane
            }
            Some(lane) => Some(lane),
            None => kit_piece.lane,
        };
        let (start_seconds, duration_seconds) =
            event_window(chart, &track.notes, index, tempo_curve);
        events.push(RuntimeEvent {
            start_seconds,
            duration_seconds,
            target: RuntimeTarget::Percussion(PercussionTarget {
                piece: piece.clone(),
                lane,
                lane_span: kit_piece.lane_span.clone(),
                symbol: kit_piece.symbol.clone(),
            }),
            rule: RuntimeInputRule::Percussion {
                dynamics: hints
                    .and_then(|hints| hints.percussion_dynamics)
                    .unwrap_or(NoteDynamics::Normal),
                roll: hints.and_then(|hints| hints.roll.clone()),
                droll: hints.and_then(|hints| hints.droll.clone()),
                grace: hints.and_then(|hints| hints.percussion_grace),
                technique: hints.and_then(|hints| hints.percussion_technique),
                sticking: hints.and_then(|hints| hints.sticking),
                hi_hat: hints.and_then(|hints| hints.hi_hat),
            },
            grace: event.grace.as_ref().map(|grace| grace.kind),
            dynamic: event.dynamic,
            articulations: event.articulations.clone(),
            expressive_level: None,
            difficulty: hints.and_then(|hints| hints.difficulty),
            required: hints.and_then(|hints| hints.required).unwrap_or(true),
            chord: event.chord.clone(),
            slurred_from_previous: false,
            source: source_ref(track_index, location, event),
        });
    }
    events
}

/// Compile a voice track into sung-pitch runtime targets: plain track notes carry no
/// lyric, while phrase notes carry their owning phrase's text.
///
/// AI_CODE
fn compile_voice_track(
    chart: &Chart,
    track: &ChartTrack,
    track_index: usize,
    warnings: &mut Vec<PerformanceWarning>,
    tempo_curve: &PerformanceTempoCurve,
) -> Vec<RuntimeEvent> {
    let mut events = Vec::new();
    for index in 0..track.notes.len() {
        let location = SourceLocation::TrackNote { note_index: index };
        push_vocal_event(
            chart,
            &track.notes,
            index,
            track_index,
            location,
            None,
            &track.name,
            tempo_curve,
            &mut events,
            warnings,
        );
    }
    for (phrase_index, phrase) in track.phrases.iter().enumerate() {
        for note_index in 0..phrase.notes.len() {
            let location = SourceLocation::PhraseNote {
                phrase_index,
                note_index,
            };
            push_vocal_event(
                chart,
                &phrase.notes,
                note_index,
                track_index,
                location,
                Some(phrase),
                &track.name,
                tempo_curve,
                &mut events,
                warnings,
            );
        }
    }
    for (verse_index, verse) in track.lyric_verses.iter().enumerate() {
        for (phrase_index, phrase) in verse.phrases.iter().enumerate() {
            for note_index in 0..phrase.notes.len() {
                let location = SourceLocation::VersePhraseNote {
                    verse_index,
                    phrase_index,
                    note_index,
                };
                push_vocal_event(
                    chart,
                    &phrase.notes,
                    note_index,
                    track_index,
                    location,
                    Some(phrase),
                    &track.name,
                    tempo_curve,
                    &mut events,
                    warnings,
                );
            }
        }
    }
    events
}

/// Append one vocal runtime event for `notes[index]` if it is a playable pitched note,
/// warning on percussive content and skipping rests and tie continuations.
///
/// AI_CODE
#[allow(clippy::too_many_arguments)]
fn push_vocal_event(
    chart: &Chart,
    notes: &[ChartEvent],
    index: usize,
    track_index: usize,
    location: SourceLocation,
    phrase: Option<&VocalPhrase>,
    track_name: &str,
    tempo_curve: &PerformanceTempoCurve,
    events: &mut Vec<RuntimeEvent>,
    warnings: &mut Vec<PerformanceWarning>,
) {
    let event = &notes[index];
    let NoteContent::Pitched { note, .. } = &event.content else {
        if let NoteContent::Percussive { piece } = &event.content {
            warnings.push(PerformanceWarning {
                message: format!(
                    "voice track \"{track_name}\" has percussive event \"{piece}\"; skipping"
                ),
                source: Some(source_ref(track_index, location, event)),
            });
        }
        return; // Rests stay as intentional gaps in the runtime timeline.
    };
    let (start_seconds, duration_seconds) = event_window(chart, notes, index, tempo_curve);
    events.push(RuntimeEvent {
        start_seconds,
        duration_seconds,
        target: RuntimeTarget::Voice(VocalTarget {
            midi: *note,
            frequency_hz: midi_to_frequency(*note),
            lyric: phrase.map(|phrase| phrase.text.clone()),
            syllable: phrase.and_then(|phrase| phrase.syllable),
            melisma: phrase.is_some_and(|phrase| phrase.melisma),
            hyphen_after: phrase.is_some_and(|phrase| phrase.hyphen_after),
            breath_after: phrase.is_some_and(|phrase| phrase.breath_after),
        }),
        rule: RuntimeInputRule::Voice,
        grace: event.grace.as_ref().map(|grace| grace.kind),
        dynamic: event.dynamic,
        articulations: event.articulations.clone(),
        expressive_level: None,
        difficulty: event
            .performance
            .as_ref()
            .and_then(|hints| hints.difficulty),
        required: event
            .performance
            .as_ref()
            .and_then(|hints| hints.required)
            .unwrap_or(true),
        chord: event.chord.clone(),
        slurred_from_previous: false,
        source: source_ref(track_index, location, event),
    });
}

/// Strings compile: absolute times across a tempo change, hinted string/fret selection,
/// tie-chain merging, rest gaps, and unplayable-note warnings with source references.
///
/// AI_CODE
#[test]
fn compiles_strings_track_into_timed_targets_with_source_refs() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Runtime", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }, { "start": 1920, "bpm": 60.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "id": "n1", "start": 0, "length": 4, "note": "E1" },
                { "start": 960, "length": 4, "rest": true },
                { "id": "n2", "start": 1920, "length": 4, "note": "A1", "tied": true,
                  "performance": {
                    "preferred_string": 1, "attack": "tap",
                    "harmonic": "pinch", "palm_mute": true, "vibrato": "wide"
                  } },
                { "id": "n3", "start": 2880, "length": 4, "note": "A1" },
                { "id": "n4", "start": 3840, "length": 4, "note": "C0" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    assert_eq!(performance.title, "Runtime");
    assert!((performance.duration_seconds - 4.0).abs() < 1e-4);
    assert_eq!(performance.tracks.len(), 1);
    let track = &performance.tracks[0];
    assert_eq!(
        (track.track_index, track.kind),
        (0, InstrumentKind::Strings)
    );
    // Rest, tie continuation, and unplayable note emit no runtime events.
    assert_eq!(track.events.len(), 2);

    let first = &track.events[0];
    assert_eq!(first.start_seconds, 0.0);
    assert!((first.duration_seconds - 0.5).abs() < 1e-4);
    let RuntimeTarget::Strings(target) = &first.target else {
        panic!("expected a string target");
    };
    assert_eq!((target.midi, target.string, target.fret), (28, 0, 0));
    assert_eq!(target.note_name, "E1");
    assert_eq!(first.source.event_id.as_deref(), Some("n1"));
    assert_eq!(
        first.source.location,
        SourceLocation::TrackNote { note_index: 0 }
    );

    // The tied pair compiles to one sustained event at the chain start, timed at 60 BPM.
    let tied = &track.events[1];
    assert!((tied.start_seconds - 1.0).abs() < 1e-4);
    assert!((tied.duration_seconds - 2.0).abs() < 1e-4);
    let RuntimeTarget::Strings(target) = &tied.target else {
        panic!("expected a string target");
    };
    assert_eq!((target.string, target.fret), (1, 0));
    assert_eq!(tied.source.event_id.as_deref(), Some("n2"));
    let RuntimeInputRule::Strings {
        attack,
        transition,
        harmonic,
        palm_mute,
        vibrato,
        ..
    } = &tied.rule
    else {
        panic!("expected a strings input rule");
    };
    assert_eq!(*attack, NoteAttack::Tap);
    assert!(transition.is_none());
    assert_eq!(*harmonic, Some(HarmonicKind::Pinch));
    assert!(*palm_mute);
    assert_eq!(*vibrato, Some(VibratoKind::Wide));

    assert_eq!(performance.warnings.len(), 1);
    let warning = &performance.warnings[0];
    assert!(
        warning.message.contains("unplayable"),
        "{}",
        warning.message
    );
    let source = warning.source.as_ref().unwrap();
    assert_eq!(source.event_id.as_deref(), Some("n4"));
    assert_eq!(source.location, SourceLocation::TrackNote { note_index: 4 });
}

/// String/fret preferences, difficulty metadata, and required/optional state compile with
/// deterministic fallbacks when a preference cannot be used.
///
/// AI_CODE
#[test]
fn applies_string_preferences_and_required_difficulty_hints() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "String hints", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "slurs": [{ "from": "paired", "to": "fret-only" }],
            "notes": [
                { "id": "paired", "start": 0, "length": 4, "note": "E2",
                  "performance": {
                    "preferred_string": 1, "preferred_fret": 7,
                    "difficulty": "hard", "required": false
                  } },
                { "id": "fret-only", "start": 960, "length": 4, "note": "F2",
                  "performance": { "preferred_fret": 8 } },
                { "id": "fallback", "start": 1920, "length": 4, "note": "G2",
                  "performance": { "preferred_string": 99 } },
                { "id": "fret-fallback", "start": 2880, "length": 4, "note": "F2",
                  "performance": { "preferred_string": 99, "preferred_fret": 8 } }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let events = &performance.tracks[0].events;
    assert_eq!(events.len(), 4);
    let targets = events
        .iter()
        .map(|event| match &event.target {
            RuntimeTarget::Strings(target) => (target.string, target.fret),
            _ => panic!("expected strings target"),
        })
        .collect::<Vec<_>>();
    assert_eq!(targets, vec![(1, 7), (1, 8), (0, 15), (1, 8)]);
    assert_eq!(events[0].difficulty, Some(PerformanceDifficulty::Hard));
    assert!(!events[0].required);
    assert_eq!(events[1].difficulty, None);
    assert!(events[1].required);
    assert!(events[1].slurred_from_previous);
    assert!(performance.warnings.iter().any(|warning| {
        warning
            .message
            .contains("cannot honor the preferred string/fret")
            && warning
                .source
                .as_ref()
                .and_then(|source| source.event_id.as_deref())
                == Some("fallback")
    }));
}

/// Percussion compile: kit pieces resolve to lanes with roll/dynamics input rules, and
/// unknown pieces are skipped with a source-referenced warning.
///
/// AI_CODE
#[test]
fn compiles_percussion_lanes_and_flags_unknown_pieces() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Runtime", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Drums", "kind": "percussion",
            "kit": { "lanes": 4, "pieces": [
                { "name": "kick", "trigger": "pad", "lane_span": "amber" },
                { "name": "snare", "trigger": "pad", "lane": 1 }
            ] },
            "notes": [
                { "id": "p1", "start": 0, "length": 4, "piece": "snare",
                  "performance": {
                    "roll": "snare", "percussion_dynamics": "accent",
                    "percussion_grace": "flam", "percussion_technique": "buzz",
                    "sticking": "right", "hi_hat": "closed"
                  } },
                { "id": "p2", "start": 960, "length": 4, "piece": "kick" },
                { "id": "p3", "start": 1920, "length": 4, "piece": "gong" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let track = &performance.tracks[0];
    assert_eq!(track.events.len(), 2);

    let snare = &track.events[0];
    let RuntimeTarget::Percussion(target) = &snare.target else {
        panic!("expected a percussion target");
    };
    assert_eq!((target.piece.as_str(), target.lane), ("snare", Some(1)));
    let RuntimeInputRule::Percussion {
        dynamics,
        roll,
        droll,
        grace,
        technique,
        sticking,
        hi_hat,
    } = &snare.rule
    else {
        panic!("expected a percussion input rule");
    };
    assert_eq!(*dynamics, NoteDynamics::Accent);
    assert_eq!((roll.as_deref(), droll.as_deref()), (Some("snare"), None));
    assert_eq!(*grace, Some(PercussionGrace::Flam));
    assert_eq!(*technique, Some(PercussionTechnique::Buzz));
    assert_eq!(*sticking, Some(Sticking::Right));
    assert_eq!(*hi_hat, Some(HiHatState::Closed));

    let kick = &track.events[1];
    let RuntimeTarget::Percussion(target) = &kick.target else {
        panic!("expected a percussion target");
    };
    assert_eq!(
        (target.lane, target.lane_span.as_deref()),
        (None, Some("amber"))
    );
    assert!((kick.start_seconds - 0.5).abs() < 1e-4);

    assert_eq!(performance.warnings.len(), 1);
    let warning = &performance.warnings[0];
    assert!(warning.message.contains("gong"), "{}", warning.message);
    assert_eq!(
        warning.source.as_ref().unwrap().event_id.as_deref(),
        Some("p3")
    );
}

/// A valid lane hint overrides the kit lane; invalid overrides fall back explicitly.
///
/// AI_CODE
#[test]
fn applies_percussion_lane_difficulty_and_required_hints() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Percussion hints", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Drums", "kind": "percussion",
            "kit": { "lanes": 4, "pieces": [
                { "name": "snare", "trigger": "pad", "lane": 1 }
            ] },
            "notes": [
                { "id": "override", "start": 0, "length": 4, "piece": "snare",
                  "performance": { "lane": 2, "difficulty": "expert", "required": false } },
                { "id": "invalid-lane", "start": 960, "length": 4, "piece": "snare",
                  "performance": { "lane": 4 } }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    assert_eq!(chart.percussion_notes()[0].lane, Some(2));
    let events = &performance.tracks[0].events;
    assert_eq!(events.len(), 2);
    let RuntimeTarget::Percussion(first_target) = &events[0].target else {
        panic!("expected percussion target");
    };
    assert_eq!(first_target.lane, Some(2));
    assert_eq!(events[0].difficulty, Some(PerformanceDifficulty::Expert));
    assert!(!events[0].required);
    let RuntimeTarget::Percussion(second_target) = &events[1].target else {
        panic!("expected percussion target");
    };
    assert_eq!(second_target.lane, Some(1));
    assert!(events[1].required);
    assert_eq!(performance.warnings.len(), 1);
    assert!(
        performance.warnings[0]
            .message
            .contains("outside the track kit")
    );
    assert_eq!(
        performance.warnings[0]
            .source
            .as_ref()
            .and_then(|source| source.event_id.as_deref()),
        Some("invalid-lane")
    );
}

/// Voice compile: pitched phrase notes become lyric-carrying vocal targets with
/// phrase-level source locations, without mutating the authored chart.
///
/// AI_CODE
#[test]
fn compiles_vocal_phrase_notes_into_lyric_targets() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Runtime", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Lead Vocal", "kind": "voice",
            "vocal_range": { "low": "C3", "high": "C5" },
            "phrases": [{
                "start": 0, "duration_ticks": 1920, "text": "la",
                "syllable": "begin", "melisma": true, "hyphen_after": true,
                "breath_after": true,
                "notes": [
                    { "id": "v1", "start": 0, "length": 4, "note": "C4" },
                    { "id": "v2", "start": 960, "length": 4, "note": "D4" }
                ]
            }]
        }]
    }"#,
    )
    .unwrap();
    let compiled_from = serde_json::to_value(&chart).unwrap();
    let performance = compile_performance(&chart);
    let track = &performance.tracks[0];
    assert_eq!(track.kind, InstrumentKind::Voice);
    assert_eq!(track.events.len(), 2);
    for (event, (expected_midi, note_index)) in track.events.iter().zip([(60u8, 0), (62u8, 1)]) {
        let RuntimeTarget::Voice(target) = &event.target else {
            panic!("expected a vocal target");
        };
        assert_eq!(target.midi, expected_midi);
        assert_eq!(target.lyric.as_deref(), Some("la"));
        assert_eq!(target.syllable, Some(SyllableKind::Begin));
        assert!(target.melisma);
        assert!(target.hyphen_after);
        assert!(target.breath_after);
        assert!((target.frequency_hz - midi_to_frequency(expected_midi)).abs() < 1e-3);
        assert_eq!(event.rule, RuntimeInputRule::Voice);
        assert_eq!(
            event.source.location,
            SourceLocation::PhraseNote {
                phrase_index: 0,
                note_index
            }
        );
    }
    assert!(performance.warnings.is_empty());
    // Compilation reads the score without changing it.
    assert_eq!(serde_json::to_value(&chart).unwrap(), compiled_from);
}

/// Repeat expansion performs the first ending only on pass one and the second ending
/// only on the final pass, preserving the authored event references.
///
/// AI_CODE
#[test]
fn expands_repeats_and_numbered_endings_in_performed_order() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Repeat", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [
            { "type": "repeat_start", "tick": 0 },
            { "type": "ending_start", "tick": 1920, "number": 1 },
            { "type": "ending_end", "tick": 2880, "number": 1 },
            { "type": "repeat_end", "tick": 2880, "times": 2 },
            { "type": "ending_start", "tick": 2880, "number": 2 },
            { "type": "ending_end", "tick": 3840, "number": 2 }
        ],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "id": "a", "start": 0, "length": 4, "note": "E1" },
                { "id": "b", "start": 960, "length": 4, "note": "F1" },
                { "id": "first", "start": 1920, "length": 4, "note": "G1" },
                { "id": "second", "start": 2880, "length": 4, "note": "A1" },
                { "id": "after", "start": 3840, "length": 4, "note": "B1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    assert!(chart.validate().is_empty(), "{:?}", chart.validate());
    let performance = compile_performance(&chart);
    let track = &performance.tracks[0];
    let ids = track
        .events
        .iter()
        .map(|event| event.source.event_id.as_deref().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["a", "b", "first", "a", "b", "second", "after"]);
    let starts = track
        .events
        .iter()
        .map(|event| event.start_seconds)
        .collect::<Vec<_>>();
    for (actual, expected) in starts.iter().zip([0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0]) {
        assert!((actual - expected).abs() < 1e-4);
    }
    assert!((performance.duration_seconds - 3.5).abs() < 1e-4);
}

/// Nested repeats restart their inner pass counters each time the outer repeat loops.
///
/// AI_CODE
#[test]
fn nested_repeats_replay_inner_sections_on_each_outer_pass() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Nested repeats", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [
            { "type": "repeat_start", "tick": 0 },
            { "type": "repeat_start", "tick": 960 },
            { "type": "repeat_end", "tick": 1920, "times": 2 },
            { "type": "repeat_end", "tick": 2880, "times": 2 }
        ],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "id": "a", "start": 0, "length": 4, "note": "E1" },
                { "id": "b", "start": 960, "length": 4, "note": "F1" },
                { "id": "c", "start": 1920, "length": 4, "note": "G1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let ids = performance.tracks[0]
        .events
        .iter()
        .map(|event| event.source.event_id.as_deref().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["a", "b", "b", "c", "a", "b", "b", "c"]);
    assert!((performance.duration_seconds - 4.0).abs() < 1e-4);
}

/// D.S. jumps back to Segno once, then to Coda on the next pass; Fine terminates the
/// expanded run. Rehearsal marks receive their performed positions on each pass.
///
/// AI_CODE
#[test]
fn expands_dal_segno_coda_fine_and_rehearsal_marks() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Navigation", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [
            { "type": "segno", "tick": 0 },
            { "type": "rehearsal", "tick": 960, "label": "B" },
            { "type": "dal_segno", "tick": 2880 },
            { "type": "coda", "tick": 3840 },
            { "type": "fine", "tick": 4800 }
        ],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "id": "a", "start": 0, "length": 4, "note": "E1" },
                { "id": "b", "start": 960, "length": 4, "note": "F1" },
                { "id": "c", "start": 1920, "length": 4, "note": "G1" },
                { "id": "d", "start": 2880, "length": 4, "note": "A1" },
                { "id": "e", "start": 3840, "length": 4, "note": "B1" },
                { "id": "f", "start": 4800, "length": 4, "note": "C2" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let ids = performance.tracks[0]
        .events
        .iter()
        .map(|event| event.source.event_id.as_deref().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids, ["a", "b", "c", "a", "b", "c", "e"]);
    assert!((performance.duration_seconds - 3.5).abs() < 1e-4);
    assert_eq!(performance.rehearsal_marks.len(), 2);
    assert_eq!(
        performance
            .rehearsal_marks
            .iter()
            .map(|mark| mark.label.as_str())
            .collect::<Vec<_>>(),
        ["B", "B"]
    );
    assert!((performance.rehearsal_marks[0].start_seconds - 0.5).abs() < 1e-4);
    assert!((performance.rehearsal_marks[1].start_seconds - 2.0).abs() < 1e-4);
}

/// Malformed and runaway score navigation is reported through editor validation and
/// cannot produce a partial or unbounded runtime performance.
///
/// AI_CODE
#[test]
fn rejects_malformed_score_navigation_in_validation_and_compilation() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Malformed", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [{ "type": "dal_segno", "tick": 0 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{ "start": 0, "length": 4, "note": "E1" }]
        }]
    }"#,
    )
    .unwrap();
    let warnings = chart.validate();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("no segno marker")),
        "{warnings:?}"
    );
    let performance = compile_performance(&chart);
    assert!(performance.tracks[0].events.is_empty());
    assert_eq!(performance.duration_seconds, 0.0);
    assert!(
        performance
            .warnings
            .iter()
            .any(|warning| warning.message.contains("no segno marker"))
    );

    let cyclic_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Cyclic navigation", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [
            { "type": "segno", "tick": 960 },
            { "type": "dal_segno", "tick": 0 }
        ],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "start": 0, "length": 4, "note": "E1" },
                { "start": 960, "length": 4, "note": "F1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    assert!(
        cyclic_chart
            .validate()
            .iter()
            .any(|warning| warning.contains("segno must precede dal segno"))
    );
    assert!(
        compile_performance(&cyclic_chart).tracks[0]
            .events
            .is_empty()
    );
}

/// Excessively large nested repeat counts are rejected by both score validation and
/// performance compilation rather than expanding without bound.
///
/// AI_CODE
#[test]
fn bounds_nested_repeat_expansion() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Huge repeats", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "structure": [
            { "type": "repeat_start", "tick": 0 },
            { "type": "repeat_start", "tick": 480 },
            { "type": "repeat_end", "tick": 1440, "times": 65535 },
            { "type": "repeat_end", "tick": 1920, "times": 2 }
        ],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{ "start": 1920, "length": 4, "note": "E1" }]
        }]
    }"#,
    )
    .unwrap();
    let validation = chart.validate();
    assert!(
        validation
            .iter()
            .any(|warning| warning.contains("exceeds the limit")),
        "{validation:?}"
    );
    let performance = compile_performance(&chart);
    assert!(performance.tracks[0].events.is_empty());
    assert!(
        performance
            .warnings
            .iter()
            .any(|warning| warning.message.contains("exceeds the limit"))
    );
}

/// Tuplet durations, chord grouping, explicit ties, grace-note timing, lyric-verse
/// events, and phrase spans remain score-relative through the timeline expansion.
///
/// AI_CODE
#[test]
fn compiles_rhythm_relationships_grace_and_lyric_verse_spans() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Rhythm", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [
          {
            "name": "Guitar", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "star_power_phrases": [{ "start": 0, "duration_ticks": 960 }],
            "notes": [
              { "id": "chord-a", "start": 0, "length": 8, "note": "E1",
                "tuplet": { "actual": 3, "normal": 2 }, "chord": "chord-1" },
              { "id": "chord-b", "start": 0, "length": 8, "note": "A1",
                "tuplet": { "actual": 3, "normal": 2 }, "chord": "chord-1" },
              { "id": "tie-a", "start": 320, "length": 16, "note": "D2" },
              { "id": "tie-b", "start": 560, "length": 16, "note": "D2" },
              { "id": "grace", "start": 840, "length": 16, "note": "E2",
                "grace": { "kind": "acciaccatura", "principal": "principal" } },
              { "id": "principal", "start": 960, "length": 4, "note": "E2" }
            ],
            "ties": [{ "from": "tie-a", "to": "tie-b" }]
          },
          {
            "name": "Voice", "kind": "voice",
            "lyric_verses": [{
              "number": 2,
              "phrases": [{
                "start": 0, "duration_ticks": 960, "text": "hello",
                "notes": [{ "id": "lyric", "start": 0, "length": 4, "note": "C4" }]
              }]
            }]
          }
        ]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let guitar = &performance.tracks[0].events;
    let chord_members = guitar
        .iter()
        .filter(|event| event.chord.as_deref() == Some("chord-1"))
        .collect::<Vec<_>>();
    assert_eq!(chord_members.len(), 2);
    assert!(chord_members.iter().all(|event| event.start_seconds == 0.0));
    assert!(
        chord_members
            .iter()
            .all(|event| { (event.duration_seconds - (1.0 / 6.0)).abs() < 1e-4 })
    );

    let tied = guitar
        .iter()
        .find(|event| event.source.event_id.as_deref() == Some("tie-a"))
        .unwrap();
    assert!((tied.start_seconds - (1.0 / 6.0)).abs() < 1e-4);
    assert!((tied.duration_seconds - 0.25).abs() < 1e-4);
    assert!(
        guitar
            .iter()
            .all(|event| event.source.event_id.as_deref() != Some("tie-b"))
    );
    let grace = guitar
        .iter()
        .find(|event| event.source.event_id.as_deref() == Some("grace"))
        .unwrap();
    assert_eq!(grace.grace, Some(GraceKind::Acciaccatura));
    assert!((grace.start_seconds - 0.4375).abs() < 1e-4);
    assert!((grace.duration_seconds - 0.0625).abs() < 1e-4);

    let voice = &performance.tracks[1].events[0];
    assert_eq!(
        voice.source.location,
        SourceLocation::VersePhraseNote {
            verse_index: 0,
            phrase_index: 0,
            note_index: 0,
        }
    );
    let lyric_span = performance
        .phrase_spans
        .iter()
        .find(|span| span.track_index == 1)
        .unwrap();
    assert_eq!(
        lyric_span.kind,
        RuntimePhraseKind::Lyric {
            verse: 2,
            text: "hello".into()
        }
    );
    assert!(
        performance
            .phrase_spans
            .iter()
            .any(|span| span.kind == RuntimePhraseKind::StarPower)
    );
}

/// Tempo text participates in runtime timing, and a linear-BPM ramp integrates to
/// logarithmic elapsed time.
///
/// AI_CODE
#[test]
fn compiles_tempo_text_and_tempo_ramps() {
    let text_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Tempo text", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tempo_text": [{ "tick": 960, "text": "Largo", "bpm": 60.0 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "start": 0, "length": 4, "note": "E1" },
                { "start": 960, "length": 4, "note": "A1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let text_performance = compile_performance(&text_chart);
    assert!((text_performance.duration_seconds - 1.5).abs() < 1e-4);
    assert!((text_performance.tracks[0].events[1].start_seconds - 0.5).abs() < 1e-4);

    let ramp_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Accelerando", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "expressions": [{
            "type": "accelerando", "start": 0, "duration_ticks": 1920,
            "from_bpm": 120.0, "to_bpm": 60.0
        }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "start": 0, "length": 4, "note": "E1" },
                { "start": 1920, "length": 4, "note": "A1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let ramp_performance = compile_performance(&ramp_chart);
    let ramp_seconds = 2.0 * 2.0_f32.ln();
    assert!((ramp_performance.tracks[0].events[1].start_seconds - ramp_seconds).abs() < 1e-4);
    assert!((ramp_performance.duration_seconds - (ramp_seconds + 1.0)).abs() < 1e-4);
}

/// Runtime tempo scaling and transposition leave the saved chart unchanged.
///
/// AI_CODE
#[test]
fn applies_performance_options_without_mutating_authored_chart() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Options", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [
            {
                "name": "Bass", "kind": "strings",
                "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
                "notes": [{ "id": "bass", "start": 0, "length": 4, "note": "E1" }]
            },
            {
                "name": "Voice", "kind": "voice",
                "notes": [{ "id": "voice", "start": 0, "length": 4, "note": "G3" }]
            },
            {
                "name": "Drums", "kind": "percussion",
                "kit": { "lanes": 4, "pieces": [
                    { "name": "snare", "trigger": "pad", "lane": 1 }
                ] },
                "notes": [{ "id": "drum", "start": 0, "length": 4, "piece": "snare" }]
            }
        ]
    }"#,
    )
    .unwrap();
    let original = serde_json::to_value(&chart).unwrap();
    let performance = compile_performance_with_options(
        &chart,
        PerformanceOptions {
            tempo_scale: 2.0,
            transposition_semitones: 2,
        },
    )
    .unwrap();
    assert!((performance.duration_seconds - 0.25).abs() < 1e-4);
    let RuntimeTarget::Strings(string_target) = &performance.tracks[0].events[0].target else {
        panic!("expected transposed strings target");
    };
    assert_eq!(
        (
            string_target.midi,
            string_target.note_name.as_str(),
            string_target.string,
            string_target.fret
        ),
        (30, "F#1", 0, 2)
    );
    let RuntimeTarget::Voice(vocal_target) = &performance.tracks[1].events[0].target else {
        panic!("expected transposed vocal target");
    };
    assert_eq!(vocal_target.midi, 57);
    let RuntimeTarget::Percussion(percussion_target) = &performance.tracks[2].events[0].target
    else {
        panic!("expected unchanged percussion target");
    };
    assert_eq!(percussion_target.piece, "snare");
    assert_eq!(serde_json::to_value(&chart).unwrap(), original);
}

/// Transposition drops unplayable targets and reports MIDI-range failures with their source.
///
/// AI_CODE
#[test]
fn reports_unplayable_and_out_of_range_transposed_targets() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Transposition warnings", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [
            {
                "name": "Bass", "kind": "strings",
                "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
                "notes": [{ "id": "bass", "start": 0, "length": 4, "note": "E1" }]
            },
            {
                "name": "Voice", "kind": "voice",
                "notes": [{ "id": "high", "start": 0, "length": 4, "note": "G9" }]
            }
        ]
    }"#,
    )
    .unwrap();
    let options = |semitones| PerformanceOptions {
        tempo_scale: 1.0,
        transposition_semitones: semitones,
    };
    let up = compile_performance_with_options(&chart, options(1)).unwrap();
    let up_warning_details = up
        .warnings
        .iter()
        .map(|warning| {
            (
                warning.message.clone(),
                warning
                    .source
                    .as_ref()
                    .and_then(|source| source.event_id.clone()),
            )
        })
        .collect::<Vec<_>>();
    assert!(
        up.warnings.iter().any(|warning| {
            warning.message.contains("outside MIDI range")
                && warning
                    .source
                    .as_ref()
                    .and_then(|source| source.event_id.as_deref())
                    == Some("high")
        }),
        "warnings={up_warning_details:?}, tracks={:?}",
        up.tracks
    );
    let down = compile_performance_with_options(&chart, options(-1)).unwrap();
    assert!(down.warnings.iter().any(|warning| {
        warning.message.contains("unplayable with the track tuning")
            && warning
                .source
                .as_ref()
                .and_then(|source| source.event_id.as_deref())
                == Some("bass")
    }));
    assert!(down.tracks[0].events.is_empty());
}

/// Authored dynamic/articulation hints and crescendo spans reach runtime events.
///
/// AI_CODE
#[test]
fn compiles_dynamics_articulations_and_expressive_levels() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Expression", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "expressions": [{ "type": "crescendo", "start": 0, "duration_ticks": 960 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [
                { "start": 0, "length": 4, "note": "E1", "dynamic": "f",
                  "articulations": ["accent"] },
                { "start": 480, "length": 4, "note": "A1" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let performance = compile_performance(&chart);
    let first = &performance.tracks[0].events[0];
    assert_eq!(first.dynamic, Some(DynamicLevel::F));
    assert_eq!(first.articulations, vec![Articulation::Accent]);
    let second = &performance.tracks[0].events[1];
    assert!((second.expressive_level.unwrap() - 0.5).abs() < 1e-4);
    assert_eq!(performance.expression_spans.len(), 1);
    assert!((performance.expression_spans[0].duration_seconds - 0.5).abs() < 1e-4);
}

/// Curve conflicts are validated once, and invalid player scales are rejected.
///
/// AI_CODE
#[test]
fn validates_tempo_curve_conflicts_and_options() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Conflicting tempo", "resolution": 960,
        "tempo_map": [
            { "start": 0, "bpm": 120.0 },
            { "start": 480, "bpm": 90.0 }
        ],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tempo_text": [{ "tick": 480, "text": "Andante", "bpm": 80.0 }],
        "expressions": [{
            "type": "accelerando", "start": 0, "duration_ticks": 960,
            "from_bpm": 120.0, "to_bpm": 60.0
        }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{ "start": 0, "length": 4, "note": "E1" }]
        }]
    }"#,
    )
    .unwrap();
    let warnings = chart.validate();
    assert_eq!(
        warnings
            .iter()
            .filter(|warning| warning.contains("overlaps a tempo change"))
            .count(),
        1
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("conflicts with the tempo map"))
    );
    assert!(
        compile_performance_with_options(
            &chart,
            PerformanceOptions {
                tempo_scale: 0.0,
                transposition_semitones: 0,
            }
        )
        .is_err()
    );
}

/// Track identity and compatible runtime tuning produce a binding without conflating setups.
///
/// AI_CODE
#[test]
fn binds_tracks_by_identity_and_preserves_score_and_runtime_tuning() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Binding", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Bass", "id": "bass-part", "role": "bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{ "start": 0, "length": 4, "note": "E2" }]
        }]
    }"#,
    )
    .unwrap();
    let mut slot = InstrumentSlot::default_for(InstrumentKind::Strings);
    slot.id = Some("bass-part".into());
    slot.role = Some("bass".into());
    slot.tuning = Some(Tuning {
        strings: vec!["D1".into(), "A1".into(), "D2".into(), "G2".into()],
    });

    let performance = compile_performance_with_bindings(
        &chart,
        PerformanceOptions::default(),
        &[slot.clone()],
        &[],
    )
    .unwrap();
    let report = performance.binding_report.unwrap();
    assert!(report.is_ready());
    assert_eq!(report.bindings.len(), 1);
    assert_eq!(report.bindings[0].slot_index, 0);
    assert!(!report.bindings[0].overridden);
    assert_eq!(report.bindings[0].score_tuning, chart.tracks[0].tuning);
    assert_eq!(report.bindings[0].runtime_tuning, slot.tuning);
}

/// Missing, incompatible, ambiguous, and explicit binding choices produce actionable reports.
///
/// AI_CODE
#[test]
fn reports_binding_failures_and_accepts_explicit_override() {
    let voice_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Voice binding", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{ "name": "Voice", "kind": "voice" }]
    }"#,
    )
    .unwrap();
    let voice_slots = [
        InstrumentSlot::default_for(InstrumentKind::Voice),
        InstrumentSlot::default_for(InstrumentKind::Voice),
    ];
    let ambiguous = bind_score_tracks(&voice_chart, &voice_slots, &[]);
    assert_eq!(ambiguous.issues[0].kind, RuntimeBindingIssueKind::Ambiguous);
    assert_eq!(ambiguous.issues[0].candidate_slot_indices, [0, 1]);
    assert!(
        ambiguous.issues[0]
            .message
            .contains("Available runtime slots")
    );

    let overridden = bind_score_tracks(
        &voice_chart,
        &voice_slots,
        &[TrackBindingOverride {
            track_index: 0,
            slot_index: 1,
        }],
    );
    assert!(overridden.is_ready());
    assert_eq!(overridden.bindings[0].slot_index, 1);
    assert!(overridden.bindings[0].overridden);

    let missing = bind_score_tracks(&voice_chart, &[], &[]);
    assert_eq!(missing.issues[0].kind, RuntimeBindingIssueKind::Missing);

    let strings_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Tuning mismatch", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{ "id": "note", "start": 0, "length": 4, "note": "E1" }]
        }]
    }"#,
    )
    .unwrap();
    let mut incompatible_slot = InstrumentSlot::default_for(InstrumentKind::Strings);
    incompatible_slot.tuning = Some(Tuning {
        strings: vec!["F1".into(), "A1".into(), "D2".into(), "G2".into()],
    });
    let converted = compile_performance_with_bindings(
        &strings_chart,
        PerformanceOptions::default(),
        &[incompatible_slot],
        &[],
    )
    .unwrap();
    assert!(converted.binding_report.as_ref().unwrap().is_ready());
    let conversion = &converted.tuning_conversion_reports[0];
    assert_eq!(conversion.exact_pitch_playable_notes, 0);
    assert_eq!(conversion.outside_target_range_notes, 1);
    assert_eq!(conversion.converted_notes, 1);
    assert_eq!(
        conversion.decisions[0].runtime_midi,
        Some(29),
        "E1 should convert to the closest playable pitch, F1"
    );
    assert!(converted.warnings.iter().any(|warning| {
        warning
            .source
            .as_ref()
            .and_then(|source| source.event_id.as_deref())
            == Some("note")
    }));

    let percussion_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Kit mismatch", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Drums", "kind": "percussion",
            "kit": { "lanes": 1, "pieces": [
                { "name": "kick", "trigger": "kick", "lane": 0 }
            ] },
            "notes": [{ "start": 0, "length": 4, "piece": "kick" }]
        }]
    }"#,
    )
    .unwrap();
    let mut incompatible_kit_slot = InstrumentSlot::default_for(InstrumentKind::Percussion);
    incompatible_kit_slot.kit = Some(Kit {
        lanes: 1,
        pieces: vec![crate::model::KitPiece {
            name: "snare".into(),
            trigger: "snare".into(),
            lane: Some(0),
            lane_span: None,
            symbol: None,
        }],
    });
    let kit_mismatch = bind_score_tracks(&percussion_chart, &[incompatible_kit_slot], &[]);
    assert_eq!(
        kit_mismatch.issues[0].kind,
        RuntimeBindingIssueKind::Incompatible
    );
    assert!(
        kit_mismatch.issues[0]
            .message
            .contains("runtime kit is missing required piece \"kick\"")
    );
}

/// Converts a five-string A tuning to standard tuning while preserving source pitches.
///
/// AI_CODE
#[test]
fn converts_five_string_tuning_and_reports_pitch_deviation_and_transposition() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Tuning conversion", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Five-string", "kind": "strings",
            "tuning": { "strings": ["A0", "D1", "G1", "C2", "F2"] },
            "notes": [
                { "id": "low-a", "start": 0, "length": 4, "note": "A0" },
                { "id": "d1", "start": 240, "length": 4, "note": "D1" },
                { "id": "g1", "start": 480, "length": 4, "note": "G1" },
                { "id": "c2", "start": 720, "length": 4, "note": "C2" },
                { "id": "f2", "start": 960, "length": 4, "note": "F2" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let original = serde_json::to_value(&chart).unwrap();
    let slot = InstrumentSlot {
        tuning: Some(Tuning {
            strings: vec![
                "B0".into(),
                "E1".into(),
                "A1".into(),
                "D2".into(),
                "G2".into(),
            ],
        }),
        ..InstrumentSlot::default_for(InstrumentKind::Strings)
    };
    let performance = compile_performance_with_bindings(
        &chart,
        PerformanceOptions::default(),
        &[slot.clone()],
        &[],
    )
    .unwrap();

    assert!(performance.binding_report.as_ref().unwrap().is_ready());
    assert_eq!(serde_json::to_value(&chart).unwrap(), original);
    let report = &performance.tuning_conversion_reports[0];
    assert_eq!(report.exact_pitch_playable_notes, 4);
    assert_eq!(report.converted_notes, 1);
    assert_eq!(report.outside_target_range_notes, 1);
    assert_eq!(report.notes_requiring_transposition, 1);
    assert_eq!(report.recommended_global_transposition_semitones, Some(2));
    assert_eq!(report.recommended_playable_notes, 5);
    let low_note = report
        .decisions
        .iter()
        .find(|decision| decision.source.event_id.as_deref() == Some("low-a"))
        .unwrap();
    assert_eq!(low_note.written_midi, 21);
    assert_eq!(low_note.runtime_midi, Some(23));
    assert_eq!(low_note.pitch_deviation_semitones, Some(2));
    let RuntimeTarget::Strings(converted_low_note) = &performance.tracks[0].events[0].target else {
        panic!("expected converted string target");
    };
    assert_eq!(converted_low_note.midi, 23);
    assert!(performance.warnings.iter().any(|warning| {
        warning
            .source
            .as_ref()
            .is_some_and(|source| source.event_id.as_deref() == Some("low-a"))
    }));

    let accepted_shift = compile_performance_with_bindings(
        &chart,
        PerformanceOptions {
            tempo_scale: 1.0,
            transposition_semitones: 2,
        },
        std::slice::from_ref(&slot),
        &[],
    )
    .unwrap();
    let shifted_report = &accepted_shift.tuning_conversion_reports[0];
    assert_eq!(shifted_report.selected_global_transposition_semitones, 2);
    assert_eq!(shifted_report.exact_pitch_playable_notes, 5);
    assert_eq!(shifted_report.converted_notes, 0);
    assert_eq!(
        shifted_report.recommended_global_transposition_semitones,
        Some(2)
    );

    let maximum_playability = compile_performance_with_tuning_conversion(
        &chart,
        PerformanceOptions::default(),
        std::slice::from_ref(&slot),
        &[],
        TuningConversionOptions {
            policy: TuningConversionPolicy::MaximumPlayability,
            global_transposition_semitones: None,
        },
    )
    .unwrap();
    let maximum_report = &maximum_playability.tuning_conversion_reports[0];
    assert_eq!(maximum_report.selected_global_transposition_semitones, 2);
    assert_eq!(maximum_report.exact_pitch_playable_notes, 5);
    assert_eq!(maximum_playability.options.transposition_semitones, 2);
    assert!(maximum_playability.warnings.iter().any(|warning| {
        warning
            .message
            .contains("global transposition of +2 semitones")
    }));

    let adjusted_maximum = compile_performance_with_tuning_conversion(
        &chart,
        PerformanceOptions::default(),
        std::slice::from_ref(&slot),
        &[],
        TuningConversionOptions {
            policy: TuningConversionPolicy::MaximumPlayability,
            global_transposition_semitones: Some(0),
        },
    )
    .unwrap();
    assert_eq!(
        adjusted_maximum.tuning_conversion_reports[0].selected_global_transposition_semitones,
        0
    );
    assert_eq!(
        adjusted_maximum.tuning_conversion_reports[0].exact_pitch_playable_notes,
        4
    );
    assert!(
        compile_performance_with_tuning_conversion(
            &chart,
            PerformanceOptions::default(),
            &[slot],
            &[],
            TuningConversionOptions {
                policy: TuningConversionPolicy::MaximumPlayability,
                global_transposition_semitones: Some(128),
            },
        )
        .is_err()
    );
}

/// Conversion policies and the fingering optimizer resolve octave and string choices deterministically.
///
/// AI_CODE
#[test]
fn tuning_conversion_policies_and_path_minimize_fingering_changes() {
    let octave_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Octave policy", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Part", "kind": "strings",
            "tuning": { "strings": ["C2"] },
            "notes": [{ "id": "c4", "start": 0, "length": 4, "note": "C4" }]
        }]
    }"#,
    )
    .unwrap();
    let octave_slot = InstrumentSlot {
        tuning: Some(Tuning {
            strings: vec!["B1".into(), "B4".into()],
        }),
        ..InstrumentSlot::default_for(InstrumentKind::Strings)
    };
    let exact = compile_performance_with_tuning_conversion(
        &octave_chart,
        PerformanceOptions::default(),
        std::slice::from_ref(&octave_slot),
        &[],
        TuningConversionOptions {
            policy: TuningConversionPolicy::ExactPitch,
            global_transposition_semitones: None,
        },
    )
    .unwrap();
    let octave_preserving = compile_performance_with_tuning_conversion(
        &octave_chart,
        PerformanceOptions::default(),
        &[octave_slot],
        &[],
        TuningConversionOptions {
            policy: TuningConversionPolicy::OctavePreserving,
            global_transposition_semitones: None,
        },
    )
    .unwrap();
    let RuntimeTarget::Strings(exact_target) = &exact.tracks[0].events[0].target else {
        panic!("expected exact-pitch preference target");
    };
    let RuntimeTarget::Strings(octave_target) = &octave_preserving.tracks[0].events[0].target
    else {
        panic!("expected octave-preserving target");
    };
    assert_eq!(exact_target.midi, 59);
    assert_eq!(octave_target.midi, 71);
    assert_eq!(
        octave_preserving.tuning_conversion_reports[0].selected_policy,
        TuningConversionPolicy::OctavePreserving
    );

    let fingering_chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Fingering", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Part", "kind": "strings",
            "tuning": { "strings": ["C3"] },
            "notes": [
                { "start": 0, "length": 4, "note": "C4" },
                { "start": 480, "length": 4, "note": "D4" }
            ]
        }]
    }"#,
    )
    .unwrap();
    let fingering_slot = InstrumentSlot {
        tuning: Some(Tuning {
            strings: vec!["C2".into(), "C4".into()],
        }),
        ..InstrumentSlot::default_for(InstrumentKind::Strings)
    };
    let optimized = compile_performance_with_bindings(
        &fingering_chart,
        PerformanceOptions::default(),
        &[fingering_slot],
        &[],
    )
    .unwrap();
    let positions = optimized.tracks[0]
        .events
        .iter()
        .map(|event| match &event.target {
            RuntimeTarget::Strings(target) => (target.string, target.fret),
            _ => panic!("expected runtime string target"),
        })
        .collect::<Vec<_>>();
    assert_eq!(positions, [(1, 0), (1, 2)]);
}

/// A playable authored string/fret preference survives a runtime tuning conversion.
///
/// AI_CODE
#[test]
fn preserves_playable_string_and_fret_hints_during_tuning_conversion() {
    let chart: Chart = serde_json::from_str(
        r#"{
        "version": 1, "title": "Tuning hint", "resolution": 960,
        "tempo_map": [{ "start": 0, "bpm": 120.0 }],
        "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
        "tracks": [{
            "name": "Bass", "kind": "strings",
            "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
            "notes": [{
                "id": "hinted", "start": 0, "length": 4, "note": "E2",
                "performance": { "preferred_string": 1, "preferred_fret": 7 }
            }]
        }]
    }"#,
    )
    .unwrap();
    let slot = InstrumentSlot {
        tuning: Some(Tuning {
            strings: vec!["D1".into(), "A1".into(), "D2".into(), "G2".into()],
        }),
        ..InstrumentSlot::default_for(InstrumentKind::Strings)
    };
    let performance =
        compile_performance_with_bindings(&chart, PerformanceOptions::default(), &[slot], &[])
            .unwrap();
    let RuntimeTarget::Strings(target) = &performance.tracks[0].events[0].target else {
        panic!("expected runtime string target");
    };
    assert_eq!((target.midi, target.string, target.fret), (40, 1, 7));
}
