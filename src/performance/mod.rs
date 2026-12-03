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
//! are timed. Tempo-expression compilation and track-to-instrument binding are later
//! plan steps.

// Consumed only by its own tests until gameplay systems adopt the compiled
// performance in later plan steps (plans/gameplay.md §5-§7).
#![allow(dead_code)]

use crate::model::{
    BendSpec, Chart, ChartEvent, ChartTrack, GraceKind, InstrumentKind, NoteAttack, NoteContent,
    NoteDynamics, NoteTransition, PitchMotion, ScoreMarker, best_string_fret, midi_note_name,
    midi_to_frequency, resolved_duration_ticks, tie_content_matches,
};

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
    },
    Percussion {
        dynamics: NoteDynamics,
        /// Kit piece name of a single-stroke roll target, when the event is a roll.
        roll: Option<String>,
        /// Kit piece name of a double-stroke roll target, when the event is a roll.
        droll: Option<String>,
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
    /// Authored chord group ID shared by simultaneous targets compiled from one chord.
    pub(crate) chord: Option<String>,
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

/// Compile a saved chart into the runtime performance model: one runtime track per
/// score track, with absolute-time events, resolved targets, input rules, and source
/// references. Problems that skip events are reported as warnings, never panics.
///
/// AI_CODE
pub(crate) fn compile_performance(chart: &Chart) -> Performance {
    let timeline = match expand_timeline(chart) {
        Ok(timeline) => timeline,
        Err(errors) => {
            let warnings = errors
                .into_iter()
                .map(|message| PerformanceWarning {
                    message,
                    source: None,
                })
                .collect();
            return Performance {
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
                warnings,
                rehearsal_marks: Vec::new(),
                phrase_spans: Vec::new(),
            };
        }
    };
    let mut tracks = Vec::new();
    let mut warnings = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        let score_events = match track.kind {
            InstrumentKind::Strings => {
                compile_strings_track(chart, track, track_index, &mut warnings)
            }
            InstrumentKind::Percussion => {
                compile_percussion_track(chart, track, track_index, &mut warnings)
            }
            InstrumentKind::Voice => compile_voice_track(chart, track, track_index, &mut warnings),
        };
        let mut events = expand_runtime_events(chart, track_index, score_events, &timeline.spans);
        events.sort_by(|left, right| left.start_seconds.total_cmp(&right.start_seconds));
        tracks.push(RuntimeTrack {
            track_index,
            name: track.name.clone(),
            kind: track.kind,
            events,
        });
    }
    Performance {
        title: chart.title.clone(),
        duration_seconds: timeline.duration_seconds,
        tracks,
        warnings,
        rehearsal_marks: timeline.rehearsal_marks,
        phrase_spans: compile_phrase_spans(chart, &timeline.spans),
    }
}

/// Return navigation expansion errors for the chart editor's validation report.
///
/// AI_CODE
pub(crate) fn navigation_validation_errors(chart: &Chart) -> Vec<String> {
    expand_timeline(chart).err().unwrap_or_default()
}

/// Expand score navigation markers into finite, ordered source-score spans.
///
/// Markers are applied at interval boundaries. Repeats may be nested; numbered endings
/// are selected by the pass number of the nearest associated repeat. A single D.C. or
/// D.S. jump is supported; if a coda marker exists, the jump's second encounter goes
/// to it. Fine ends playback after the jump when no coda is present.
///
/// AI_CODE
fn expand_timeline(chart: &Chart) -> Result<ExpandedTimeline, Vec<String>> {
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
        let interval_seconds = chart.tick_to_seconds(end) - chart.tick_to_seconds(start);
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
            let span_offset = chart.tick_to_seconds(span.source_start_tick);
            let performed_start =
                span.performed_start_seconds + chart.tick_to_seconds(start_tick) - span_offset;
            let performed_end =
                span.performed_start_seconds + chart.tick_to_seconds(end_tick) - span_offset;
            runtime_event.start_seconds = performed_start;
            runtime_event.duration_seconds = (performed_end - performed_start).max(0.0);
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
fn compile_phrase_spans(chart: &Chart, spans: &[TimelineSpan]) -> Vec<RuntimePhraseSpan> {
    let mut runtime_phrases = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        for phrase in &track.phrases {
            push_phrase_span(
                chart,
                spans,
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
                chart,
                spans,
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
                    chart,
                    spans,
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
    chart: &Chart,
    spans: &[TimelineSpan],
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
        let span_offset = chart.tick_to_seconds(span.source_start_tick);
        let performed_start =
            span.performed_start_seconds + chart.tick_to_seconds(start) - span_offset;
        let performed_end = span.performed_start_seconds + chart.tick_to_seconds(end) - span_offset;
        output.push(RuntimePhraseSpan {
            track_index,
            start_seconds: performed_start,
            duration_seconds: performed_end - performed_start,
            kind: kind.clone(),
        });
    }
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
fn event_window(chart: &Chart, events: &[ChartEvent], index: usize) -> (f32, f32) {
    let duration_ticks = resolved_duration_ticks(events, index, chart.resolution);
    let start = chart.tick_to_seconds(events[index].start);
    let end = chart.tick_to_seconds(events[index].start.saturating_add(duration_ticks));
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
        let Some((string, fret)) =
            best_string_fret(*note, &open_midi, track.capo.unwrap_or(0), preferred_string)
        else {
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
        let (start_seconds, duration_seconds) = event_window(chart, &track.notes, index);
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
            },
            grace: event.grace.as_ref().map(|grace| grace.kind),
            chord: event.chord.clone(),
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
        let (start_seconds, duration_seconds) = event_window(chart, &track.notes, index);
        events.push(RuntimeEvent {
            start_seconds,
            duration_seconds,
            target: RuntimeTarget::Percussion(PercussionTarget {
                piece: piece.clone(),
                lane: kit_piece.lane,
                lane_span: kit_piece.lane_span.clone(),
                symbol: kit_piece.symbol.clone(),
            }),
            rule: RuntimeInputRule::Percussion {
                dynamics: hints
                    .and_then(|hints| hints.percussion_dynamics)
                    .unwrap_or(NoteDynamics::Normal),
                roll: hints.and_then(|hints| hints.roll.clone()),
                droll: hints.and_then(|hints| hints.droll.clone()),
            },
            grace: event.grace.as_ref().map(|grace| grace.kind),
            chord: event.chord.clone(),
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
                Some(phrase.text.as_str()),
                &track.name,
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
                    Some(phrase.text.as_str()),
                    &track.name,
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
    lyric: Option<&str>,
    track_name: &str,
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
    let (start_seconds, duration_seconds) = event_window(chart, notes, index);
    events.push(RuntimeEvent {
        start_seconds,
        duration_seconds,
        target: RuntimeTarget::Voice(VocalTarget {
            midi: *note,
            frequency_hz: midi_to_frequency(*note),
            lyric: lyric.map(str::to_owned),
        }),
        rule: RuntimeInputRule::Voice,
        grace: event.grace.as_ref().map(|grace| grace.kind),
        chord: event.chord.clone(),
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
                  "performance": { "preferred_string": 1, "attack": "tap" } },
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
        attack, transition, ..
    } = &tied.rule
    else {
        panic!("expected a strings input rule");
    };
    assert_eq!(*attack, NoteAttack::Tap);
    assert!(transition.is_none());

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
                  "performance": { "roll": "snare", "percussion_dynamics": "accent" } },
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
    } = &snare.rule
    else {
        panic!("expected a percussion input rule");
    };
    assert_eq!(*dynamics, NoteDynamics::Accent);
    assert_eq!((roll.as_deref(), droll.as_deref()), (Some("snare"), None));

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
