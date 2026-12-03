use super::*;
use serde_json::{Value, json};

/// A transactional, keyboard-operated editor for one event's notation or guidance. AI_CODE
pub(super) struct EventInspector {
    pub(super) target: EditorTextTarget,
    draft: Value,
    focus: usize,
}

/// An individual editable field rather than a serialized JSON document. AI_CODE
enum FieldKind {
    Choices(Vec<Value>),
    Number {
        minimum: f64,
        maximum: f64,
        step: f64,
    },
    Text,
    Articulation(&'static str),
    AddPoint,
    ClearHints,
    Section,
}

/// A labeled field backed by a path in the draft event section. AI_CODE
struct Field {
    label: String,
    path: String,
    kind: FieldKind,
}

/// Construct a field with a stable draft path. AI_CODE
fn field(label: &str, path: &str, kind: FieldKind) -> Field {
    Field {
        label: label.into(),
        path: path.into(),
        kind,
    }
}

/// Insert a non-editable section label into the combined event menu. AI_CODE
fn section(label: &str) -> Field {
    field(label, "", FieldKind::Section)
}

/// Enumerated fields include an unset option unless the value is required. AI_CODE
fn choices(label: &str, path: &str, names: &[&str], optional: bool) -> Field {
    let mut values = Vec::new();
    if optional {
        values.push(Value::Null);
    }
    values.extend(names.iter().map(|name| json!(name)));
    field(label, path, FieldKind::Choices(values))
}

/// Numeric fields use the same arrow-key adjustment model as chart metadata. AI_CODE
fn number(label: &str, path: &str, minimum: f64, maximum: f64, step: f64) -> Field {
    field(
        label,
        path,
        FieldKind::Number {
            minimum,
            maximum,
            step,
        },
    )
}

/// Return pitches supported by the track's tuning or configured vocal range. AI_CODE
pub(super) fn playable_pitches(track: &ChartTrack) -> Result<Vec<u8>, String> {
    match track.kind {
        InstrumentKind::Strings => {
            let notes = track.tuning.as_ref().ok_or("Pitch editing requires a tuning")?.open_midi()?;
            Ok((0..=127).filter(|pitch| {
                notes.iter().any(|open| (0..=24).contains(
                    &(i16::from(*pitch) - i16::from(*open) - i16::from(track.capo.unwrap_or(0)))
                ))
            }).collect())
        }
        InstrumentKind::Voice => {
            if let Some(range) = &track.vocal_range {
                let low = parse_note_name(&range.low)?;
                let high = parse_note_name(&range.high)?;
                if low > high || high > 127 {
                    return Err("Invalid vocal range for pitch editing".into());
                }
                Ok((low..=high).collect())
            } else {
                Ok((0..=127).collect())
            }
        }
        InstrumentKind::Percussion => Err("Percussion notes use kit pieces".into()),
    }
}

/// Read the edited pitch, falling back to the event for legacy single-section menus. AI_CODE
fn draft_pitch(menu: &EventInspector, event: &ChartEvent) -> Option<u8> {
    menu.draft.get("note").and_then(Value::as_u64)
        .and_then(|pitch| u8::try_from(pitch).ok())
        .or_else(|| event.note())
}

/// Resolve an implicit notehead from the current performance draft. AI_CODE
fn draft_notehead(menu: &EventInspector) -> &str {
    menu.draft.get("notehead").and_then(Value::as_str).unwrap_or_else(|| {
        if menu.draft.get("harmonic").is_some_and(|value| !value.is_null()) {
            "harmonic"
        } else {
            "standard"
        }
    })
}

/// Open a menu from the existing section serializer without exposing its JSON buffer. AI_CODE
pub(super) fn open(document: &mut EditorDocument, target: EditorTextTarget) -> Result<(), String> {
    begin_score_section_edit(document, target)?;
    let entry = document.text_entry.take().ok_or("No event section")?;
    let draft = serde_json::from_str(&entry.buffer).map_err(|error| error.to_string())?;
    let pitch_status = if let EditorTextTarget::ScoreDetails(source) = target {
        let track = document.chart.tracks.get(document.track_focus).ok_or("No focused track")?;
        if editor_source_event(track, source).and_then(ChartEvent::note).is_some() {
            match playable_pitches(track) {
                Ok(pitches) if pitches.is_empty() => "No playable pitches for this track".into(),
                Err(error) => error,
                _ => String::new(),
            }
        } else {
            String::new()
        }
    } else {
        String::new()
    };
    document.event_text_cursor = None;
    document.tab_fret_string = None;
    document.tab_resize = None;
    document.sheet_selection_drag = None;
    document.inspector = Some(EventInspector {
        target,
        draft,
        focus: 0,
    });
    document.status = pitch_status;
    Ok(())
}

/// Build musical choices from the actual note, tuning, and kit, preserving sounding pitch. AI_CODE
fn fields(document: &EditorDocument, menu: &EventInspector) -> Vec<Field> {
    let source = match menu.target {
        EditorTextTarget::ScoreNotation(source)
        | EditorTextTarget::ScorePerformance(source)
        | EditorTextTarget::ScoreDetails(source) => {
            source
        }
        _ => return Vec::new(),
    };
    let Some(track) = document.chart.tracks.get(document.track_focus) else {
        return Vec::new();
    };
    let Some(event) = editor_source_event(track, source) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    let combined = matches!(menu.target, EditorTextTarget::ScoreDetails(_));
    if combined {
        rows.push(section("NOTATION"));
    }
    if matches!(menu.target, EditorTextTarget::ScoreNotation(_)) || combined {
        if combined && event.note().is_some() {
            let pitches = playable_pitches(track).unwrap_or_default();
            rows.push(field("Note", "/note", FieldKind::Choices(
                pitches.into_iter().map(|pitch| json!(pitch)).collect()
            )));
        }
        rows.push(field(
            "Length",
            "/length",
            FieldKind::Choices([1, 2, 4, 8, 16].map(|value| json!(value)).to_vec()),
        ));
        rows.push(choices(
            "Dynamic",
            "/dynamic",
            &["ppp", "pp", "mp", "mf", "f", "ff", "fff"],
            true,
        ));
        if combined && event.note().is_some() {
            rows.push(choices("Notehead", "/notehead", &["standard", "unpitched", "harmonic"], false));
        }
        rows.push(number("Dots", "/dots", 0.0, 2.0, 1.0));
        rows.push(number("Voice", "/voice", 1.0, 4.0, 1.0));
        rows.push(number("Staff", "/staff", 1.0, 16.0, 1.0));
        rows.push(field(
            "Tie to next",
            "/tied",
            FieldKind::Choices(vec![json!(false), json!(true)]),
        ));
        if let Some(pitch) = draft_pitch(menu, event) {
            let mut spellings = vec![Value::Null];
            for octave in -1..=9 {
                for (step, natural) in [
                    ('C', 0),
                    ('D', 2),
                    ('E', 4),
                    ('F', 5),
                    ('G', 7),
                    ('A', 9),
                    ('B', 11),
                ] {
                    let alter = i32::from(pitch) - ((octave + 1) * 12 + natural);
                    if (-2..=2).contains(&alter) {
                        spellings.push(json!({"step":step,"alter":alter,"octave":octave}));
                    }
                }
            }
            rows.push(field(
                "Written spelling",
                "/spelling",
                FieldKind::Choices(spellings),
            ));
        }
        rows.push(number("Tuplet: actual", "/tuplet/actual", 1.0, 32.0, 1.0));
        rows.push(number("Tuplet: normal", "/tuplet/normal", 1.0, 32.0, 1.0));
        rows.push(choices("Stem", "/stem", &["auto", "up", "down"], true));
        for mark in [
            "staccato", "tenuto", "marcato", "accent", "fermata", "grace",
        ] {
            rows.push(field(
                &format!("Articulation: {mark}"),
                "/articulations",
                FieldKind::Articulation(mark),
            ));
        }
        rows.push(choices(
            "Grace kind",
            "/grace/kind",
            &["acciaccatura", "appoggiatura"],
            true,
        ));
        rows.push(field(
            "Grace slash",
            "/grace/slash",
            FieldKind::Choices(vec![json!(false), json!(true)]),
        ));
        rows.push(field(
            "Grace principal",
            "/grace/principal",
            FieldKind::Choices(
                std::iter::once(Value::Null)
                    .chain(
                        all_track_events(track)
                            .filter(|candidate| candidate.id != event.id)
                            .filter_map(|candidate| candidate.id.as_ref())
                            .map(|id| json!(id)),
                    )
                    .collect(),
            ),
        ));
        rows.push(number("Grace order", "/grace/order", 0.0, 65535.0, 1.0));
        rows.push(field("Chord ID", "/chord", FieldKind::Text));
    }
    if matches!(menu.target, EditorTextTarget::ScorePerformance(_)) || combined {
        if combined {
            rows.push(section("PERFORMANCE"));
        }
        rows.push(choices(
            "Difficulty",
            "/difficulty",
            &["easy", "medium", "hard", "expert"],
            true,
        ));
        rows.push(field(
            "Required",
            "/required",
            FieldKind::Choices(vec![Value::Null, json!(false), json!(true)]),
        ));
        if track.kind == InstrumentKind::Strings {
            let mut strings = vec![Value::Null];
            let mut frets = std::collections::BTreeSet::new();
            if let (Some(pitch), Some(notes)) = (
                draft_pitch(menu, event),
                track
                    .tuning
                    .as_ref()
                    .and_then(|tuning| tuning.open_midi().ok()),
            ) {
                strings.extend(notes.iter().enumerate().filter_map(|(index, open)| {
                    let fret =
                        i16::from(pitch) - i16::from(*open) - i16::from(track.capo.unwrap_or(0));
                    if (0..=24).contains(&fret) {
                        frets.insert(fret);
                        Some(json!(index))
                    } else {
                        None
                    }
                }));
            }
            rows.push(field(
                "Preferred string",
                "/preferred_string",
                FieldKind::Choices(strings),
            ));
            rows.push(field(
                "Preferred fret",
                "/preferred_fret",
                FieldKind::Choices(
                    std::iter::once(Value::Null)
                        .chain(frets.into_iter().map(|fret| json!(fret)))
                        .collect(),
                ),
            ));
        }
        rows.push(choices("Attack", "/attack", &["pluck", "tap"], true));
        rows.push(choices(
            "Transition",
            "/transition",
            &["hammer_on", "pull_off", "slide"],
            true,
        ));
        rows.push(field(
            "Palm mute",
            "/palm_mute",
            FieldKind::Choices(vec![json!(false), json!(true)]),
        ));
        rows.push(choices(
            "Harmonic",
            "/harmonic",
            &["natural", "artificial", "pinch"],
            true,
        ));
        rows.push(choices(
            "Vibrato",
            "/vibrato",
            &["normal", "wide", "narrow"],
            true,
        ));
        rows.push(number(
            "Bend semitones",
            "/bend/semitones",
            -24.0,
            24.0,
            0.5,
        ));
        rows.push(field(
            "Bend release",
            "/bend/release",
            FieldKind::Choices(vec![json!(false), json!(true)]),
        ));
        if let Some(points) = menu.draft.pointer("/bend/points").and_then(Value::as_array) {
            for index in 0..points.len() {
                rows.push(number(
                    &format!("Bend point {}: offset", index + 1),
                    &format!("/bend/points/{index}/offset"),
                    0.0,
                    1.0,
                    0.05,
                ));
                rows.push(number(
                    &format!("Bend point {}: semitones", index + 1),
                    &format!("/bend/points/{index}/semitones"),
                    -24.0,
                    24.0,
                    0.5,
                ));
            }
        }
        rows.push(field("Add bend point", "/bend/points", FieldKind::AddPoint));
        rows.push(choices("Motion", "/motion/kind", &["trill"], true));
        rows.push(number(
            "Motion target MIDI",
            "/motion/target",
            0.0,
            127.0,
            1.0,
        ));
        if track.kind == InstrumentKind::Percussion {
            let lanes = track
                .kit
                .as_ref()
                .map(|kit| {
                    std::iter::once(Value::Null)
                        .chain((0..kit.lanes).map(|lane| json!(lane)))
                        .collect()
                })
                .unwrap_or_else(|| vec![Value::Null]);
            rows.push(field("Lane override", "/lane", FieldKind::Choices(lanes)));
            let pieces = track
                .kit
                .as_ref()
                .map(|kit| {
                    kit.pieces
                        .iter()
                        .map(|piece| json!(piece.name))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            rows.push(field(
                "Kit piece",
                "/piece",
                FieldKind::Choices(pieces.clone()),
            ));
            let optional = std::iter::once(Value::Null)
                .chain(pieces)
                .collect::<Vec<_>>();
            rows.push(field("Roll", "/roll", FieldKind::Choices(optional.clone())));
            rows.push(field(
                "Alternating roll (droll)",
                "/droll",
                FieldKind::Choices(optional),
            ));
            rows.push(choices(
                "Percussion dynamics",
                "/percussion_dynamics",
                &["normal", "accent", "ghost"],
                true,
            ));
            rows.push(choices(
                "Percussion grace",
                "/percussion_grace",
                &["flam", "drag"],
                true,
            ));
            rows.push(choices(
                "Technique",
                "/percussion_technique",
                &["buzz", "cymbal_choke"],
                true,
            ));
            rows.push(choices("Sticking", "/sticking", &["right", "left"], true));
            rows.push(choices(
                "Hi-hat",
                "/hi_hat",
                &["open", "closed", "pedal"],
                true,
            ));
        }
        rows.push(field("Clear all hints", "", FieldKind::ClearHints));
    }
    rows
}

/// Set a leaf value, initializing optional compound settings with valid editable defaults. AI_CODE
fn set_value(draft: &mut Value, path: &str, value: Value) {
    for (parent, initial) in [
        ("tuplet", json!({"actual":3,"normal":2})),
        (
            "grace",
            json!({"kind":"acciaccatura","slash":false,"principal":null,"order":0}),
        ),
        ("bend", json!({"semitones":1.0,"release":false,"points":[]})),
        ("motion", json!({"kind":"trill","target":60})),
    ] {
        if path.starts_with(&format!("/{parent}/")) && draft.get(parent).is_none_or(Value::is_null)
        {
            draft[parent] = initial;
        }
    }
    if let Some(target) = draft.pointer_mut(path) {
        *target = value;
    } else if let Some(key) = path.strip_prefix('/').filter(|key| !key.contains('/')) {
        draft[key] = value;
    }
}

/// Adjust a draft field; compound guidance remains separate from written pitch. AI_CODE
fn adjust(document: &EditorDocument, menu: &mut EventInspector, row: &Field, delta: i32) {
    if matches!(row.kind, FieldKind::ClearHints) {
        if matches!(menu.target, EditorTextTarget::ScoreDetails(_)) {
            if let Some(fields) = menu.draft.as_object_mut() {
                fields.retain(|key, _| EDITOR_NOTATION_FIELDS.contains(&key.as_str()) || key == "note" || key == "piece");
            }
        } else {
            let piece = menu.draft.get("piece").cloned();
            menu.draft = json!({});
            if let Some(piece) = piece {
                menu.draft["piece"] = piece;
            }
        }
        return;
    }
    let mut current = menu
        .draft
        .pointer(&row.path)
        .cloned()
        .unwrap_or(Value::Null);
    if row.path == "/notehead" && current.is_null() {
        current = json!(draft_notehead(menu));
    }
    let value = match &row.kind {
        FieldKind::Choices(values) if !values.is_empty() => {
            if row.path == "/note" && !values.contains(&current) {
                let pitch = current.as_u64().unwrap_or(0);
                if delta > 0 {
                    values.iter().find(|value| value.as_u64().is_some_and(|candidate| candidate > pitch))
                        .unwrap_or(&values[0]).clone()
                } else {
                    values.iter().rev().find(|value| value.as_u64().is_some_and(|candidate| candidate < pitch))
                        .unwrap_or(&values[values.len() - 1]).clone()
                }
            } else {
                let index = values.iter().position(|value| *value == current).unwrap_or(0);
                values[(index as i32 + delta).rem_euclid(values.len() as i32) as usize].clone()
            }
        }
        FieldKind::Number {
            minimum,
            maximum,
            step,
        } => {
            let next = (current.as_f64().unwrap_or(*minimum) + f64::from(delta) * step)
                .clamp(*minimum, *maximum);
            if *step == 1.0 {
                json!(next as i64)
            } else {
                json!((next * 100.0).round() / 100.0)
            }
        }
        FieldKind::Articulation(mark) => {
            let mut marks = current.as_array().cloned().unwrap_or_default();
            if marks.contains(&json!(mark)) {
                marks.retain(|value| *value != json!(mark));
            } else {
                marks.push(json!(mark));
            }
            Value::Array(marks)
        }
        FieldKind::AddPoint => {
            let mut points = current.as_array().cloned().unwrap_or_default();
            let offset = points
                .last()
                .and_then(|point| point["offset"].as_f64())
                .unwrap_or(0.0);
            points.push(json!({"offset":offset,"semitones":1.0}));
            Value::Array(points)
        }
        _ => return,
    };
    if row.path == "/grace/kind" && value.is_null() {
        menu.draft["grace"] = Value::Null;
        return;
    }
    if row.path == "/motion/kind" && value.is_null() {
        menu.draft["motion"] = Value::Null;
        return;
    }
    if row.path == "/note" && value != current {
        let previous_string = menu.draft.get("preferred_string").and_then(Value::as_u64)
            .and_then(|string| usize::try_from(string).ok());
        let previous_fret = menu.draft.get("preferred_fret").and_then(Value::as_i64);
        menu.draft["spelling"] = Value::Null;
        if let Some(string) = previous_string
            && let Some(track) = document.chart.tracks.get(document.track_focus)
            && let Some(notes) = track.tuning.as_ref().and_then(|tuning| tuning.open_midi().ok())
            && let Some(pitch) = value.as_i64()
        {
            let candidates = notes.iter().enumerate().filter_map(|(index, open)| {
                let fret = pitch - i64::from(*open) - i64::from(track.capo.unwrap_or(0));
                (0..=24).contains(&fret).then_some((index, fret))
            });
            let selected = candidates.min_by_key(|(index, fret)| (
                index.abs_diff(string),
                previous_fret.map_or(0, |old| fret.abs_diff(old)),
                *index,
            ));
            if let Some((index, fret)) = selected {
                menu.draft["preferred_string"] = json!(index);
                menu.draft["preferred_fret"] = json!(fret);
            } else {
                menu.draft["preferred_string"] = Value::Null;
                menu.draft.as_object_mut().map(|fields| fields.remove("preferred_fret"));
            }
        }
    }
    set_value(&mut menu.draft, &row.path, value);
    if row.path == "/roll" {
        menu.draft["droll"] = Value::Null;
    }
    if row.path == "/droll" {
        menu.draft["roll"] = Value::Null;
    }
    if row.path == "/preferred_fret" {
        if menu.draft["preferred_fret"].is_null() {
            menu.draft["preferred_string"] = Value::Null;
            menu.draft
                .as_object_mut()
                .map(|fields| fields.remove("preferred_fret"));
        } else if let EditorTextTarget::ScorePerformance(source)
        | EditorTextTarget::ScoreDetails(source) = menu.target
            && let Some(track) = document.chart.tracks.get(document.track_focus)
            && let Some(pitch) = editor_source_event(track, source).and_then(|event| draft_pitch(menu, event))
            && let Some(notes) = track
                .tuning
                .as_ref()
                .and_then(|tuning| tuning.open_midi().ok())
            && let Some(fret) = menu.draft["preferred_fret"].as_i64()
            && let Some(string) = notes.iter().position(|open| {
                i64::from(pitch) - i64::from(*open) - i64::from(track.capo.unwrap_or(0)) == fret
            })
        {
            menu.draft["preferred_string"] = json!(string);
        }
    }
    if row.path == "/preferred_string" {
        menu.draft
            .as_object_mut()
            .map(|fields| fields.remove("preferred_fret"));
        let source = match menu.target {
            EditorTextTarget::ScorePerformance(source)
            | EditorTextTarget::ScoreDetails(source) => source,
            _ => return,
        };
        if let Some(track) = document.chart.tracks.get(document.track_focus)
            && let Some(event) = editor_source_event(track, source)
            && let Some(string) = menu.draft["preferred_string"].as_u64()
            && let Some(open) = track
                .tuning
                .as_ref()
                .and_then(|tuning| tuning.open_midi().ok())
                .and_then(|notes| notes.get(string as usize).copied())
            && let Some(pitch) = draft_pitch(menu, event)
        {
            menu.draft["preferred_fret"] =
                json!(i16::from(pitch) - i16::from(open) - i16::from(track.capo.unwrap_or(0)));
        }
    }
}

/// Clear optional settings without deleting the event or unrelated draft fields. AI_CODE
fn clear(menu: &mut EventInspector, row: &Field) {
    if matches!(row.kind, FieldKind::ClearHints | FieldKind::Section) {
        return;
    }
    if let FieldKind::Articulation(mark) = row.kind {
        if let Some(marks) = menu.draft["articulations"].as_array_mut() {
            marks.retain(|value| *value != json!(mark));
        }
    } else if row.path.starts_with("/bend/points/") {
        if let Some(index) = row
            .path
            .split('/')
            .nth(3)
            .and_then(|index| index.parse::<usize>().ok())
            && let Some(points) = menu
                .draft
                .pointer_mut("/bend/points")
                .and_then(Value::as_array_mut)
            && index < points.len()
        {
            points.remove(index);
        }
    } else if row.path.contains('/') && row.path[1..].contains('/') {
        let parent = row.path.split('/').nth(1).unwrap_or("");
        menu.draft[parent] = Value::Null;
    } else {
        let value = match row.path.as_str() {
            "/length" => json!(4),
            "/notehead" => json!("standard"),
            "/voice" | "/staff" => json!(1),
            "/dots" => json!(0),
            "/tied" | "/palm_mute" => json!(false),
            "/piece" | "/note" => return,
            _ => Value::Null,
        };
        set_value(&mut menu.draft, &row.path, value);
        if matches!(row.path.as_str(), "/preferred_string" | "/preferred_fret") {
            menu.draft["preferred_string"] = Value::Null;
            menu.draft
                .as_object_mut()
                .map(|fields| fields.remove("preferred_fret"));
        }
    }
}

/// Handle the field menu before global navigation or instrument tools can consume its keys.
/// `entered`/`clicked` carry the mouse option that the cursor moved onto or clicked this
/// frame; hovering focuses a row and clicking activates it. AI_CODE
pub(super) fn input(
    document: &mut EditorDocument,
    keyboard: &ButtonInput<KeyCode>,
    entered: Option<usize>,
    clicked: Option<usize>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        document.inspector = None;
        return;
    }
    if keyboard.just_pressed(KeyCode::Enter) {
        if let Err(error) = apply(document) {
            document.status = error;
        }
        return;
    }
    let Some(mut menu) = document.inspector.take() else {
        return;
    };
    let rows = fields(document, &menu);
    if rows.is_empty() {
        return;
    }
    menu.focus = menu.focus.min(rows.len() - 1);
    if keyboard.just_pressed(KeyCode::ArrowUp) {
        menu.focus = (menu.focus + rows.len() - 1) % rows.len();
    }
    if keyboard.just_pressed(KeyCode::ArrowDown) {
        menu.focus = (menu.focus + 1) % rows.len();
    }
    if keyboard.just_pressed(KeyCode::Home) {
        menu.focus = 0;
    }
    if keyboard.just_pressed(KeyCode::End) {
        menu.focus = rows.len() - 1;
    }
    if keyboard.just_pressed(KeyCode::PageUp) {
        menu.focus = menu.focus.saturating_sub(10);
    }
    if keyboard.just_pressed(KeyCode::PageDown) {
        menu.focus = (menu.focus + 10).min(rows.len() - 1);
    }
    if let Some(option) = entered.or(clicked).filter(|option| *option < rows.len()) {
        menu.focus = option;
    }
    let activate = keyboard.just_pressed(KeyCode::F2)
        || clicked.is_some_and(|option| option < rows.len());
    let row = &rows[menu.focus];
    if keyboard.just_pressed(KeyCode::Delete) {
        clear(&mut menu, row);
    }
    if keyboard.just_pressed(KeyCode::ArrowLeft) {
        adjust(document, &mut menu, row, -1);
    }
    if keyboard.just_pressed(KeyCode::ArrowRight) {
        adjust(document, &mut menu, row, 1);
    }
    if activate {
        match row.kind {
            FieldKind::Text | FieldKind::Number { .. } => {
                let value = menu.draft.pointer(&row.path).unwrap_or(&Value::Null);
                let buffer = value.as_str().map(str::to_owned).unwrap_or_else(|| {
                    if value.is_null() {
                        String::new()
                    } else {
                        value.to_string()
                    }
                });
                document.event_text_cursor = Some(buffer.len());
                document.text_entry = Some(EditorTextEntry {
                    target: EditorTextTarget::InspectorValue,
                    buffer,
                });
            }
            _ => adjust(document, &mut menu, row, 1),
        }
    }
    document.inspector = Some(menu);
}

/// Commit the complete note draft, retaining it if validation fails. AI_CODE
pub(super) fn apply(document: &mut EditorDocument) -> Result<(), String> {
    let menu = document.inspector.as_ref().ok_or("No note menu")?;
    let target = menu.target;
    let draft = menu.draft.to_string();
    replace_score_section(document, target, &draft)?;
    document.inspector = None;
    document.status = "Note updated".into();
    Ok(())
}

/// Commit a scalar text entry back into the draft; failures keep the field open for correction. AI_CODE
pub(super) fn commit_value(document: &mut EditorDocument, buffer: &str) -> Result<(), String> {
    let mut menu = document.inspector.take().ok_or("No note menu")?;
    let rows = fields(document, &menu);
    let result = (|| {
        let row = rows.get(menu.focus).ok_or("No selected field")?;
        let value = match row.kind {
            FieldKind::Text => {
                if buffer.trim().is_empty() {
                    Value::Null
                } else {
                    json!(buffer.trim())
                }
            }
            FieldKind::Number {
                minimum,
                maximum,
                step,
            } => {
                let number = buffer.trim().parse::<f64>().map_err(|_| "Enter a number")?;
                if !number.is_finite()
                    || number < minimum
                    || number > maximum
                    || (step == 1.0 && number.fract() != 0.0)
                {
                    return Err(format!("Enter a value from {minimum} to {maximum}"));
                }
                if step == 1.0 {
                    json!(number as i64)
                } else {
                    json!(number)
                }
            }
            _ => return Err("This field uses arrow-key choices".into()),
        };
        set_value(&mut menu.draft, &row.path, value);
        Ok(())
    })();
    document.inspector = Some(menu);
    result
}

/// Format field values as musical labels rather than JSON syntax. AI_CODE
fn display_value(menu: &EventInspector, row: &Field) -> String {
    let value = menu.draft.pointer(&row.path).unwrap_or(&Value::Null);
    if row.path == "/notehead" && value.is_null() {
        return draft_notehead(menu).into();
    }
    if let FieldKind::Articulation(mark) = row.kind {
        return if value
            .as_array()
            .is_some_and(|marks| marks.contains(&json!(mark)))
        {
            "On"
        } else {
            "Off"
        }
        .into();
    }
    if matches!(
        row.kind,
        FieldKind::AddPoint
            | FieldKind::ClearHints
            | FieldKind::Section
    ) {
        return String::new();
    }
    if value.is_null() {
        return "None".into();
    }
    if row.path == "/note" {
        if let Some(pitch) = value.as_u64().and_then(|pitch| u8::try_from(pitch).ok()) {
            return format!("{} (MIDI {pitch})", midi_note_name(pitch));
        }
    }
    if row.path == "/length" {
        return match value.as_u64() {
            Some(1) => "Whole",
            Some(2) => "Half",
            Some(4) => "Quarter",
            Some(8) => "Eighth",
            _ => "Sixteenth",
        }
        .into();
    }
    if row.path == "/spelling" {
        let alter = value["alter"].as_i64().unwrap_or(0);
        let accidental = match alter {
            -2 => "bb",
            -1 => "b",
            1 => "#",
            2 => "##",
            _ => "",
        };
        return format!(
            "{}{accidental}{}",
            value["step"].as_str().unwrap_or("?"),
            value["octave"]
        );
    }
    if row.path == "/preferred_string" {
        return format!("String {}", value.as_u64().unwrap_or(0) + 1);
    }
    if let Some(flag) = value.as_bool() {
        return if flag { "On" } else { "Off" }.into();
    }
    value
        .as_str()
        .map(|text| text.replace('_', " "))
        .unwrap_or_else(|| value.to_string())
}

/// Per-line mouse map matching [`display`]'s visible page: rows begin on text line 3 and
/// map to their absolute field indices. AI_CODE
pub(super) fn mouse_lines(document: &EditorDocument) -> Vec<Option<usize>> {
    let Some(menu) = &document.inspector else {
        return Vec::new();
    };
    let rows = fields(document, menu);
    let page_start = menu.focus / 10 * 10;
    let mut lines = vec![None; 3];
    lines.extend((page_start..rows.len().min(page_start + 10)).map(Some));
    lines
}

/// Display a fixed-size page of fields, keeping long menus within the editor viewport. AI_CODE
pub(super) fn display(document: &EditorDocument) -> Text {
    let Some(menu) = &document.inspector else {
        return Text::new("");
    };
    let rows = fields(document, menu);
    let page_start = menu.focus / 10 * 10;
    let section = if matches!(menu.target, EditorTextTarget::ScoreDetails(_)) {
        "NOTE DETAILS"
    } else if matches!(menu.target, EditorTextTarget::ScoreNotation(_)) {
        "NOTE NOTATION"
    } else {
        "PERFORMANCE AND GUIDANCE"
    };
    let source = match menu.target {
        EditorTextTarget::ScoreNotation(source)
        | EditorTextTarget::ScorePerformance(source)
        | EditorTextTarget::ScoreDetails(source) => {
            Some(source)
        }
        _ => None,
    };
    let event = document
        .chart
        .tracks
        .get(document.track_focus)
        .and_then(|track| source.and_then(|source| editor_source_event(track, source)));
    let identity = event
        .map(|event| {
            format!(
                "{}  |  Tick {}",
                event.id.as_deref().unwrap_or("Note"),
                event.start
            )
        })
        .unwrap_or_else(|| "Note unavailable".into());
    let rows_text = rows
        .iter()
        .enumerate()
        .skip(page_start)
        .take(10)
        .map(|(index, row)| {
            format!(
                "{} {:<28} {}",
                if index == menu.focus { ">" } else { " " },
                row.label,
                display_value(menu, row)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let controls = if document.text_entry.is_some() {
        "Enter/Tab: accept field  Esc: cancel field"
    } else {
        "Enter: apply  Esc: discard  F2: edit field"
    };
    Text::new(format!(
        "{}  //  {section}\n{identity}  |  Page {} of {}\n\n{rows_text}\n\n{controls}\n{}",
        document.chart.title,
        page_start / 10 + 1,
        rows.len().div_ceil(10),
        document.status
    ))
}

/// Pitch choices honor tuning and capo, and remap guidance against the draft pitch. AI_CODE
#[test]
fn note_details_pitch_remaps_playable_string_and_keeps_other_hints() {
    let mut document = new_chart_document();
    let mut track = new_track(InstrumentKind::Strings);
    track.tuning = Some(Tuning { strings: vec!["E2".into(), "A2".into(), "D3".into()] });
    track.capo = Some(2);
    document.chart.tracks.push(track);
    assert!(sheet_edit_pitch(&mut document, 0, 47, &SheetTools::default()));
    document.chart.tracks[0].notes[0].performance = Some(PerformanceHints {
        preferred_string: Some(1), palm_mute: true, ..default()
    });
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let row = rows.iter().find(|row| row.path == "/note").unwrap();
    assert_eq!(display_value(&menu, row), "B2 (MIDI 47)");
    let FieldKind::Choices(choices) = &row.kind else { panic!("note must use choices") };
    assert_eq!(choices.first(), Some(&json!(42)));
    assert_eq!(choices.last(), Some(&json!(76)));
    assert!(!choices.contains(&json!(41)));
    adjust(&document, &mut menu, row, 1);
    assert_eq!(menu.draft["preferred_string"], 1);
    assert_eq!(menu.draft["preferred_fret"], 1);
    adjust(&document, &mut menu, row, -1);
    adjust(&document, &mut menu, row, -1);
    assert_eq!(menu.draft["note"], 46);
    assert_eq!(menu.draft["preferred_string"], 0);
    assert_eq!(menu.draft["preferred_fret"], 4);
    assert!(document.chart.tracks[0].notes[0].note() == Some(47));
    let rows = fields(&document, &menu);
    let string = rows.iter().find(|row| row.path == "/preferred_string").unwrap();
    let FieldKind::Choices(strings) = &string.kind else { panic!("string must use choices") };
    assert!(!strings.contains(&json!(1)));
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    let event = &document.chart.tracks[0].notes[0];
    assert_eq!(event.note(), Some(46));
    assert_eq!(event.performance.as_ref().unwrap().preferred_string, Some(0));
    assert!(event.performance.as_ref().unwrap().palm_mute);
}

/// Notehead choices are transactional and preserve legacy harmonic guidance. AI_CODE
#[test]
fn note_details_notehead_override_preserves_harmonic_hints() {
    let mut document = new_chart_document();
    let mut track = new_track(InstrumentKind::Strings);
    track.notes = serde_json::from_str(r#"[
        {"start":0,"length":4,"note":"E2","performance":{"harmonic":"natural","palm_mute":true}}
    ]"#).unwrap();
    document.chart.tracks.push(track);
    let target = EditorTextTarget::ScoreDetails(EventSource::Track(0));
    assert_eq!(document.chart.tracks[0].notes[0].written_notehead(), Notehead::Harmonic);
    open(&mut document, target).unwrap();
    apply(&mut document).unwrap();
    assert!(serde_json::to_value(&document.chart.tracks[0].notes[0]).unwrap().get("notehead").is_none());

    for apply_changes in [false, true] {
        open(&mut document, target).unwrap();
        let menu = document.inspector.as_ref().unwrap();
        let rows = fields(&document, menu);
        let head = rows.iter().position(|row| row.path == "/notehead").unwrap();
        assert_eq!(display_value(menu, &rows[head]), "harmonic");
        document.inspector.as_mut().unwrap().focus = head;
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ArrowRight);
        input(&mut document, &keys, None, None);
        assert_eq!(document.chart.tracks[0].notes[0].written_notehead(), Notehead::Harmonic);
        let menu = document.inspector.as_ref().unwrap();
        assert_eq!(display_value(menu, &fields(&document, menu)[head]), "standard");
        keys.reset_all();
        keys.press(if apply_changes { KeyCode::Enter } else { KeyCode::Escape });
        input(&mut document, &keys, None, None);
        assert_eq!(document.chart.tracks[0].notes[0].written_notehead(),
            if apply_changes { Notehead::Standard } else { Notehead::Harmonic });
    }

    let event = &document.chart.tracks[0].notes[0];
    assert_eq!(event.performance.as_ref().unwrap().harmonic, Some(HarmonicKind::Natural));
    assert!(event.performance.as_ref().unwrap().palm_mute);
    let saved = serde_json::to_value(event).unwrap();
    assert_eq!(saved["notehead"], "standard");
    let reloaded: ChartEvent = serde_json::from_value(saved).unwrap();
    assert_eq!(reloaded.written_notehead(), Notehead::Standard);
    assert_eq!(reloaded.performance.unwrap().harmonic, Some(HarmonicKind::Natural));
}

/// Default heads cycle through the supported shapes without altering pitch or hints. AI_CODE
#[test]
fn note_details_cycles_notehead_shapes() {
    let mut document = new_chart_document();
    document.chart.tracks.push(new_track(InstrumentKind::Voice));
    assert!(sheet_edit_pitch(&mut document, 0, 60, &SheetTools::default()));
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let head = rows.iter().find(|row| row.path == "/notehead").unwrap();
    assert_eq!(display_value(&menu, head), "standard");
    adjust(&document, &mut menu, head, 1);
    assert_eq!(display_value(&menu, head), "unpitched");
    document.inspector = Some(menu);
    apply(&mut document).unwrap();
    assert_eq!(document.chart.tracks[0].notes[0].written_notehead(), Notehead::Unpitched);
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let head = rows.iter().find(|row| row.path == "/notehead").unwrap();
    adjust(&document, &mut menu, head, 1);
    assert_eq!(display_value(&menu, head), "harmonic");
    document.inspector = Some(menu);
    apply(&mut document).unwrap();
    let event = &document.chart.tracks[0].notes[0];
    assert_eq!(event.written_notehead(), Notehead::Harmonic);
    assert_eq!(event.note(), Some(60));
    assert!(event.performance.as_ref().is_none_or(|hints| hints.harmonic.is_none()));
}

/// Capo-extended notes remain playable through validation and gameplay projection. AI_CODE
#[test]
fn note_details_capo_high_fret_is_playable() {
    let mut document = new_chart_document();
    let mut track = new_track(InstrumentKind::Strings);
    track.tuning = Some(Tuning { strings: vec!["E2".into()] });
    track.capo = Some(2);
    document.chart.tracks.push(track);
    assert!(sheet_edit_pitch(&mut document, 0, 65, &SheetTools::default()));
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let row = rows.iter().find(|row| row.path == "/note").unwrap();
    adjust(&document, &mut menu, row, 1);
    assert_eq!(menu.draft["note"], 66);
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    let notes = document.chart.string_notes();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].fret, 24);
}

/// Clearing hints retains edits to pitch and notation in the combined draft. AI_CODE
#[test]
fn note_details_clear_hints_preserves_pitch_and_notation() {
    let mut document = new_chart_document();
    document.chart.tracks.push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(&mut document, 0, 40, &SheetTools::default()));
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    adjust(&document, &mut menu, rows.iter().find(|row| row.path == "/note").unwrap(), 1);
    adjust(&document, &mut menu, rows.iter().find(|row| row.path == "/attack").unwrap(), 1);
    adjust(&document, &mut menu, rows.iter().find(|row| matches!(row.kind, FieldKind::ClearHints)).unwrap(), 1);
    assert_eq!(menu.draft["note"], 41);
    assert_eq!(menu.draft["length"], 4);
    assert!(menu.draft.get("attack").is_none());
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    assert_eq!(document.chart.tracks[0].notes[0].note(), Some(41));
}

/// Voice choices use the declared range, including the lowest MIDI octave. AI_CODE
#[test]
fn note_details_voice_range_and_cancel() {
    let mut document = new_chart_document();
    let mut track = new_track(InstrumentKind::Voice);
    track.vocal_range = Some(VocalRange { low: "C-1".into(), high: "D-1".into() });
    document.chart.tracks.push(track);
    assert!(sheet_edit_pitch(&mut document, 0, 0, &SheetTools::default()));
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let row = rows.iter().find(|row| row.path == "/note").unwrap();
    let FieldKind::Choices(choices) = &row.kind else { panic!("note must use choices") };
    assert_eq!(choices, &vec![json!(0), json!(1), json!(2)]);
    assert_eq!(display_value(&menu, row), "C-1 (MIDI 0)");
    adjust(&document, &mut menu, row, 1);
    assert_eq!(menu.draft["note"], 1);
    assert_eq!(document.chart.tracks[0].notes[0].note(), Some(0));
}

/// Pitch changes cannot invalidate an explicit tie or bypass playability validation. AI_CODE
#[test]
fn note_details_rejects_unplayable_pitch_and_broken_tie() {
    let mut document = new_chart_document();
    document.chart.tracks.push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(&mut document, 0, 40, &SheetTools::default()));
    assert!(sheet_edit_pitch(&mut document, 960, 40, &SheetTools::default()));
    let track = &mut document.chart.tracks[0];
    track.ties.push(EventRelation {
        from: track.notes[0].id.clone().unwrap(),
        to: track.notes[1].id.clone().unwrap(),
    });
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let mut menu = document.inspector.take().unwrap();
    let before = serde_json::to_value(&document.chart).unwrap();
    menu.draft["note"] = json!(1);
    assert!(replace_score_section(&mut document, menu.target, &menu.draft.to_string()).is_err());
    menu.draft["note"] = json!(41);
    assert!(replace_score_section(&mut document, menu.target, &menu.draft.to_string()).is_err());
    assert_eq!(serde_json::to_value(&document.chart).unwrap(), before);
}

/// Combined note-details menus expose notation and performance in separate labeled sections. AI_CODE
#[test]
fn combined_note_menu_has_both_sections() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    open(
        &mut document,
        EditorTextTarget::ScoreDetails(EventSource::Track(0)),
    )
    .unwrap();
    let menu = document.inspector.as_ref().unwrap();
    let rows = fields(&document, menu);
    assert!(rows.iter().any(|row| row.label == "NOTATION"));
    assert!(rows.iter().any(|row| row.label == "PERFORMANCE"));
    assert!(rows.iter().any(|row| row.path == "/dynamic"));
    assert!(rows.iter().any(|row| row.path == "/attack"));
    assert!(!rows.iter().any(|row| row.label == "Apply changes"));
}

/// Dynamic choices update only the draft until committed, preserving pitch and hints. AI_CODE
#[test]
fn notation_menu_sets_mf_transactionally() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    open(
        &mut document,
        EditorTextTarget::ScoreNotation(EventSource::Track(0)),
    )
    .unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    let dynamic = rows.iter().find(|row| row.path == "/dynamic").unwrap();
    for _ in 0..4 {
        adjust(&document, &mut menu, dynamic, 1);
    }
    assert_eq!(menu.draft["dynamic"], "mf");
    assert!(document.chart.tracks[0].notes[0].dynamic.is_none());
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    assert_eq!(
        document.chart.tracks[0].notes[0].dynamic,
        Some(DynamicLevel::Mf)
    );
    assert_eq!(document.chart.tracks[0].notes[0].note(), Some(61));
}

/// Keyboard menus select mf, apply, and cancel without forwarding keys to track navigation. AI_CODE
#[test]
fn note_menu_keyboard_applies_dynamic_and_cancels_draft() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    select_next_note_at_cursor(&mut document);
    document.dirty = false;
    let mut app = App::new();
    app.add_message::<KeyboardInput>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(document)
        .insert_resource(EditorLibraries {
            tunings: Vec::new(),
            kits: Vec::new(),
        })
        .add_systems(Update, editor_tracks_input);
    {
        let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keyboard.press(KeyCode::ControlLeft);
        keyboard.press(KeyCode::KeyE);
    }
    app.update();
    assert!(
        app.world()
            .resource::<EditorDocument>()
            .text_entry
            .is_none()
    );
    for key in [
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
        KeyCode::ArrowDown,
        KeyCode::ArrowRight,
        KeyCode::ArrowRight,
        KeyCode::ArrowRight,
        KeyCode::ArrowRight,
        KeyCode::Enter,
    ] {
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(key);
        }
        app.update();
    }
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_none());
    assert_eq!(
        document.chart.tracks[0].notes[0].dynamic,
        Some(DynamicLevel::Mf)
    );
    assert_eq!(document.track_focus, 0);
    assert_eq!(document.current_tick, 0);
    let before = serde_json::to_string(&document.chart).unwrap();
    open(
        &mut app.world_mut().resource_mut::<EditorDocument>(),
        EditorTextTarget::ScoreDetails(EventSource::Track(0)),
    )
    .unwrap();
    for key in [KeyCode::ArrowDown, KeyCode::ArrowRight, KeyCode::Escape] {
        {
            let mut keyboard = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keyboard.reset_all();
            keyboard.press(key);
        }
        app.update();
    }
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_none());
    assert_eq!(serde_json::to_string(&document.chart).unwrap(), before);
}

/// Scalar entry accepts or cancels only the field, leaving the full draft open. AI_CODE
#[test]
fn note_menu_scalar_entry_accepts_or_cancels_the_field() {
    let mut document = new_chart_document();
    document.chart.tracks.push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(&mut document, 0, 61, &SheetTools::default()));
    open(&mut document, EditorTextTarget::ScoreDetails(EventSource::Track(0))).unwrap();
    let menu = document.inspector.as_ref().unwrap();
    let dots = fields(&document, menu).iter().position(|row| row.path == "/dots").unwrap();
    document.inspector.as_mut().unwrap().focus = dots;

    let mut app = App::new();
    app.add_message::<KeyboardInput>()
        .insert_resource(ButtonInput::<KeyCode>::default())
        .insert_resource(document)
        .insert_resource(EditorLibraries { tunings: Vec::new(), kits: Vec::new() })
        .add_systems(Update, editor_tracks_input);

    for (key, value) in [(KeyCode::F2, None), (KeyCode::Enter, Some("1"))] {
        if let Some(value) = value {
            app.world_mut().resource_mut::<EditorDocument>().text_entry.as_mut().unwrap().buffer = value.into();
        }
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    }
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_some());
    assert!(document.text_entry.is_none());
    assert_eq!(document.inspector.as_ref().unwrap().draft["dots"], 1);
    assert_eq!(document.chart.tracks[0].notes[0].dots, 0);

    for (key, value) in [(KeyCode::F2, None), (KeyCode::Enter, Some("255"))] {
        if let Some(value) = value {
            app.world_mut().resource_mut::<EditorDocument>().text_entry.as_mut().unwrap().buffer = value.into();
        }
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    }
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_some());
    assert!(document.text_entry.is_some());
    assert_eq!(document.inspector.as_ref().unwrap().draft["dots"], 1);
    assert!(document.status.contains("Enter a value"));

    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::Escape);
    }
    app.update();
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_some());
    assert!(document.text_entry.is_none());
    assert_eq!(document.inspector.as_ref().unwrap().draft["dots"], 1);
    assert_eq!(document.chart.tracks[0].notes[0].dots, 0);

    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(KeyCode::Enter);
    }
    app.update();
    let document = app.world().resource::<EditorDocument>();
    assert!(document.inspector.is_none());
    assert_eq!(document.chart.tracks[0].notes[0].dots, 1);
}

/// Guidance choices derive matching frets and preserve all hidden or unrelated hints. AI_CODE
#[test]
fn performance_menu_preserves_hints_and_resolves_string() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    document.chart.tracks[0].tuning = Some(Tuning {
        strings: ["A0", "D1", "G1", "C2", "F2"].map(str::to_owned).to_vec(),
    });
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        26,
        &SheetTools::default()
    ));
    replace_score_section(&mut document, EditorTextTarget::ScorePerformance(EventSource::Track(0)),
        r#"{"palm_mute":true,"vibrato":"wide","bend":{"semitones":2,"points":[{"offset":0,"semitones":0},{"offset":1,"semitones":2}]}}"#).unwrap();
    open(
        &mut document,
        EditorTextTarget::ScorePerformance(EventSource::Track(0)),
    )
    .unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    adjust(
        &document,
        &mut menu,
        rows.iter()
            .find(|row| row.path == "/preferred_string")
            .unwrap(),
        1,
    );
    assert_eq!(menu.draft["preferred_string"], 0);
    assert_eq!(menu.draft["preferred_fret"], 5);
    adjust(
        &document,
        &mut menu,
        rows.iter().find(|row| row.path == "/attack").unwrap(),
        1,
    );
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    let event = &document.chart.tracks[0].notes[0];
    let hints = event.performance.as_ref().unwrap();
    assert_eq!(hints.attack, Some(NoteAttack::Pluck));
    assert!(hints.palm_mute);
    assert_eq!(hints.vibrato, Some(VibratoKind::Wide));
    assert_eq!(hints.bend.as_ref().unwrap().points.len(), 2);
    assert_eq!(event.note(), Some(26));
    assert_eq!(event.start, 0);
}

/// Scalar entry uses plain numbers and validates before changing the draft. AI_CODE
#[test]
fn note_menu_numeric_entry_validates_and_returns_to_menu() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    open(
        &mut document,
        EditorTextTarget::ScoreNotation(EventSource::Track(0)),
    )
    .unwrap();
    document.inspector.as_mut().unwrap().focus = 2;
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::F2);
    input(&mut document, &keys, None, None);
    assert!(matches!(
        document.text_entry.as_ref().unwrap().target,
        EditorTextTarget::InspectorValue
    ));
    assert!(commit_value(&mut document, "255").is_err());
    assert_eq!(document.inspector.as_ref().unwrap().draft["dots"], 0);
    commit_value(&mut document, "2").unwrap();
    assert_eq!(document.inspector.as_ref().unwrap().draft["dots"], 2);
    assert_eq!(document.chart.tracks[0].notes[0].dots, 0);
    let mut menu = document.inspector.take().unwrap();
    let row = fields(&document, &menu)
        .into_iter()
        .find(|row| row.path == "/dots")
        .unwrap();
    clear(&mut menu, &row);
    assert_eq!(menu.draft["dots"], 0);
}

/// Apply keeps invalid drafts open, and the displayed menu uses musical labels rather than JSON. AI_CODE
#[test]
fn note_menu_invalid_apply_retains_draft() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    let before = serde_json::to_string(&document.chart).unwrap();
    open(
        &mut document,
        EditorTextTarget::ScoreNotation(EventSource::Track(0)),
    )
    .unwrap();
    document.inspector.as_mut().unwrap().draft["tuplet"] = json!({"actual":3,"normal":3});
    let mut keys = ButtonInput::<KeyCode>::default();
    keys.press(KeyCode::End);
    keys.press(KeyCode::Enter);
    input(&mut document, &keys, None, None);
    assert!(document.inspector.is_some());
    assert!(document.status.contains("tuplet"));
    assert_eq!(serde_json::to_string(&document.chart).unwrap(), before);
    keys.reset_all();
    keys.press(KeyCode::Home);
    input(&mut document, &keys, None, None);
    let text = display(&document);
    assert!(text.0.contains("Dynamic"));
    assert!(text.0.contains("Quarter"));
    assert!(!text.0.contains("{\""));
}

/// Mouse hover focuses a field without touching the draft; clicking activates it. AI_CODE
#[test]
fn note_menu_mouse_hover_focuses_and_click_activates() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Strings));
    assert!(sheet_edit_pitch(
        &mut document,
        0,
        61,
        &SheetTools::default()
    ));
    open(
        &mut document,
        EditorTextTarget::ScoreNotation(EventSource::Track(0)),
    )
    .unwrap();
    assert_eq!(mouse_lines(&document).get(3).copied().flatten(), Some(0));
    let menu = document.inspector.as_ref().unwrap();
    let dynamic = fields(&document, menu)
        .iter()
        .position(|row| row.path == "/dynamic")
        .unwrap();
    let keys = ButtonInput::<KeyCode>::default();
    let before = document.inspector.as_ref().unwrap().draft["dynamic"].clone();
    input(&mut document, &keys, Some(dynamic), None);
    assert_eq!(document.inspector.as_ref().unwrap().focus, dynamic);
    assert_eq!(document.inspector.as_ref().unwrap().draft["dynamic"], before);
    input(&mut document, &keys, None, Some(dynamic));
    assert_ne!(document.inspector.as_ref().unwrap().draft["dynamic"], before);
    assert!(document.chart.tracks[0].notes[0].dynamic.is_none());
}

/// Kit-derived roll choices stay exclusive, and clearing hints preserves the percussion mapping. AI_CODE
#[test]
fn performance_menu_kit_choices_and_clear_hints() {
    let mut document = new_chart_document();
    document
        .chart
        .tracks
        .push(new_track(InstrumentKind::Percussion));
    let piece = document.chart.tracks[0].kit.as_ref().unwrap().pieces[0]
        .name
        .clone();
    document.chart.tracks[0].notes = serde_json::from_value(json!([
        {"id":"drum-note","start":0,"length":4,"piece":piece}
    ]))
    .unwrap();
    open(
        &mut document,
        EditorTextTarget::ScorePerformance(EventSource::Track(0)),
    )
    .unwrap();
    let mut menu = document.inspector.take().unwrap();
    let rows = fields(&document, &menu);
    assert!(!rows.iter().any(|row| row.path == "/preferred_string"));
    adjust(
        &document,
        &mut menu,
        rows.iter().find(|row| row.path == "/roll").unwrap(),
        1,
    );
    assert_eq!(menu.draft["roll"], piece);
    adjust(
        &document,
        &mut menu,
        rows.iter().find(|row| row.path == "/droll").unwrap(),
        1,
    );
    assert!(menu.draft["roll"].is_null());
    assert_eq!(menu.draft["droll"], piece);
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    adjust(
        &document,
        &mut menu,
        rows.iter()
            .find(|row| matches!(row.kind, FieldKind::ClearHints))
            .unwrap(),
        1,
    );
    replace_score_section(&mut document, menu.target, &menu.draft.to_string()).unwrap();
    let event = &document.chart.tracks[0].notes[0];
    assert!(
        matches!(&event.content, NoteContent::Percussive { piece: mapped } if *mapped == piece)
    );
    assert!(event.performance.as_ref().unwrap().droll.is_none());
}
