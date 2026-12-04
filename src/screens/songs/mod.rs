use inlet::InletEvent;

use crate::*;

pub(crate) const CHART_HIT_LINE_Y: f32 = -250.0;
pub(crate) const CHART_NOTE_SPEED: f32 = 260.0;

/// AI_CODE
#[derive(Resource)]
pub(crate) struct SongMenuSelection {
    pub(crate) selected: usize,
    pub(crate) charts: Vec<Chart>,
    // \/ AI_CODE \/
    pub(crate) notice: Option<String>,
    // /\ AI_CODE /\
}

/// AI_CODE
#[derive(Resource)]
pub(crate) struct ChartSession {
    pub(crate) chart: Chart,
    pub(crate) started_at: f32,
    // \/ AI_CODE \/
    pub(crate) tuning_choice: TuningSetupChoice,
    pub(crate) runtime_performance: Result<Performance, Vec<String>>,
    // /\ AI_CODE /\
}

// \/ AI_CODE \/
/// A player's pre-play choice; physical preset changes are only applied after confirmation.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TuningSetupChoice {
    KeepCurrent,
    ApplyGlobalTransposition(i16),
    UseCompatiblePresets(Vec<TuningPresetSelection>),
}

/// One runtime slot to update after the player confirms manual physical retuning.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TuningPresetSelection {
    pub(crate) slot_index: usize,
    pub(crate) preset_name: String,
    pub(crate) tuning: Tuning,
}

/// One pre-play action paired with its displayed menu label.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct TuningSetupOption {
    pub(crate) label: String,
    pub(crate) choice: TuningSetupChoice,
}

/// Data retained while the optional pre-play tuning menu is open.
///
/// AI_CODE
#[derive(Resource)]
pub(crate) struct TuningSetupSession {
    pub(crate) chart: Chart,
    pub(crate) summary: String,
    pub(crate) options: Vec<TuningSetupOption>,
    pub(crate) selected: usize,
}
// /\ AI_CODE /\

/// AI_CODE
#[derive(Resource, Default)]
pub(crate) struct ChartStats {
    pub(crate) total_notes: usize,
    pub(crate) correct_hits: usize,
    pub(crate) sustain_expected: usize,
    pub(crate) sustain_successful: usize,
    pub(crate) timing_offsets_ms: Vec<f32>,
}

/// AI_CODE
#[derive(Resource, Default)]
pub(crate) struct ChartFeedback {
    pub(crate) message: String,
    pub(crate) until: f32,
}

#[derive(Component)]
pub(crate) struct SongMenuText;

// \/ AI_CODE \/
/// AI_CODE
#[derive(Component)]
pub(crate) struct ChartTuningSetupText;
// /\ AI_CODE /\

#[derive(Component)]
pub(crate) struct ChartEntity;

#[derive(Component)]
pub(crate) struct ChartCountdownText;

/// AI_CODE
#[derive(Component)]
pub(crate) struct ChartNoteVisual {
    pub(crate) slot_index: usize,
    pub(crate) start: f32,
    pub(crate) duration: f32,
    pub(crate) pitch_hz: f32,
    pub(crate) required: bool,
    pub(crate) slurred_from_previous: bool,
    pub(crate) matched: bool,
    pub(crate) missed: bool,
    pub(crate) sustain_observed: f32,
}

/// AI_CODE
#[derive(Component)]
pub(crate) struct PercussionNoteVisual {
    pub(crate) slot_index: usize,
    pub(crate) trigger_note: Option<u8>,
    pub(crate) start: f32,
    pub(crate) duration: f32,
    pub(crate) required: bool,
    pub(crate) matched: bool,
    pub(crate) missed: bool,
}

/// AI_CODE
#[derive(Component)]
pub(crate) struct VocalNoteVisual {
    pub(crate) slot_index: usize,
    pub(crate) start: f32,
    pub(crate) duration: f32,
    pub(crate) pitch_hz: f32,
    pub(crate) required: bool,
    pub(crate) slurred_from_previous: bool,
    pub(crate) matched: bool,
    pub(crate) missed: bool,
    pub(crate) sustain_observed: f32,
}

#[derive(Component)]
pub(crate) struct ChartFeedbackText;

#[derive(Component)]
pub(crate) struct ChartReviewText;

/// Return the slot selected by the compiled track binding, never by a display name.
///
/// AI_CODE
fn runtime_slot_index(performance: &Performance, track_index: usize) -> Option<usize> {
    performance
        .binding_report
        .as_ref()?
        .bindings
        .iter()
        .find(|binding| binding.track_index == track_index)
        .map(|binding| binding.slot_index)
}

/// Count required runtime targets and the targets whose duration is scored as sustain.
///
/// AI_CODE
fn required_performance_counts(performance: &Performance) -> (usize, usize) {
    let mut notes = 0;
    let mut sustains = 0;
    for event in performance
        .tracks
        .iter()
        .flat_map(|track| track.events.iter())
        .filter(|event| {
            event.required && runtime_slot_index(performance, event.source.track_index).is_some()
        })
    {
        notes += 1;
        if event.duration_seconds > 0.0 && !matches!(event.target, RuntimeTarget::Percussion(_)) {
            sustains += 1;
        }
    }
    (notes, sustains)
}

/// Build concise, player-facing guidance from gameplay-relevant runtime markings.
///
/// AI_CODE
fn runtime_guidance_label(event: &RuntimeEvent) -> String {
    let mut labels = Vec::new();
    if event.slurred_from_previous {
        labels.push("slur".into());
    }
    if let Some(dynamic) = event.dynamic {
        labels.push(format!("{dynamic:?}"));
    }
    if let Some(level) = event.expressive_level {
        labels.push(format!("expression {:.0}%", level * 100.0));
    }
    if let Some(grace) = event.grace {
        labels.push(format!("{grace:?}"));
    }
    labels.extend(
        event
            .articulations
            .iter()
            .map(|articulation| format!("{articulation:?}")),
    );
    if let Some(chord) = &event.chord {
        labels.push(format!("chord {chord}"));
    }
    match &event.rule {
        RuntimeInputRule::Strings {
            attack,
            transition,
            bend,
            motion,
            harmonic,
            palm_mute,
            vibrato,
        } => {
            labels.push(format!("{attack:?}"));
            if let Some(transition) = transition {
                labels.push(format!("{transition:?}"));
            }
            if let Some(bend) = bend {
                labels.push(format!("bend {bend:?}"));
            }
            if let Some(motion) = motion {
                labels.push(format!(
                    "{:?} to {}",
                    motion.kind,
                    crate::model::midi_note_name(motion.target)
                ));
            }
            if let Some(harmonic) = harmonic {
                labels.push(format!("{harmonic:?} harmonic"));
            }
            if *palm_mute {
                labels.push("palm mute".into());
            }
            if let Some(vibrato) = vibrato {
                labels.push(format!("{vibrato:?} vibrato"));
            }
        }
        RuntimeInputRule::Percussion {
            dynamics,
            roll,
            droll,
            grace,
            technique,
            sticking,
            hi_hat,
        } => {
            if *dynamics != NoteDynamics::Normal {
                labels.push(format!("{dynamics:?}"));
            }
            if let Some(piece) = roll {
                labels.push(format!("roll {piece}"));
            }
            if let Some(piece) = droll {
                labels.push(format!("double roll {piece}"));
            }
            if let Some(grace) = grace {
                labels.push(format!("{grace:?}"));
            }
            if let Some(technique) = technique {
                labels.push(format!("{technique:?}"));
            }
            if let Some(sticking) = sticking {
                labels.push(format!("{sticking:?}"));
            }
            if let Some(hi_hat) = hi_hat {
                labels.push(format!("hi-hat {hi_hat:?}"));
            }
        }
        RuntimeInputRule::Voice => {}
    }
    labels.join(" / ")
}

/// Resolve the MIDI note used by a bound runtime kit piece, when it has a MIDI trigger.
///
/// AI_CODE
fn midi_trigger_note(kit: Option<&Kit>, piece_name: &str) -> Option<u8> {
    kit?.piece(piece_name)?
        .trigger
        .strip_prefix("midi:")?
        .parse()
        .ok()
}

/// AI_CODE
pub(crate) fn load_charts() -> Vec<Chart> {
    let mut paths = std::fs::read_dir("charts")
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect::<Vec<_>>();
    paths.sort();

    let mut charts = Vec::new();
    for path in paths {
        match std::fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|contents| {
                serde_json::from_str::<Chart>(&contents).map_err(|error| error.to_string())
            }) {
            Ok(chart) => charts.push(chart),
            Err(error) => eprintln!("Could not load chart {}: {error}", path.display()),
        }
    }
    charts
}

/// AI_CODE
pub(crate) fn setup_song_menu(mut commands: Commands) {
    let charts = load_charts();
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(28.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.95, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(52.0),
            left: Val::Px(80.0),
            ..default()
        },
        // The chart entries start on text line 2, below the title and a blank line.
        MenuMouse::block_bundle(2, charts.len()),
        SongMenuText,
        ChartEntity,
    ));
    commands.insert_resource(SongMenuSelection {
        selected: 0,
        charts,
        // \/ AI_CODE \/
        notice: None,
        // /\ AI_CODE /\
    });
}

// \/ AI_CODE \/
/// Create a chart session and begin its countdown after the player's tuning choice.
///
/// AI_CODE
fn begin_chart_countdown(
    chart: Chart,
    tuning_choice: TuningSetupChoice,
    slots: &[InstrumentSlot],
    commands: &mut Commands,
    next_state: &mut NextState<AppState>,
    time: &Time,
) {
    let runtime_performance = compile_chart_session_performance(&chart, slots, &tuning_choice);
    commands.insert_resource(ChartSession {
        chart,
        started_at: time.elapsed_secs() + 5.0,
        tuning_choice,
        runtime_performance,
    });
    next_state.set(AppState::ChartCountdown);
}

/// Compile the selected conversion choice without modifying the authored chart.
///
/// AI_CODE
fn compile_chart_session_performance(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_choice: &TuningSetupChoice,
) -> Result<Performance, Vec<String>> {
    let conversion_options = match tuning_choice {
        TuningSetupChoice::ApplyGlobalTransposition(shift) => TuningConversionOptions {
            global_transposition_semitones: Some(*shift),
            ..Default::default()
        },
        TuningSetupChoice::KeepCurrent | TuningSetupChoice::UseCompatiblePresets(_) => {
            TuningConversionOptions::default()
        }
    };
    compile_performance_with_tuning_conversion(
        chart,
        PerformanceOptions::default(),
        slots,
        &[],
        conversion_options,
    )
}

/// Assess runtime tuning compatibility and build the optional pre-play choices.
///
/// AI_CODE
fn build_tuning_setup_session(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_library: &[NamedTuning],
) -> Result<Option<TuningSetupSession>, Vec<String>> {
    let performance = compile_performance_with_tuning_conversion(
        chart,
        PerformanceOptions::default(),
        slots,
        &[],
        TuningConversionOptions::default(),
    )?;
    let Some(binding_report) = performance.binding_report.as_ref() else {
        return Ok(None);
    };
    let incompatible_reports = performance
        .tuning_conversion_reports
        .iter()
        .filter(|report| {
            report.outside_target_range_notes > 0 || report.notes_requiring_transposition > 0
        })
        .collect::<Vec<_>>();
    if incompatible_reports.is_empty() {
        return Ok(None);
    }

    let mut summary_lines = Vec::new();
    for report in &incompatible_reports {
        let Some(binding) = binding_report
            .bindings
            .iter()
            .find(|binding| binding.track_index == report.track_index)
        else {
            continue;
        };
        let score_tuning = binding
            .score_tuning
            .as_ref()
            .map(|tuning| tuning.strings.join(" - "))
            .unwrap_or_else(|| "unspecified".into());
        let runtime_tuning = binding
            .runtime_tuning
            .as_ref()
            .map(|tuning| tuning.strings.join(" - "))
            .unwrap_or_else(|| "unspecified".into());
        let track_name = chart
            .tracks
            .get(report.track_index)
            .map(|track| track.name.as_str())
            .unwrap_or("Track");
        let recommended_shift = report
            .recommended_global_transposition_semitones
            .map(|shift| format!("{shift:+} semitones"))
            .unwrap_or_else(|| "none".into());
        summary_lines.push(format!(
            "{track_name}: score [{score_tuning}], current runtime [{runtime_tuning}]\nExact pitch: {}/{}; best-effort converted: {}; outside range: {}; pitch-shifted: {}\nRecommended global shift: {recommended_shift} ({} playable)",
            report.exact_pitch_playable_notes,
            report.decisions.len(),
            report.converted_notes,
            report.outside_target_range_notes,
            report.notes_requiring_transposition,
            report.recommended_playable_notes,
        ));
    }

    let mut options = vec![TuningSetupOption {
        label: "Continue with current physical tuning (best-effort software conversion)".into(),
        choice: TuningSetupChoice::KeepCurrent,
    }];
    let recommendations = incompatible_reports
        .iter()
        .filter_map(|report| report.recommended_global_transposition_semitones)
        .collect::<std::collections::HashSet<_>>();
    if recommendations.len() == 1
        && let Some(shift) = recommendations.iter().next().copied()
        && shift != 0
    {
        options.push(TuningSetupOption {
            label: format!("Accept recommended software transposition ({shift:+} semitones)"),
            choice: TuningSetupChoice::ApplyGlobalTransposition(shift),
        });
    }

    let presets = incompatible_reports
        .iter()
        .map(|report| {
            let binding = binding_report
                .bindings
                .iter()
                .find(|binding| binding.track_index == report.track_index)?;
            let slot = slots.get(binding.slot_index)?;
            if slot.device.as_deref() == Some(DEBUG_KEYBOARD_DEVICE) {
                return None;
            }
            let tuning = binding.score_tuning.as_ref()?;
            let preset = tuning_library
                .iter()
                .find(|preset| preset.strings == tuning.strings)?;
            Some(TuningPresetSelection {
                slot_index: binding.slot_index,
                preset_name: preset.name.clone(),
                tuning: preset.tuning(),
            })
        })
        .collect::<Option<Vec<_>>>();
    if let Some(presets) = presets {
        let preset_names = presets
            .iter()
            .map(|preset| preset.preset_name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        options.push(TuningSetupOption {
            label: format!("I have physically retuned; use {}", preset_names),
            choice: TuningSetupChoice::UseCompatiblePresets(presets),
        });
    }

    Ok(Some(TuningSetupSession {
        chart: chart.clone(),
        summary: summary_lines.join("\n\n"),
        options,
        selected: 0,
    }))
}
// /\ AI_CODE /\

/// Start a chart or route it through the tuning menu when runtime conversion needs attention.
///
/// AI_CODE
fn start_selected_chart(
    menu: &mut SongMenuSelection,
    selection: &DeviceSelection,
    commands: &mut Commands,
    next_state: &mut NextState<AppState>,
    time: &Time,
) {
    // \/ AI_CODE \/
    let Some(chart) = menu.charts.get(menu.selected).cloned() else {
        return;
    };
    match build_tuning_setup_session(&chart, &selection.slots, &selection.tuning_library) {
        Ok(Some(setup)) => {
            commands.insert_resource(setup);
            next_state.set(AppState::ChartTuningSetup);
        }
        Ok(None) => begin_chart_countdown(
            chart,
            TuningSetupChoice::KeepCurrent,
            &selection.slots,
            commands,
            next_state,
            time,
        ),
        Err(errors) => {
            menu.notice = Some(format!(
                "Could not assess runtime tuning; continuing with current setup: {}",
                errors.join("; ")
            ));
            begin_chart_countdown(
                chart,
                TuningSetupChoice::KeepCurrent,
                &selection.slots,
                commands,
                next_state,
                time,
            );
        }
    }
    // /\ AI_CODE /\
}

/// AI_CODE
pub(crate) fn song_menu_input(
    mut nav_events: MessageReader<InletEvent<NavigationMessage>>,
    mut menu: ResMut<SongMenuSelection>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
    time: Res<Time>,
    // \/ AI_CODE \/
    selection: Res<DeviceSelection>,
    // /\ AI_CODE /\
    menu_mouse: Query<&MenuMouse, With<SongMenuText>>,
) {
    for event in nav_events.read() {
        match event.kind {
            NavigationMessage::Select => {
                // \/ AI_CODE \/
                start_selected_chart(&mut menu, &selection, &mut commands, &mut next_state, &time);
                // /\ AI_CODE /\
            }
            NavigationMessage::Back => {
                next_state.set(AppState::Home);
            }
            NavigationMessage::Up => {
                menu.selected = menu
                    .selected
                    .checked_sub(1)
                    .unwrap_or(menu.charts.len().saturating_sub(1));
            }
            NavigationMessage::Down => {
                menu.selected = (menu.selected + 1) % menu.charts.len();
            }
            _ => {}
        }
    }
    // The mouse follows the same selection: hovering highlights, clicking plays.
    let (entered, clicked) = menu_mouse_state(&menu_mouse);
    if let Some(option) = entered
        .or(clicked)
        .filter(|option| *option < menu.charts.len())
    {
        menu.selected = option;
    }
    if clicked.is_some_and(|option| option < menu.charts.len()) {
        // \/ AI_CODE \/
        start_selected_chart(&mut menu, &selection, &mut commands, &mut next_state, &time);
        // /\ AI_CODE /\
    }
}

/// AI_CODE
pub(crate) fn song_menu_display(
    menu: Res<SongMenuSelection>,
    mut text: Query<&mut Text, With<SongMenuText>>,
) {
    let Ok(mut text) = text.single_mut() else {
        return;
    };
    let entries = if menu.charts.is_empty() {
        "NO CHARTS FOUND".into()
    } else {
        menu.charts
            .iter()
            .enumerate()
            .map(|(index, chart)| {
                format!(
                    "{} [{}] {} ({:.0} BPM)",
                    if index == menu.selected { ">" } else { " " },
                    index + 1,
                    chart.title,
                    chart.starting_bpm()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    // \/ AI_CODE \/
    let notice = menu
        .notice
        .as_ref()
        .map(|notice| format!("\n\n{notice}"))
        .unwrap_or_default();
    *text = Text::new(format!(
        "OPEN BAND  //  SONGS\n\n{entries}\n\nUp/Down: select     Enter: play     Esc: home\n\nNote display: {:?}{notice}",
        CHART_NOTE_DISPLAY
    ));
    // /\ AI_CODE /\
}

// \/ AI_CODE \/
/// Spawn the optional tuning setup menu.
///
/// AI_CODE
pub(crate) fn setup_chart_tuning_setup(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(24.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.95, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(48.0),
            left: Val::Px(72.0),
            ..default()
        },
        ChartTuningSetupText,
    ));
}

/// Handle tuning choice navigation and confirmation.
///
/// AI_CODE
pub(crate) fn chart_tuning_setup_input(
    mut nav_events: MessageReader<InletEvent<NavigationMessage>>,
    mut setup: ResMut<TuningSetupSession>,
    mut selection: ResMut<DeviceSelection>,
    mut settings: ResMut<PersistentSettings>,
    mut stream: ResMut<InstrumentStream>,
    mut commands: Commands,
    mut next_state: ResMut<NextState<AppState>>,
    time: Res<Time>,
) {
    for event in nav_events.read() {
        match event.kind {
            NavigationMessage::Back => next_state.set(AppState::Songs),
            NavigationMessage::Up => {
                setup.selected = setup
                    .selected
                    .checked_sub(1)
                    .unwrap_or(setup.options.len().saturating_sub(1));
            }
            NavigationMessage::Down if !setup.options.is_empty() => {
                setup.selected = (setup.selected + 1) % setup.options.len();
            }
            NavigationMessage::Select => {
                let Some(option) = setup.options.get(setup.selected).cloned() else {
                    continue;
                };
                if let TuningSetupChoice::UseCompatiblePresets(presets) = &option.choice {
                    for preset in presets {
                        if let Some(slot) = selection.slots.get_mut(preset.slot_index) {
                            slot.tuning = Some(preset.tuning.clone());
                        }
                    }
                    commit_device_selection(&selection, &mut stream, &mut settings);
                }
                begin_chart_countdown(
                    setup.chart.clone(),
                    option.choice,
                    &selection.slots,
                    &mut commands,
                    &mut next_state,
                    &time,
                );
            }
            _ => {}
        }
    }
}

/// Display score/runtime tuning differences and the available pre-play choices.
///
/// AI_CODE
pub(crate) fn chart_tuning_setup_display(
    setup: Res<TuningSetupSession>,
    mut text: Query<&mut Text, With<ChartTuningSetupText>>,
) {
    let Ok(mut text) = text.single_mut() else {
        return;
    };
    let options = setup
        .options
        .iter()
        .enumerate()
        .map(|(index, option)| {
            format!(
                "{} {}",
                if index == setup.selected { ">" } else { " " },
                option.label
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    *text = Text::new(format!(
        "TUNING SETUP  //  {}\n\n{}\n\nPreset changes update Open Band's input tuning only after you manually retune the physical instrument. No instrument is retuned by this app.\n\n{}\n\nUp/Down: choose     Enter: continue     Esc: songs",
        setup.chart.title, setup.summary, options
    ));
}

/// Remove the pre-play tuning menu and its temporary decision state.
///
/// AI_CODE
pub(crate) fn cleanup_chart_tuning_setup(
    mut commands: Commands,
    entities: Query<Entity, With<ChartTuningSetupText>>,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<TuningSetupSession>();
}
// /\ AI_CODE /\

#[cfg(test)]
// \/ AI_CODE \/
mod tests {
    use super::*;

    fn tuning_test_chart() -> Chart {
        serde_json::from_str(
            r#"{
                "version": 1,
                "title": "Tuning test",
                "resolution": 960,
                "tempo_map": [{ "start": 0, "bpm": 120.0 }],
                "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
                "tracks": [{
                    "name": "Bass",
                    "kind": "strings",
                    "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
                    "clef": "bass",
                    "key_signature": { "fifths": 0, "mode": "major" },
                    "notes": [{ "start": 0, "length": 4, "note": "E1" }]
                }]
            }"#,
        )
        .unwrap()
    }

    fn string_slot(tuning: &[&str]) -> InstrumentSlot {
        InstrumentSlot {
            tuning: Some(Tuning {
                strings: tuning.iter().map(|note| (*note).into()).collect(),
            }),
            ..InstrumentSlot::default_for(InstrumentKind::Strings)
        }
    }

    /// Gameplay counts and routes only compiled targets with runtime slot bindings. AI_CODE
    #[test]
    fn runtime_gameplay_counts_bound_string_drum_and_voice_targets() {
        let kit = Kit {
            lanes: 1,
            pieces: vec![crate::model::KitPiece {
                name: "snare".into(),
                trigger: "midi:38".into(),
                lane: Some(0),
                lane_span: None,
                symbol: Some("snare".into()),
            }],
        };
        let chart: Chart = serde_json::from_str(
            r#"{
                "version": 1,
                "title": "Mixed runtime targets",
                "resolution": 960,
                "tempo_map": [{ "start": 0, "bpm": 120.0 }],
                "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
                "tracks": [
                    {
                        "name": "Bass", "kind": "strings",
                        "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
                        "notes": [{ "start": 0, "length": 4, "note": "E1" }]
                    },
                    {
                        "name": "Drums", "kind": "percussion",
                        "kit": { "lanes": 1, "pieces": [
                            { "name": "snare", "trigger": "midi:38", "lane": 0, "symbol": "snare" }
                        ] },
                        "notes": [{ "start": 0, "length": 4, "piece": "snare" }]
                    },
                    {
                        "name": "Voice", "kind": "voice",
                        "phrases": [{
                            "start": 0, "duration_ticks": 4, "text": "la",
                            "notes": [{ "start": 0, "length": 4, "note": "C4" }]
                        }]
                    }
                ]
            }"#,
        )
        .unwrap();
        let slots = vec![
            string_slot(&["E1", "A1", "D2", "G2"]),
            InstrumentSlot {
                kit: Some(kit.clone()),
                ..InstrumentSlot::default_for(InstrumentKind::Percussion)
            },
            InstrumentSlot::default_for(InstrumentKind::Voice),
        ];
        let performance =
            compile_performance_with_bindings(&chart, PerformanceOptions::default(), &slots, &[])
                .unwrap();

        assert_eq!(required_performance_counts(&performance), (3, 2));
        assert_eq!(runtime_slot_index(&performance, 0), Some(0));
        assert_eq!(runtime_slot_index(&performance, 1), Some(1));
        assert_eq!(runtime_slot_index(&performance, 2), Some(2));
        assert_eq!(midi_trigger_note(Some(&kit), "snare"), Some(38));
        assert_eq!(midi_trigger_note(Some(&kit), "kick"), None);
    }

    /// String and percussion note visuals have disjoint mutable sprite queries. AI_CODE
    #[test]
    fn chart_gameplay_system_initializes_with_both_visual_queries() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart: tuning_test_chart(),
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Err(vec!["test setup".into()]),
        });
        app.insert_resource(InstrumentStream::test_stub());
        app.insert_resource(ChartStats::default());
        app.insert_resource(ChartFeedback::default());
        app.insert_resource(NextState::<AppState>::default());
        app.add_systems(Update, chart_gameplay_system);

        app.update();
    }

    /// Matching pitches do not interrupt song selection with the optional setup menu. AI_CODE
    #[test]
    fn compatible_runtime_tuning_skips_preplay_setup() {
        let chart = tuning_test_chart();
        let slot = string_slot(&["E1", "A1", "D2", "G2"]);
        let setup = build_tuning_setup_session(&chart, &[slot], &[]).unwrap();
        assert!(setup.is_none());
    }

    /// Incompatible pitches expose software conversion and a physically confirmed preset. AI_CODE
    #[test]
    fn incompatible_runtime_tuning_offers_conversion_and_matching_preset() {
        let chart = tuning_test_chart();
        let slot = string_slot(&["F1", "A1", "D2", "G2"]);
        let presets = vec![NamedTuning {
            name: "Score tuning".into(),
            strings: vec!["E1".into(), "A1".into(), "D2".into(), "G2".into()],
        }];
        let setup = build_tuning_setup_session(&chart, std::slice::from_ref(&slot), &presets)
            .unwrap()
            .unwrap();

        assert!(setup.summary.contains("score [E1 - A1 - D2 - G2]"));
        assert!(setup.summary.contains("runtime [F1 - A1 - D2 - G2]"));
        assert!(
            setup
                .options
                .iter()
                .any(|option| matches!(option.choice, TuningSetupChoice::KeepCurrent))
        );
        assert!(setup.options.iter().any(|option| matches!(
            option.choice,
            TuningSetupChoice::ApplyGlobalTransposition(_)
        )));
        assert!(
            setup
                .options
                .iter()
                .any(|option| matches!(option.choice, TuningSetupChoice::UseCompatiblePresets(_)))
        );
        let shift = setup
            .options
            .iter()
            .find_map(|option| match &option.choice {
                TuningSetupChoice::ApplyGlobalTransposition(shift) => Some(*shift),
                _ => None,
            })
            .unwrap();
        let compiled = compile_chart_session_performance(
            &chart,
            &[slot],
            &TuningSetupChoice::ApplyGlobalTransposition(shift),
        )
        .unwrap();
        assert_eq!(compiled.options.transposition_semitones, shift);
        assert_eq!(
            compiled.tuning_conversion_reports[0].selected_global_transposition_semitones,
            shift
        );
    }

    /// A software-only instrument cannot be offered as a manually retunable preset target. AI_CODE
    #[test]
    fn debug_keyboard_does_not_offer_physical_retuning_preset() {
        let chart = tuning_test_chart();
        let slot = InstrumentSlot {
            device: Some(DEBUG_KEYBOARD_DEVICE.into()),
            ..string_slot(&["F1", "A1", "D2", "G2"])
        };
        let presets = vec![NamedTuning {
            name: "Score tuning".into(),
            strings: vec!["E1".into(), "A1".into(), "D2".into(), "G2".into()],
        }];
        let setup = build_tuning_setup_session(&chart, &[slot], &presets)
            .unwrap()
            .unwrap();

        assert!(
            !setup
                .options
                .iter()
                .any(|option| matches!(option.choice, TuningSetupChoice::UseCompatiblePresets(_)))
        );
    }
}
// /\ AI_CODE /\

/// AI_CODE
pub(crate) fn cleanup_song_menu(
    mut commands: Commands,
    entities: Query<Entity, With<ChartEntity>>,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

/// AI_CODE
pub(crate) fn setup_chart_countdown(mut commands: Commands, session: Res<ChartSession>) {
    // \/ AI_CODE \/
    let (total_notes, sustain_expected) = session
        .runtime_performance
        .as_ref()
        .map(required_performance_counts)
        .unwrap_or_default();
    commands.insert_resource(ChartStats {
        total_notes,
        sustain_expected,
        ..Default::default()
    });
    commands.insert_resource(ChartFeedback::default());
    commands.spawn((
        Text2d::new("5"),
        TextFont {
            font_size: FontSize::Px(96.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.8, 0.2)),
        Transform::from_xyz(0.0, 80.0, 5.0),
        ChartCountdownText,
        ChartEntity,
    ));
    // /\ AI_CODE /\
}

/// AI_CODE
pub(crate) fn chart_countdown_system(
    time: Res<Time>,
    session: Res<ChartSession>,
    mut text: Query<&mut Text2d, With<ChartCountdownText>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    if session.runtime_performance.is_err() {
        next_state.set(AppState::ChartReview);
        return;
    }
    let remaining = session.started_at - time.elapsed_secs();
    if remaining <= 0.0 {
        next_state.set(AppState::ChartGameplay);
        return;
    }
    if let Ok(mut text) = text.single_mut() {
        text.0 = remaining.ceil().to_string();
    }
}

/// AI_CODE
pub(crate) fn setup_chart_gameplay(mut commands: Commands, session: Res<ChartSession>) {
    commands.spawn((
        Text2d::new(""),
        TextFont {
            font_size: FontSize::Px(30.0),
            ..default()
        },
        TextColor(Color::srgb(0.3, 1.0, 0.45)),
        Transform::from_xyz(0.0, 245.0, 6.0),
        ChartFeedbackText,
        ChartEntity,
    ));
    commands.spawn((
        Text2d::new(format!(
            "{}  //  {}  //  {:.0} BPM",
            session.chart.title,
            session.chart.primary_track_name(),
            session.chart.starting_bpm()
        )),
        TextFont {
            font_size: FontSize::Px(26.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.95, 1.0)),
        Transform::from_xyz(0.0, 320.0, 5.0),
        ChartEntity,
    ));
    let strings = ["B", "E", "A", "D", "G"];
    for (string, label) in strings.into_iter().enumerate() {
        let x = -360.0 + string as f32 * 180.0;
        commands.spawn((
            Sprite {
                color: Color::srgba(0.25, 0.3, 0.4, 0.65),
                custom_size: Some(Vec2::new(3.0, 570.0)),
                ..default()
            },
            Transform::from_xyz(x, 0.0, 0.0),
            ChartEntity,
        ));
        commands.spawn((
            Text2d::new(label),
            TextFont {
                font_size: FontSize::Px(18.0),
                ..default()
            },
            TextColor(Color::srgb(0.65, 0.75, 0.9)),
            Transform::from_xyz(x, 285.0, 2.0),
            ChartEntity,
        ));
    }
    commands.spawn((
        Sprite {
            color: Color::srgb(1.0, 0.8, 0.2),
            custom_size: Some(Vec2::new(760.0, 5.0)),
            ..default()
        },
        Transform::from_xyz(0.0, CHART_HIT_LINE_Y, 1.0),
        ChartEntity,
    ));

    let performance = match &session.runtime_performance {
        Ok(performance) => performance,
        Err(errors) => {
            commands.spawn((
                Text2d::new(format!("RUNTIME PLAN ERROR: {}", errors.join("; "))),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.3, 0.3)),
                Transform::from_xyz(0.0, 200.0, 6.0),
                ChartEntity,
            ));
            return;
        }
    };

    let mut diagnostics = performance
        .warnings
        .iter()
        .map(|warning| warning.message.clone())
        .collect::<Vec<_>>();
    if let Some(report) = &performance.binding_report {
        diagnostics.extend(report.issues.iter().map(|issue| issue.message.clone()));
    }
    let percussion_lanes = performance
        .binding_report
        .as_ref()
        .into_iter()
        .flat_map(|report| report.bindings.iter())
        .filter_map(|binding| binding.runtime_kit.as_ref().map(|kit| kit.lanes))
        .max()
        .unwrap_or(4)
        .max(1);
    let mut has_percussion = false;
    for track in &performance.tracks {
        let Some(slot_index) = runtime_slot_index(performance, track.track_index) else {
            diagnostics.push(format!(
                "Track \"{}\" has no runtime input binding",
                track.name
            ));
            continue;
        };
        let runtime_kit = performance
            .binding_report
            .as_ref()
            .and_then(|report| {
                report
                    .bindings
                    .iter()
                    .find(|binding| binding.track_index == track.track_index)
            })
            .and_then(|binding| binding.runtime_kit.as_ref());

        for event in &track.events {
            let guidance = runtime_guidance_label(event);
            match &event.target {
                RuntimeTarget::Strings(target) => {
                    let x = -360.0 + target.string.min(4) as f32 * 180.0;
                    let mut label = match CHART_NOTE_DISPLAY {
                        NoteDisplayMode::Fret => format!("{}", target.fret),
                        NoteDisplayMode::Note => target.note_name.clone(),
                        NoteDisplayMode::Both => {
                            format!("{}\n{}", target.fret, target.note_name)
                        }
                    };
                    if !guidance.is_empty() {
                        label.push_str(&format!("\n{guidance}"));
                    }
                    commands
                        .spawn((
                            Sprite {
                                color: lane_color(target.string).with_alpha(if event.required {
                                    0.95
                                } else {
                                    0.45
                                }),
                                custom_size: Some(Vec2::new(108.0, 8.0)),
                                ..default()
                            },
                            Transform::from_xyz(x, 300.0, 3.0),
                            ChartNoteVisual {
                                slot_index,
                                start: event.start_seconds,
                                duration: event.duration_seconds,
                                pitch_hz: target.frequency_hz,
                                required: event.required,
                                slurred_from_previous: event.slurred_from_previous,
                                matched: false,
                                missed: false,
                                sustain_observed: 0.0,
                            },
                            ChartEntity,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text2d::new(label),
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                                Transform::from_xyz(0.0, 12.0, 1.0),
                            ));
                        });
                }
                RuntimeTarget::Percussion(target) => {
                    has_percussion = true;
                    let trigger_note = midi_trigger_note(runtime_kit, &target.piece);
                    if trigger_note.is_none() {
                        diagnostics.push(format!(
                            "Percussion piece \"{}\" has no MIDI trigger in its bound kit",
                            target.piece
                        ));
                    }
                    let spans_lanes = target.lane_span.is_some();
                    let lane_x = |lane: usize| {
                        460.0 + lane.min(percussion_lanes.saturating_sub(1)) as f32 * 70.0
                    };
                    let left_edge = lane_x(0) - 30.0;
                    let right_edge = lane_x(percussion_lanes.saturating_sub(1)) + 30.0;
                    let (x, width) = if spans_lanes {
                        ((left_edge + right_edge) / 2.0, right_edge - left_edge)
                    } else {
                        (lane_x(target.lane.unwrap_or(0)), 60.0)
                    };
                    let color = target
                        .lane_span
                        .as_deref()
                        .map(lane_span_color)
                        .unwrap_or_else(|| percussion_symbol_color(target.symbol.as_deref()));
                    let label = if guidance.is_empty() {
                        target.piece.clone()
                    } else {
                        format!("{}\n{guidance}", target.piece)
                    };
                    commands
                        .spawn((
                            Sprite {
                                color: color.with_alpha(if event.required { 0.95 } else { 0.45 }),
                                custom_size: Some(Vec2::new(width, 8.0)),
                                ..default()
                            },
                            Transform::from_xyz(x, 300.0, 3.0),
                            PercussionNoteVisual {
                                slot_index,
                                trigger_note,
                                start: event.start_seconds,
                                duration: event.duration_seconds,
                                required: event.required,
                                matched: false,
                                missed: false,
                            },
                            ChartEntity,
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Text2d::new(label),
                                TextFont {
                                    font_size: FontSize::Px(14.0),
                                    ..default()
                                },
                                TextColor(Color::WHITE),
                                Transform::from_xyz(0.0, 12.0, 1.0),
                            ));
                        });
                }
                RuntimeTarget::Voice(target) => {
                    let syllable = target
                        .syllable
                        .map(|kind| format!("{kind:?}: "))
                        .unwrap_or_default();
                    let lyric = target.lyric.as_deref().unwrap_or("♪");
                    let mut label = format!("{syllable}{} {lyric}", target.midi);
                    if target.hyphen_after {
                        label.push('-');
                    }
                    if target.melisma {
                        label.push_str(" (melisma)");
                    }
                    if target.breath_after {
                        label.push_str(" (breath)");
                    }
                    if !guidance.is_empty() {
                        label.push_str(&format!("\n{guidance}"));
                    }
                    commands.spawn((
                        Text2d::new(label),
                        TextFont {
                            font_size: FontSize::Px(18.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.75, 0.8, 1.0)),
                        Transform::from_xyz(
                            -300.0 + (track.track_index % 7) as f32 * 100.0,
                            300.0,
                            3.0,
                        ),
                        VocalNoteVisual {
                            slot_index,
                            start: event.start_seconds,
                            duration: event.duration_seconds,
                            pitch_hz: target.frequency_hz,
                            required: event.required,
                            slurred_from_previous: event.slurred_from_previous,
                            matched: false,
                            missed: false,
                            sustain_observed: 0.0,
                        },
                        ChartEntity,
                    ));
                }
            }
        }
    }
    if has_percussion {
        for lane in 0..percussion_lanes {
            let x = 460.0 + lane as f32 * 70.0;
            commands.spawn((
                Sprite {
                    color: Color::srgba(0.25, 0.3, 0.4, 0.5),
                    custom_size: Some(Vec2::new(3.0, 570.0)),
                    ..default()
                },
                Transform::from_xyz(x, 0.0, 0.0),
                ChartEntity,
            ));
        }
    }
    if !diagnostics.is_empty() {
        commands.spawn((
            Text2d::new(format!("RUNTIME GUIDANCE: {}", diagnostics.join(" | "))),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::srgb(1.0, 0.65, 0.2)),
            Transform::from_xyz(0.0, 200.0, 6.0),
            ChartEntity,
        ));
    }
}

/// Named lane-span colors (e.g. a lane-spanning kick bar), matching the Clone Hero/Rock
/// Band convention of a colored full-width bar. Unknown names fall back to a neutral tint.
///
/// AI_CODE
pub(crate) fn lane_span_color(name: &str) -> Color {
    match name {
        "yellow" => Color::srgb(0.95, 0.85, 0.2),
        "orange" => Color::srgb(0.95, 0.55, 0.15),
        "red" => Color::srgb(0.95, 0.2, 0.25),
        "green" => Color::srgb(0.25, 0.85, 0.45),
        "blue" => Color::srgb(0.25, 0.55, 1.0),
        "purple" | "violet" => Color::srgb(0.8, 0.3, 0.95),
        _ => Color::srgb(0.8, 0.8, 0.85),
    }
}

/// Broad default symbol catalog for shared-lane percussion pieces (Decision 4 in
/// todo.md); unrecognized symbols fall back to a generic tint rather than blocking on a
/// missing shape.
///
/// AI_CODE
fn percussion_symbol_color(symbol: Option<&str>) -> Color {
    match symbol {
        Some("cymbal" | "crash" | "ride" | "hihat" | "china" | "splash") => {
            Color::srgb(0.95, 0.85, 0.35)
        }
        Some("tom") => Color::srgb(0.55, 0.35, 0.2),
        Some("cowbell") => Color::srgb(0.75, 0.65, 0.15),
        Some("rim" | "cross-stick") => Color::srgb(0.7, 0.7, 0.75),
        _ => Color::srgb(0.6, 0.65, 0.7),
    }
}

/// AI_CODE
pub(crate) fn percussion_note_motion(
    time: Res<Time>,
    session: Res<ChartSession>,
    mut notes: Query<(&PercussionNoteVisual, &mut Transform, &mut Sprite)>,
) {
    let elapsed = time.elapsed_secs() - session.started_at;
    for (note, mut transform, mut sprite) in &mut notes {
        let head_y = CHART_HIT_LINE_Y + (note.start - elapsed) * CHART_NOTE_SPEED;
        let height = (8.0 + note.duration * CHART_NOTE_SPEED).clamp(8.0, 360.0);
        let width = sprite.custom_size.map_or(60.0, |size| size.x);
        sprite.custom_size = Some(Vec2::new(width, height));
        transform.translation.y = head_y + height * 0.5;
    }
}

/// AI_CODE
pub(crate) fn chart_gameplay_system(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<ChartSession>,
    stream: Res<InstrumentStream>,
    mut stats: ResMut<ChartStats>,
    mut feedback: ResMut<ChartFeedback>,
    mut next_state: ResMut<NextState<AppState>>,
    mut feedback_text: Query<&mut Text2d, With<ChartFeedbackText>>,
    mut notes: Query<
        (Entity, &mut ChartNoteVisual, &mut Transform, &mut Sprite),
        (Without<PercussionNoteVisual>, Without<VocalNoteVisual>),
    >,
    mut percussion_notes: Query<
        (Entity, &mut PercussionNoteVisual, &mut Sprite),
        (Without<ChartNoteVisual>, Without<VocalNoteVisual>),
    >,
    mut vocal_notes: Query<
        (Entity, &mut VocalNoteVisual, &mut Transform, &mut TextColor),
        (Without<ChartNoteVisual>, Without<PercussionNoteVisual>),
    >,
) {
    let elapsed = time.elapsed_secs() - session.started_at;
    let Some(performance) = session.runtime_performance.as_ref().ok() else {
        return;
    };
    let mut detected_events = Vec::new();
    if let Ok(events) = stream.events.lock() {
        for event in events.try_iter() {
            detected_events.push((
                event.instrument.kind,
                event.instrument.slot,
                event.phase,
                event.note.pitch_note(),
                event.note.midi_note(),
                event.duration_secs,
            ));
        }
    }
    for (kind, slot_index, phase, pitch, midi_note, duration) in detected_events {
        match phase {
            NotePhase::Start => match kind {
                InstrumentKind::Strings => {
                    let mut best_match = None;
                    for (entity, note, _, _) in &mut notes {
                        if note.slot_index == slot_index
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            best_match = Some(entity);
                            break;
                        }
                    }
                    if let Some(entity) = best_match {
                        if let Ok((_, mut note, _, mut sprite)) = notes.get_mut(entity) {
                            note.matched = true;
                            note.sustain_observed = duration;
                            sprite.color = Color::srgb(0.3, 1.0, 0.45);
                            if note.required {
                                stats.correct_hits += 1;
                                stats
                                    .timing_offsets_ms
                                    .push((elapsed - note.start) * 1000.0);
                                feedback.message =
                                    format!("HIT  {:+.0} ms", (elapsed - note.start) * 1000.0);
                            } else {
                                feedback.message = "OPTIONAL NOTE".into();
                            }
                            feedback.until = time.elapsed_secs() + 0.75;
                        }
                    } else {
                        feedback.message = "WRONG NOTE".into();
                        feedback.until = time.elapsed_secs() + 0.75;
                    }
                }
                InstrumentKind::Percussion => {
                    let best_match = percussion_notes
                        .iter_mut()
                        .find(|(_, note, _)| {
                            note.slot_index == slot_index
                                && note.trigger_note == Some(midi_note)
                                && !note.matched
                                && (note.start - elapsed).abs() <= 0.25
                        })
                        .map(|(entity, _, _)| entity);
                    if let Some(entity) = best_match {
                        if let Ok((_, mut note, mut sprite)) = percussion_notes.get_mut(entity) {
                            note.matched = true;
                            sprite.color = Color::srgb(0.3, 1.0, 0.45);
                            if note.required {
                                stats.correct_hits += 1;
                                stats
                                    .timing_offsets_ms
                                    .push((elapsed - note.start) * 1000.0);
                                feedback.message =
                                    format!("HIT  {:+.0} ms", (elapsed - note.start) * 1000.0);
                            } else {
                                feedback.message = "OPTIONAL DRUM HIT".into();
                            }
                            feedback.until = time.elapsed_secs() + 0.75;
                        }
                    } else {
                        feedback.message = "WRONG DRUM".into();
                        feedback.until = time.elapsed_secs() + 0.75;
                    }
                }
                InstrumentKind::Voice => {
                    let mut best_match = None;
                    for (entity, note, _, _) in &mut vocal_notes {
                        if note.slot_index == slot_index
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            best_match = Some(entity);
                            break;
                        }
                    }
                    if let Some(entity) = best_match {
                        if let Ok((_, mut note, _, mut color)) = vocal_notes.get_mut(entity) {
                            note.matched = true;
                            note.sustain_observed = duration;
                            *color = TextColor(Color::srgb(0.3, 1.0, 0.45));
                            if note.required {
                                stats.correct_hits += 1;
                                stats
                                    .timing_offsets_ms
                                    .push((elapsed - note.start) * 1000.0);
                                feedback.message = format!(
                                    "VOCAL HIT  {:+.0} ms",
                                    (elapsed - note.start) * 1000.0
                                );
                            } else {
                                feedback.message = "OPTIONAL VOCAL".into();
                            }
                            feedback.until = time.elapsed_secs() + 0.75;
                        }
                    } else {
                        feedback.message = "WRONG PITCH".into();
                        feedback.until = time.elapsed_secs() + 0.75;
                    }
                }
            },
            NotePhase::Sustain => match kind {
                InstrumentKind::Strings => {
                    let mut slur_hit = None;
                    for (entity, mut note, _, mut sprite) in &mut notes {
                        if note.slot_index == slot_index
                            && note.slurred_from_previous
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.matched = true;
                            note.sustain_observed = duration;
                            sprite.color = Color::srgb(0.3, 1.0, 0.45);
                            slur_hit = Some((entity, note.required, note.start));
                            break;
                        }
                    }
                    if let Some((_, required, start)) = slur_hit {
                        if required {
                            stats.correct_hits += 1;
                            stats.timing_offsets_ms.push((elapsed - start) * 1000.0);
                        }
                        feedback.message = "SLUR HIT".into();
                        feedback.until = time.elapsed_secs() + 0.75;
                    }
                    for (_, mut note, _, _) in &mut notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.sustain_observed = note.sustain_observed.max(duration);
                        }
                    }
                }
                InstrumentKind::Voice => {
                    let mut slur_hit = None;
                    for (entity, mut note, _, mut color) in &mut vocal_notes {
                        if note.slot_index == slot_index
                            && note.slurred_from_previous
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.matched = true;
                            note.sustain_observed = duration;
                            *color = TextColor(Color::srgb(0.3, 1.0, 0.45));
                            slur_hit = Some((entity, note.required, note.start));
                            break;
                        }
                    }
                    if let Some((_, required, start)) = slur_hit {
                        if required {
                            stats.correct_hits += 1;
                            stats.timing_offsets_ms.push((elapsed - start) * 1000.0);
                        }
                        feedback.message = "SLUR HIT".into();
                        feedback.until = time.elapsed_secs() + 0.75;
                    }
                    for (_, mut note, _, _) in &mut vocal_notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.sustain_observed = note.sustain_observed.max(duration);
                        }
                    }
                }
                InstrumentKind::Percussion => {}
            },
            NotePhase::End => match kind {
                InstrumentKind::Strings => {
                    let mut ended = Vec::new();
                    for (entity, note, _, _) in &mut notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            if note.required
                                && note.duration > 0.0
                                && duration.max(note.sustain_observed) >= note.duration * 0.7
                            {
                                stats.sustain_successful += 1;
                            }
                            ended.push(entity);
                        }
                    }
                    for entity in ended {
                        commands.entity(entity).despawn();
                    }
                }
                InstrumentKind::Voice => {
                    let mut ended = Vec::new();
                    for (entity, note, _, _) in &mut vocal_notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            if note.required
                                && note.duration > 0.0
                                && duration.max(note.sustain_observed) >= note.duration * 0.7
                            {
                                stats.sustain_successful += 1;
                            }
                            ended.push(entity);
                        }
                    }
                    for entity in ended {
                        commands.entity(entity).despawn();
                    }
                }
                InstrumentKind::Percussion => {}
            },
        }
    }
    for (_, mut note, mut transform, mut sprite) in &mut notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
        let head_y = CHART_HIT_LINE_Y + (note.start - elapsed) * CHART_NOTE_SPEED;
        let height = (8.0 + note.duration * CHART_NOTE_SPEED).clamp(8.0, 360.0);
        sprite.custom_size = Some(Vec2::new(108.0, height));
        transform.translation.y = head_y + height * 0.5;
    }
    for (_, mut note, _) in &mut percussion_notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS DRUM".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
    }
    for (_, mut note, mut transform, mut color) in &mut vocal_notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS VOCAL".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
        transform.translation.y = CHART_HIT_LINE_Y + (note.start - elapsed) * CHART_NOTE_SPEED;
        if note.missed {
            *color = TextColor(Color::srgb(1.0, 0.3, 0.3));
        }
    }
    if elapsed > performance.duration_seconds + 1.0 {
        next_state.set(AppState::ChartReview);
    }
    if let Ok(mut text) = feedback_text.single_mut() {
        text.0 = if feedback.until >= time.elapsed_secs() {
            feedback.message.clone()
        } else {
            String::new()
        };
    }
}

/// AI_CODE
pub(crate) fn cents_error(actual_hz: f32, expected_hz: f32) -> f32 {
    1200.0 * (actual_hz / expected_hz).log2()
}

/// AI_CODE
pub(crate) fn chart_menu_input(
    mut nav_events: MessageReader<InletEvent<NavigationMessage>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for event in nav_events.read() {
        match event.kind {
            NavigationMessage::Back => {
                next_state.set(AppState::Songs);
            }
            _ => {}
        }
    }
}

/// AI_CODE
pub(crate) fn cleanup_chart_entities(
    mut commands: Commands,
    entities: Query<Entity, With<ChartEntity>>,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}

/// AI_CODE
pub(crate) fn setup_chart_review(mut commands: Commands, session: Res<ChartSession>) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(28.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.95, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(56.0),
            left: Val::Px(100.0),
            ..default()
        },
        ChartReviewText,
    ));
    let _ = session;
}

/// AI_CODE
pub(crate) fn chart_review_display(
    stats: Res<ChartStats>,
    session: Res<ChartSession>,
    mut text: Query<&mut Text, With<ChartReviewText>>,
) {
    let Ok(mut text) = text.single_mut() else {
        return;
    };
    let average_offset = if stats.timing_offsets_ms.is_empty() {
        0.0
    } else {
        stats.timing_offsets_ms.iter().sum::<f32>() / stats.timing_offsets_ms.len() as f32
    };
    let sustain_percent = if stats.sustain_expected == 0 {
        0.0
    } else {
        stats.sustain_successful as f32 / stats.sustain_expected as f32 * 100.0
    };
    // \/ AI_CODE \/
    let tuning_setup = match &session.tuning_choice {
        TuningSetupChoice::KeepCurrent => "current physical tuning; best-effort conversion".into(),
        TuningSetupChoice::ApplyGlobalTransposition(shift) => {
            format!("software transposition choice {shift:+} semitones")
        }
        TuningSetupChoice::UseCompatiblePresets(presets) => format!(
            "input presets after manual retuning: {}",
            presets
                .iter()
                .map(|preset| preset.preset_name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let runtime_status = match &session.runtime_performance {
        Ok(performance) => format!(
            "COMPILED RUNTIME PLAN: {} targets; {} tuning decisions",
            performance
                .tracks
                .iter()
                .map(|track| track.events.len())
                .sum::<usize>(),
            performance
                .tuning_conversion_reports
                .iter()
                .map(|report| report.decisions.len())
                .sum::<usize>(),
        ),
        Err(errors) => format!("RUNTIME PLAN ERROR: {}", errors.join("; ")),
    };
    *text = Text::new(format!(
        "OPEN BAND  //  SONG REVIEW\n\n{}\nTUNING SETUP: {tuning_setup}\n{runtime_status}\n\nCORRECT HITS  {:>3} / {:<3}\nSUSTAIN SUCCESS {:>5.1}%\nAVG ATTACK OFFSET {:>+6.1} ms\n\nEnter: songs     Esc: home",
        session.chart.title, stats.correct_hits, stats.total_notes, sustain_percent, average_offset,
    ));
    // /\ AI_CODE /\
}

/// AI_CODE
pub(crate) fn chart_review_input(
    mut nav_events: MessageReader<InletEvent<NavigationMessage>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for event in nav_events.read() {
        match event.kind {
            NavigationMessage::Back => {
                next_state.set(AppState::Home);
            }
            NavigationMessage::Select => {
                next_state.set(AppState::Songs);
            }
            _ => {}
        }
    }
}

/// AI_CODE
pub(crate) fn cleanup_chart_review(
    mut commands: Commands,
    entities: Query<Entity, With<ChartReviewText>>,
) {
    for entity in &entities {
        commands.entity(entity).despawn();
    }
}
