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
//! Score navigation expansion (repeats, endings, segno/coda), tempo-expression
//! compilation, and track-to-instrument binding are later plan steps; this compiler
//! currently walks the score linearly using the chart's tempo map and follows ties by
//! the same adjacent-`tied` convention as `resolved_duration_ticks`.

// Consumed only by its own tests until gameplay systems adopt the compiled
// performance in later plan steps (plans/gameplay.md §5-§7).
#![allow(dead_code)]

use crate::model::{
    BendSpec, Chart, ChartEvent, ChartTrack, InstrumentKind, NoteAttack, NoteContent,
    NoteDynamics, NoteTransition, PitchMotion, best_string_fret, midi_note_name,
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
    /// Total performance length in seconds, covering every authored event.
    pub(crate) duration_seconds: f32,
    pub(crate) tracks: Vec<RuntimeTrack>,
    pub(crate) warnings: Vec<PerformanceWarning>,
}

/// Compile a saved chart into the runtime performance model: one runtime track per
/// score track, with absolute-time events, resolved targets, input rules, and source
/// references. Problems that skip events are reported as warnings, never panics.
///
/// AI_CODE
pub(crate) fn compile_performance(chart: &Chart) -> Performance {
    let mut tracks = Vec::new();
    let mut warnings = Vec::new();
    for (track_index, track) in chart.tracks.iter().enumerate() {
        let mut events = match track.kind {
            InstrumentKind::Strings => {
                compile_strings_track(chart, track, track_index, &mut warnings)
            }
            InstrumentKind::Percussion => {
                compile_percussion_track(chart, track, track_index, &mut warnings)
            }
            InstrumentKind::Voice => compile_voice_track(chart, track, track_index, &mut warnings),
        };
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
        duration_seconds: chart.tick_to_seconds(chart.total_ticks()),
        tracks,
        warnings,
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
fn is_tie_continuation(events: &[ChartEvent], index: usize) -> bool {
    index > 0
        && events[index - 1].tied
        && tie_content_matches(&events[index - 1], &events[index])
}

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
        if is_tie_continuation(&track.notes, index) {
            continue;
        }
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
        if is_tie_continuation(&track.notes, index) {
            continue;
        }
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
    if is_tie_continuation(notes, index) {
        return;
    }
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
    assert_eq!((track.track_index, track.kind), (0, InstrumentKind::Strings));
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
