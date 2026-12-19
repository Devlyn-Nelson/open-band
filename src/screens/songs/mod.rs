use inlet::InletEvent;

use crate::*;

mod binding;
mod highway;
mod tuning;
pub(crate) use binding::{chart_players_system, setup_chart_players};
pub(crate) use tuning::{chart_tuning_check_system, setup_chart_tuning_check};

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

// \/ AI_CODE \/
/// A per-song recording choice and the status of the current chart session. AI_CODE
#[derive(Resource, Default)]
pub(crate) struct GameplayRecordingChoice {
    enabled: bool,
    requested_for_session: bool,
    stop_sent: bool,
}
// /\ AI_CODE /\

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
    pub(crate) bindings: Vec<TrackBindingOverride>,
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

// \/ AI_CODE \/ 
/// Window dimensions retained for gameplay layout without changing target timing. AI_CODE
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ChartViewport {
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) highway_width: f32,
}

/// Menu camera settings temporarily replaced while rendering the 3D highway. AI_CODE
#[derive(Component)]
pub(crate) struct GameplayMenuCameraSettings {
    order: isize,
    clear_color: ClearColorConfig,
}
// /\ AI_CODE /\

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

/// Renderer-independent state for a playable string target. AI_CODE
#[derive(Component)]
pub(crate) struct ChartNoteTarget {
    pub(crate) slot_index: usize,
    pub(crate) start: f32,
    pub(crate) duration: f32,
    pub(crate) pitch_hz: f32,
    pub(crate) required: bool,
    pub(crate) slurred_from_previous: bool,
    pub(crate) matched: bool,
    pub(crate) missed: bool,
    pub(crate) sustain_observed: f32,
    pub(crate) released: bool,
}

/// Renderer-independent state for a playable percussion target. AI_CODE
#[derive(Component)]
pub(crate) struct PercussionNoteTarget {
    pub(crate) slot_index: usize,
    pub(crate) trigger_note: Option<u8>,
    pub(crate) start: f32,
    pub(crate) duration: f32,
    pub(crate) required: bool,
    pub(crate) matched: bool,
    pub(crate) missed: bool,
}

/// Renderer-independent state for a playable vocal target. AI_CODE
#[derive(Component)]
pub(crate) struct VocalNoteTarget {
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

// \/ AI_CODE \/
/// Source event retained on each gameplay target for presentation and diagnostics. AI_CODE
#[allow(dead_code)]
#[derive(Component)]
struct ChartTargetSource(SourceRef);

/// Screen-space bounds for the current 2D string and percussion presentation. AI_CODE
#[derive(Component)]
pub(crate) struct HighwayNote2d {
    hit_line_y: f32,
    top_y: f32,
}

// \/ AI_CODE \/ 
/// Stable 3D presentation data for a highway target. AI_CODE
#[derive(Component)]
pub(crate) struct HighwayNote3d {
    world_x: f32,
    hit_z: f32,
    far_z: f32,
}

/// Screen-space label associated with a 3D note head. AI_CODE
#[derive(Component)]
pub(crate) struct HighwayNoteLabel {
    target: Entity,
    offset_y: f32,
}
// /\ AI_CODE /\

// \/ AI_CODE \/ 
/// Presentation-only mesh shape for a compiled gameplay target. AI_CODE
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HighwayNoteShape {
    Block,
    Cymbal,
    Bar,
    Generic,
}

/// Select string targets as blocks without coupling chart data to mesh types. AI_CODE
pub(crate) fn string_note_shape() -> HighwayNoteShape {
    HighwayNoteShape::Block
}

/// Select percussion presentation from runtime lane-span and symbol metadata. AI_CODE
pub(crate) fn percussion_note_shape(target: &PercussionTarget) -> HighwayNoteShape {
    if target.lane_span.is_some() {
        HighwayNoteShape::Bar
    } else {
        match target.symbol.as_deref() {
            Some("cymbal" | "crash" | "ride" | "hihat" | "china" | "splash") => {
                HighwayNoteShape::Cymbal
            }
            Some("tom" | "cowbell" | "rim" | "cross-stick" | "snare") => {
                HighwayNoteShape::Block
            }
            Some(_) | None => HighwayNoteShape::Generic,
        }
    }
}
// /\ AI_CODE /\

/// Screen-space position for the current 2D vocal presentation. AI_CODE
#[derive(Component)]
pub(crate) struct VocalNote2d {
    lane_y: f32,
    hit_x: f32,
}
// /\ AI_CODE /\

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
    overrides: &[TrackBindingOverride],
    commands: &mut Commands,
    next_state: &mut NextState<AppState>,
    time: &Time,
) {
    let runtime_performance =
        compile_chart_session_with_bindings(&chart, slots, &tuning_choice, overrides);
    let check = runtime_performance
        .as_ref()
        .ok()
        .map(|performance| tuning::TuningCheck::from_performance(performance, slots));
    let needs_check = check.as_ref().is_some_and(|check| !check.ready());
    if let Some(check) = check {
        commands.insert_resource(check);
    }
    commands.insert_resource(ChartSession {
        chart,
        started_at: time.elapsed_secs() + 5.0,
        tuning_choice,
        runtime_performance,
    });
    next_state.set(if needs_check {
        AppState::ChartTuningCheck
    } else {
        AppState::ChartCountdown
    });
}

/// Compile the selected conversion choice without modifying the authored chart.
///
/// AI_CODE
fn compile_chart_session_performance(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_choice: &TuningSetupChoice,
) -> Result<Performance, Vec<String>> {
    compile_chart_session_with_bindings(chart, slots, tuning_choice, &[])
}

/// Compile player-selected part bindings and tuning choices without modifying the score. AI_CODE
fn compile_chart_session_with_bindings(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_choice: &TuningSetupChoice,
    overrides: &[TrackBindingOverride],
) -> Result<Performance, Vec<String>> {
    let selected_tracks = if overrides.is_empty() {
        let automatic = compile_performance_with_tuning_conversion(
            chart,
            PerformanceOptions::default(),
            slots,
            &[],
            TuningConversionOptions::default(),
        )?;
        let report = automatic.binding_report.as_ref().unwrap();
        let issues = report
            .issues
            .iter()
            .filter(|issue| issue.kind != RuntimeBindingIssueKind::Missing)
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>();
        if !issues.is_empty() {
            return Err(issues);
        }
        report
            .bindings
            .iter()
            .map(|binding| binding.track_index)
            .collect::<Vec<_>>()
    } else {
        overrides
            .iter()
            .map(|binding| binding.track_index)
            .collect::<Vec<_>>()
    };
    if selected_tracks.is_empty() {
        return Err(vec![
            "Select at least one part and assign its input to start gameplay".into(),
        ]);
    }
    let counts = [
        InstrumentKind::Strings,
        InstrumentKind::Percussion,
        InstrumentKind::Voice,
    ]
    .map(|kind| {
        selected_tracks
            .iter()
            .filter(|index| {
                chart
                    .tracks
                    .get(**index)
                    .is_some_and(|track| track.kind == kind)
            })
            .count()
    });
    if counts[0] > 3 || counts[1] > 1 || counts[2] > 2 {
        return Err(vec![
            "Prototype supports up to 3 string parts, 1 drum part, and 2 vocalists".into(),
        ]);
    }
    let conversion_options = match tuning_choice {
        TuningSetupChoice::ApplyGlobalTransposition(shift) => TuningConversionOptions {
            global_transposition_semitones: Some(*shift),
            ..Default::default()
        },
        TuningSetupChoice::KeepCurrent | TuningSetupChoice::UseCompatiblePresets(_) => {
            TuningConversionOptions::default()
        }
    };
    let performance = compile_performance_for_tracks(
        chart,
        PerformanceOptions::default(),
        slots,
        overrides,
        conversion_options,
        Some(&selected_tracks),
    )?;
    if let Some(report) = &performance.binding_report
        && !report.is_ready()
    {
        return Err(report
            .issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect());
    }
    Ok(performance)
}

/// Assess runtime tuning compatibility and build the optional pre-play choices.
///
/// AI_CODE
fn build_tuning_setup_session(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_library: &[NamedTuning],
) -> Result<Option<TuningSetupSession>, Vec<String>> {
    build_tuning_setup_with_bindings(chart, slots, tuning_library, &[])
}

/// Preserve explicit player assignments through conversion and physical-retuning choices. AI_CODE
fn build_tuning_setup_with_bindings(
    chart: &Chart,
    slots: &[InstrumentSlot],
    tuning_library: &[NamedTuning],
    bindings: &[TrackBindingOverride],
) -> Result<Option<TuningSetupSession>, Vec<String>> {
    let performance = compile_chart_session_with_bindings(
        chart,
        slots,
        &TuningSetupChoice::KeepCurrent,
        bindings,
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
        bindings: bindings.to_vec(),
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
    match binding::request(&chart, &selection.slots, commands) {
        Ok(true) => next_state.set(AppState::ChartPlayerSetup),
        Ok(false) => {
            if let Err(errors) = prepare_chart(chart, selection, &[], commands, next_state, time) {
                menu.notice = Some(format!("Cannot start song: {}", errors.join("; ")));
            }
        }
        Err(errors) => menu.notice = Some(format!("Cannot start song: {}", errors.join("; "))),
    }
    // /\ AI_CODE /\
}

/// Start the selected song only after its player assignments and conversion validate. AI_CODE
fn prepare_chart(
    chart: Chart,
    selection: &DeviceSelection,
    bindings: &[TrackBindingOverride],
    commands: &mut Commands,
    next_state: &mut NextState<AppState>,
    time: &Time,
) -> Result<(), Vec<String>> {
    match build_tuning_setup_with_bindings(
        &chart,
        &selection.slots,
        &selection.tuning_library,
        bindings,
    ) {
        Ok(Some(setup)) => {
            commands.insert_resource(setup);
            next_state.set(AppState::ChartTuningSetup);
        }
        Ok(None) => begin_chart_countdown(
            chart,
            TuningSetupChoice::KeepCurrent,
            &selection.slots,
            bindings,
            commands,
            next_state,
            time,
        ),
        Err(errors) => return Err(errors),
    }
    Ok(())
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
    // \/ AI_CODE \/
    keyboard: Res<ButtonInput<KeyCode>>,
    mut recording: ResMut<GameplayRecordingChoice>,
    // /\ AI_CODE /\
) {
    // \/ AI_CODE \/
    if keyboard.just_pressed(KeyCode::KeyR) {
        recording.enabled = !recording.enabled;
    }
    // /\ AI_CODE /\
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
    // \/ AI_CODE \/
    recording: Res<GameplayRecordingChoice>,
    stream: Res<InstrumentStream>,
    // /\ AI_CODE /\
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
        "OPEN BAND  //  SONGS\n\n{entries}\n\nUp/Down: select     Enter: play     Esc: home\nR: record bound audio for next song: {}\n{}\nNote display: {:?}{notice}",
        if recording.enabled { "ON" } else { "OFF" }, recording_status_text(&stream.recording_status.get()), CHART_NOTE_DISPLAY
    ));
    // /\ AI_CODE /\
}

// \/ AI_CODE \/
/// Present recorder state without hiding incomplete takes or write errors. AI_CODE
fn recording_status_text(status: &RecordingStatus) -> String {
    match status {
        RecordingStatus::Inactive(Some(path)) => format!("Last recording saved: {path}"),
        RecordingStatus::Inactive(None) => String::new(),
        RecordingStatus::Starting => "Recording: starting".into(),
        RecordingStatus::Active(path) => format!("Recording: {path}"),
        RecordingStatus::Stopping(_) => "Recording: finalizing".into(),
        RecordingStatus::Error(error) => format!("Recording error: {error}"),
    }
}

/// Request the bound audio inputs when the countdown begins. AI_CODE
pub(crate) fn start_gameplay_take(
    mut choice: ResMut<GameplayRecordingChoice>,
    session: Res<ChartSession>,
    selection: Res<DeviceSelection>,
    stream: Res<InstrumentStream>,
    time: Res<Time>,
) {
    choice.requested_for_session = choice.enabled;
    choice.enabled = false;
    choice.stop_sent = false;
    if !choice.requested_for_session { return; }
    let Some(report) = session.runtime_performance.as_ref().ok().and_then(|performance| performance.binding_report.as_ref()) else {
        stream.recording_status.set(RecordingStatus::Error("Cannot record: chart bindings are unavailable".into()));
        return;
    };
    let mut audio_slots = Vec::new();
    let mut midi_slots = Vec::new();
    let bindings = report.bindings.iter().map(|binding| {
        if let Some(slot) = selection.slots.get(binding.slot_index) {
            let list = if slot.kind == InstrumentKind::Percussion { &mut midi_slots } else { &mut audio_slots };
            if !list.contains(&binding.slot_index) { list.push(binding.slot_index); }
        }
        serde_json::json!({"track_index": binding.track_index, "slot_index": binding.slot_index, "runtime_tuning": binding.runtime_tuning, "runtime_kit": binding.runtime_kit})
    }).collect::<Vec<_>>();
    if audio_slots.is_empty() {
        stream.recording_status.set(RecordingStatus::Error("No bound audio inputs to record; MIDI capture is not supported yet".into()));
        return;
    }
    let now = std::time::Instant::now();
    let remaining = session.started_at - time.elapsed_secs();
    let offset = std::time::Duration::from_secs_f32(remaining.abs());
    let song_start = if remaining >= 0.0 { now.checked_add(offset) } else { now.checked_sub(offset) }.unwrap_or(now);
    let request = TakeRequest {
        slots: audio_slots,
        omitted_midi_slots: midi_slots,
        chart: serde_json::to_value(&session.chart).expect("chart serializes"),
        bindings: serde_json::Value::Array(bindings),
        requested_at: now,
        song_start,
    };
    stream.recording_status.set(RecordingStatus::Starting);
    if let Err(error) = stream.recording_commands.send(RecordingCommand::StartTake(request)) {
        stream.recording_status.set(RecordingStatus::Error(format!("Could not start gameplay take: {error}")));
    }
}

/// Stop the requested take on normal completion, abort, or countdown failure. AI_CODE
pub(crate) fn stop_gameplay_take(mut choice: ResMut<GameplayRecordingChoice>, stream: Res<InstrumentStream>) {
    if !choice.requested_for_session || choice.stop_sent { return; }
    if let Err(error) = stream.recording_commands.send(RecordingCommand::StopTake(std::time::Instant::now())) {
        stream.recording_status.set(RecordingStatus::Error(format!("Could not stop gameplay take: {error}")));
        return;
    }
    choice.stop_sent = true;
    match stream.recording_status.get() {
        RecordingStatus::Active(path) => stream.recording_status.set(RecordingStatus::Stopping(Some(path))),
        RecordingStatus::Starting => stream.recording_status.set(RecordingStatus::Stopping(None)),
        _ => {}
    }
}
// /\ AI_CODE /\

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
                    &setup.bindings,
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

    /// Leaving gameplay removes its entities and restores the menu camera for both exit paths. AI_CODE
    #[test]
    fn gameplay_exit_restores_menu_camera_and_cleans_entities() {
        for destination in [AppState::Songs, AppState::ChartReview] {
            let mut app = App::new();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .insert_state(AppState::ChartGameplay)
                .add_message::<InletEvent<NavigationMessage>>()
                .add_systems(OnEnter(AppState::ChartGameplay), setup_chart_gameplay)
                .add_systems(
                    Update,
                    chart_menu_input.run_if(in_state(AppState::ChartGameplay)),
                )
                .add_systems(
                    OnExit(AppState::ChartGameplay),
                    (cleanup_chart_entities, restore_gameplay_menu_camera),
                );
            app.insert_resource(ChartSession {
                chart: tuning_test_chart(),
                started_at: 0.0,
                tuning_choice: TuningSetupChoice::KeepCurrent,
                runtime_performance: Err(vec!["presentation test".into()]),
            });
            let original_color = Color::srgb(0.1, 0.2, 0.3);
            let camera = app
                .world_mut()
                .spawn((
                    MenuCamera,
                    Camera {
                        order: 3,
                        clear_color: ClearColorConfig::Custom(original_color),
                        ..default()
                    },
                ))
                .id();
            app.update();
            let gameplay_camera = app.world().get::<Camera>(camera).unwrap();
            assert_eq!(gameplay_camera.order, 10);
            assert!(matches!(gameplay_camera.clear_color, ClearColorConfig::None));
            let gameplay_entities: Vec<Entity> = app
                .world_mut()
                .query_filtered::<Entity, With<ChartEntity>>()
                .iter(app.world())
                .collect();
            assert!(!gameplay_entities.is_empty());
            if destination == AppState::Songs {
                app.world_mut().write_message(InletEvent {
                    player: 0,
                    kind: NavigationMessage::Back,
                    data: inlet::TriggerValue::Pressed(true),
                    duration: std::time::Duration::ZERO,
                });
                app.update();
            } else {
                app.world_mut()
                    .resource_mut::<NextState<AppState>>()
                    .set(destination.clone());
            }
            app.update();
            assert_eq!(app.world().resource::<State<AppState>>().get(), &destination);
            assert!(
                gameplay_entities
                    .iter()
                    .all(|entity| app.world().get_entity(*entity).is_err())
            );
            let menu_camera = app.world().get::<Camera>(camera).unwrap();
            assert_eq!(menu_camera.order, 3);
            assert!(
                matches!(menu_camera.clear_color, ClearColorConfig::Custom(color) if color == original_color)
            );
            assert!(
                app.world()
                    .get::<GameplayMenuCameraSettings>(camera)
                    .is_none()
            );
        }
    }

    /// A released sustain remains drawn until its entire scheduled length has passed. AI_CODE
    #[test]
    fn released_sustain_stays_visible_until_tail_passes() {
        let chart = tuning_test_chart();
        let performance = compile_chart_session_performance(
            &chart,
            &[string_slot(&["E1", "A1", "D2", "G2"])],
            &TuningSetupChoice::KeepCurrent,
        )
        .unwrap();
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart,
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Ok(performance),
        });
        app.insert_resource(InstrumentStream::test_stub());
        app.insert_resource(ChartStats::default());
        app.insert_resource(ChartFeedback::default());
        app.insert_resource(NextState::<AppState>::default());
        let entity = app.world_mut().spawn((
            ChartNoteTarget {
                slot_index: 0,
                start: 0.0,
                duration: 2.0,
                pitch_hz: 41.0,
                required: true,
                slurred_from_previous: false,
                matched: true,
                missed: false,
                sustain_observed: 0.0,
                released: false,
            },
            HighwayNote2d { hit_line_y: -250.0, top_y: 170.0 },
            HighwayNote3d {
                world_x: 0.0,
                hit_z: highway::CHART_WORLD_HIT_Z,
                far_z: highway::CHART_WORLD_FAR_Z,
            },
            Transform::default(),
            Visibility::Hidden,
        )).id();
        app.add_systems(Update, (chart_gameplay_system, chart_note_motion, chart_note_visibility).chain());
        app.world().resource::<InstrumentStream>().sender.send(InstrumentEvent {
            instrument: Instrument { slot: 0, kind: InstrumentKind::Strings, strings: 4 },
            strength: 1.0,
            note: NoteData::Pitch(41.0),
            noise_floor: 0.0,
            phase: NotePhase::End,
            duration_secs: 0.1,
        }).unwrap();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.1));
        app.update();
        assert!(app.world().get::<ChartNoteTarget>(entity).unwrap().released);
        assert_eq!(*app.world().get::<Visibility>(entity).unwrap(), Visibility::Inherited);
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.8));
        app.update();
        assert_eq!(*app.world().get::<Visibility>(entity).unwrap(), Visibility::Inherited);
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(0.2));
        app.update();
        assert_eq!(*app.world().get::<Visibility>(entity).unwrap(), Visibility::Hidden);
    }

    /// Projected labels track their own note heads and hide with their targets. AI_CODE
    #[test]
    fn note_labels_follow_projected_heads() {
        use bevy::camera::{CameraProjection, PerspectiveProjection, RenderTargetInfo};

        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart: tuning_test_chart(),
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Err(vec!["presentation test".into()]),
        });
        let camera = |clip_from_view| Camera {
            computed: bevy::camera::ComputedCameraValues {
                clip_from_view,
                target_info: Some(RenderTargetInfo {
                    physical_size: UVec2::new(1200, 720),
                    scale_factor: 1.0,
                }),
                ..default()
            },
            ..default()
        };
        let transform_3d = Transform::from_xyz(0.0, 48.0, 66.0)
            .looking_at(Vec3::new(0.0, 0.0, -30.0), Vec3::Y);
        app.world_mut().spawn((
            Camera3d::default(),
            camera(
                PerspectiveProjection {
                    aspect_ratio: 1200.0 / 720.0,
                    ..default()
                }
                .get_clip_from_view(),
            ),
            GlobalTransform::from(transform_3d),
        ));
        app.world_mut().spawn((
            Camera2d,
            MenuCamera,
            camera(Mat4::IDENTITY),
            GlobalTransform::IDENTITY,
        ));
        let note = app
            .world_mut()
            .spawn((
                HighwayNote3d {
                    world_x: -10.0,
                    hit_z: highway::CHART_WORLD_HIT_Z,
                    far_z: highway::CHART_WORLD_FAR_Z,
                },
                Visibility::Inherited,
                ChartNoteTarget {
                    slot_index: 0,
                    start: 0.0,
                    duration: 1.0,
                    pitch_hz: 41.0,
                    required: true,
                    slurred_from_previous: false,
                    matched: false,
                    missed: false,
                    sustain_observed: 0.0,
                    released: false,
                },
            ))
            .id();
        let label = app
            .world_mut()
            .spawn((
                HighwayNoteLabel { target: note, offset_y: 0.0 },
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        app.add_systems(Update, chart_note_labels);
        app.update();
        let first = app.world().get::<Transform>(label).unwrap().translation;
        assert!(first.x < 0.0);
        assert_eq!(
            *app.world().get::<Visibility>(label).unwrap(),
            Visibility::Inherited
        );
        app.world_mut().get_mut::<HighwayNote3d>(note).unwrap().world_x = 10.0;
        app.update();
        assert!(app.world().get::<Transform>(label).unwrap().translation.x > 0.0);
        *app.world_mut().get_mut::<Visibility>(note).unwrap() = Visibility::Hidden;
        app.update();
        assert_eq!(
            *app.world().get::<Visibility>(label).unwrap(),
            Visibility::Hidden
        );
    }

    /// Window dimensions do not alter timing or lane identity. AI_CODE
    #[test]
    fn viewport_resize_preserves_target_clock_and_lane_identity() {
        let start = 3.0;
        let narrow = highway::tile_width(800.0, 4);
        let wide = highway::tile_width(1600.0, 4);
        assert!(narrow > 0.0);
        assert!(wide > narrow);
        assert_eq!(highway::target_z(start, 3.0), highway::CHART_WORLD_HIT_Z);
    }

    /// Simultaneous runtime targets retain separate presentation entities. AI_CODE
    #[test]
    fn simultaneous_targets_keep_distinct_entities() {
        let chart: Chart = serde_json::from_str(
            r#"{
                "version": 1,
                "title": "Chord test",
                "resolution": 960,
                "tempo_map": [{ "start": 0, "bpm": 120.0 }],
                "time_signature_map": [{ "start": 0, "numerator": 4, "denominator": 4 }],
                "tracks": [{
                    "name": "Bass",
                    "kind": "strings",
                    "tuning": { "strings": ["E1", "A1", "D2", "G2"] },
                    "clef": "bass",
                    "key_signature": { "fifths": 0, "mode": "major" },
                    "notes": [
                        { "start": 0, "length": 4, "note": "E1" },
                        { "start": 0, "length": 4, "note": "A1" }
                    ]
                }]
            }"#,
        )
        .unwrap();
        let performance = compile_chart_session_performance(
            &chart,
            &[string_slot(&["E1", "A1", "D2", "G2"])],
            &TuningSetupChoice::KeepCurrent,
        )
        .unwrap();
        let events = &performance.tracks[0].events;
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].start_seconds, events[1].start_seconds);
    }

    /// Presentation shape selection keeps chart/runtime target data separate. AI_CODE
    #[test]
    fn highway_note_shapes_select_from_runtime_metadata() {
        assert_eq!(
            string_note_shape(),
            HighwayNoteShape::Block,
        );
        assert_eq!(
            percussion_note_shape(&PercussionTarget {
                piece: "kick".into(),
                lane: None,
                lane_span: Some("yellow".into()),
                symbol: None,
            }),
            HighwayNoteShape::Bar,
        );
        assert_eq!(
            percussion_note_shape(&PercussionTarget {
                piece: "crash".into(),
                lane: Some(3),
                lane_span: None,
                symbol: Some("crash".into()),
            }),
            HighwayNoteShape::Cymbal,
        );
        assert_eq!(
            percussion_note_shape(&PercussionTarget {
                piece: "mystery".into(),
                lane: Some(1),
                lane_span: None,
                symbol: Some("future-shape".into()),
            }),
            HighwayNoteShape::Generic,
        );
    }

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

    /// Recording is opt-in per song and starts and stops only the bound audio slot. AI_CODE
    #[test]
    fn gameplay_take_choice_sends_bound_start_and_stop() {
        for enabled in [false, true] {
            let chart = tuning_test_chart();
            let slots = vec![string_slot(&["E1", "A1", "D2", "G2"])];
            let performance = compile_chart_session_with_bindings(&chart, &slots, &TuningSetupChoice::KeepCurrent, &[]).unwrap();
            let (sender, commands) = std::sync::mpsc::channel();
            let mut stream = InstrumentStream::test_stub();
            stream.recording_commands = sender;
            let mut app = App::new();
            app.insert_resource(Time::<()>::default());
            app.insert_resource(GameplayRecordingChoice { enabled, requested_for_session: false, stop_sent: false });
            app.insert_resource(DeviceSelection { audio_devices: vec![], string_devices: vec![], midi_devices: vec![], tuning_library: vec![], kit_library: vec![], slots, focus: 0 });
            app.insert_resource(ChartSession { chart, started_at: 5.0, tuning_choice: TuningSetupChoice::KeepCurrent, runtime_performance: Ok(performance) });
            app.insert_resource(stream);
            app.add_systems(Update, (start_gameplay_take, stop_gameplay_take).chain());
            app.update();
            assert!(!app.world().resource::<GameplayRecordingChoice>().enabled);
            if enabled {
                match commands.try_recv().unwrap() {
                    RecordingCommand::StartTake(request) => {
                        assert_eq!(request.slots, vec![0]);
                        assert!(request.omitted_midi_slots.is_empty());
                        assert_eq!(request.bindings[0]["track_index"], 0);
                        assert_eq!(request.bindings[0]["slot_index"], 0);
                        assert!(request.song_start > request.requested_at);
                    }
                    _ => panic!("expected a gameplay take request"),
                }
                assert!(matches!(commands.try_recv().unwrap(), RecordingCommand::StopTake(_)));
                use bevy::ecs::system::RunSystemOnce;
                app.world_mut().run_system_once(stop_gameplay_take).unwrap();
                assert!(commands.try_recv().is_err());
            } else {
                assert!(commands.try_recv().is_err());
            }
        }
    }

    /// Six explicit players produce four highways and two separate vocal parts. AI_CODE
    #[test]
    fn six_player_runtime_spawns_bound_gameplay_scene() {
        let mut chart: Chart =
            serde_json::from_str(include_str!("../../../charts/easy-band-jam.json")).unwrap();
        let mut guitar = chart.tracks[1].clone();
        guitar.name = "Rhythm".into();
        let mut vocal_chart = serde_json::to_value(tuning_test_chart()).unwrap();
        vocal_chart["tracks"][0] = serde_json::json!({ "name": "Voice", "kind": "voice",
            "phrases": [{ "start": 0, "duration_ticks": 960, "text": "la",
                "notes": [{ "start": 0, "length": 4, "note": "C4" }] }] });
        let vocal_chart: Chart = serde_json::from_value(vocal_chart).unwrap();
        let mut voice = vocal_chart.tracks[0].clone();
        chart.tracks.push(voice.clone());
        voice.name = "Harmony".into();
        chart.tracks.push(guitar);
        chart.tracks.push(voice);
        let slots = chart
            .tracks
            .iter()
            .map(|track| InstrumentSlot {
                tuning: track.tuning.clone(),
                kit: track.kit.clone(),
                ..InstrumentSlot::default_for(track.kind)
            })
            .collect::<Vec<_>>();
        let overrides = (0..chart.tracks.len())
            .map(|index| TrackBindingOverride {
                track_index: index,
                slot_index: index,
            })
            .collect::<Vec<_>>();
        let performance = compile_chart_session_with_bindings(
            &chart,
            &slots,
            &TuningSetupChoice::KeepCurrent,
            &overrides,
        )
        .unwrap();
        let highways = highway::from_performance(&performance, 1200.0);
        assert_eq!(highways.len(), 4);
        assert_eq!(
            highways
                .iter()
                .map(|highway| highway.lanes)
                .collect::<Vec<_>>(),
            vec![4, 6, 4, 6]
        );
        let models = build_chart_highways(&performance, 1200.0);
        assert_eq!(models.len(), 4);
        assert!(models.iter().all(|model| model.kind != InstrumentKind::Voice));
        assert_eq!(
            models
                .iter()
                .map(|model| model.slot_index)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4
        );
        assert!(!tuning::TuningCheck::from_performance(&performance, &slots).ready());
        let (total_notes, sustain_expected) = required_performance_counts(&performance);
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart,
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Ok(performance),
        });
        app.insert_resource(InstrumentStream::test_stub());
        app.insert_resource(ChartStats {
            total_notes,
            sustain_expected,
            ..default()
        });
        app.insert_resource(ChartFeedback::default());
        app.insert_resource(NextState::<AppState>::default());
        app.add_systems(Startup, setup_chart_gameplay);
        app.add_systems(
            Update,
            (
                chart_gameplay_system,
                chart_note_motion,
                chart_feedback_display,
                chart_note_visibility,
            )
                .chain(),
        );
        app.update();
        let mut vocals = app.world_mut().query::<&VocalNoteTarget>();
        let vocal_slots = vocals
            .iter(app.world())
            .map(|note| note.slot_index)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(vocal_slots.len(), 2);
        let mut strings = app.world_mut().query::<&ChartNoteTarget>();
        let string_slots = strings
            .iter(app.world())
            .map(|note| note.slot_index)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(string_slots.len(), 3);

        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<ChartNoteTarget>>();
        let entity = query.iter(app.world()).next().unwrap();
        app.world_mut()
            .get_mut::<ChartNoteTarget>(entity)
            .unwrap()
            .matched = true;
        {
            let mut feedback = app.world_mut().resource_mut::<ChartFeedback>();
            feedback.message = "HIT".into();
            feedback.until = 1.0;
        }
        app.update();
        let note = app.world().get::<ChartNoteTarget>(entity).unwrap();
        let presentation = app.world().get::<HighwayNote3d>(entity).unwrap();
        let head_z = highway::target_z(note.start, 0.0);
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.y,
            0.0
        );
        assert_eq!(
            app.world().get::<Transform>(entity).unwrap().translation.z,
            head_z - (((note.duration / highway::CHART_LOOKAHEAD_SECONDS)
                * (presentation.hit_z - presentation.far_z).abs())
                .max(highway::CHART_NOTE_DEPTH)
                * 0.5)
        );
        let mut feedback_text = app
            .world_mut()
            .query_filtered::<&Text2d, With<ChartFeedbackText>>();
        assert_eq!(feedback_text.single(app.world()).unwrap().0, "HIT");
    }

    /// The actual multi-part song plays with one bass highway and no inactive score targets. AI_CODE
    #[test]
    fn freak_on_a_leash_plays_with_only_bass() {
        let chart: Chart =
            serde_json::from_str(include_str!("../../../charts/freak-on-a-leash.json")).unwrap();
        let original = serde_json::to_value(&chart).unwrap();
        let bass_index = chart
            .tracks
            .iter()
            .position(|track| track.name == "Bass")
            .unwrap();
        let slot = string_slot(&["B0", "E1", "A1", "D2", "G2"]);
        let overrides = [TrackBindingOverride {
            track_index: bass_index,
            slot_index: 0,
        }];
        let performance = compile_chart_session_with_bindings(
            &chart,
            &[slot],
            &TuningSetupChoice::KeepCurrent,
            &overrides,
        )
        .unwrap();
        assert_eq!(performance.tracks.len(), 1);
        assert_eq!(performance.tracks[0].track_index, bass_index);
        assert!(
            performance.tracks[0]
                .events
                .iter()
                .all(|event| event.source.track_index == bass_index)
        );
        let report = performance.binding_report.as_ref().unwrap();
        assert!(report.is_ready());
        assert_eq!(report.track_count, 1);
        let highways = highway::from_performance(&performance, 1200.0);
        assert_eq!(highways.len(), 1);
        assert_eq!(highways[0].lanes, 5);
        assert_eq!(highways[0].track_index, bass_index);
        assert!(
            performance
                .tuning_conversion_reports
                .iter()
                .all(|report| report.track_index == bass_index)
        );
        let (total_notes, _) = required_performance_counts(&performance);
        assert!(total_notes > 0);
        assert_eq!(
            total_notes,
            performance.tracks[0]
                .events
                .iter()
                .filter(|event| event.required)
                .count()
        );
        assert_eq!(serde_json::to_value(&chart).unwrap(), original);

        let mut app = App::new();
        app.insert_resource(ChartSession {
            chart,
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Ok(performance),
        });
        app.add_systems(Startup, setup_chart_gameplay);
        app.update();
        let mut notes = app.world_mut().query::<&ChartNoteTarget>();
        assert_eq!(notes.iter(app.world()).count(), total_notes);
        let mut drums = app.world_mut().query::<&PercussionNoteTarget>();
        assert_eq!(drums.iter(app.world()).count(), 0);
        let mut vocals = app.world_mut().query::<&VocalNoteTarget>();
        assert_eq!(vocals.iter(app.world()).count(), 0);
    }

    /// Inactive parts do not consume player limits or renumber the selected source track. AI_CODE
    #[test]
    fn selected_part_preserves_source_index_and_ignores_inactive_roster() {
        let mut chart = tuning_test_chart();
        chart.tracks = vec![chart.tracks[0].clone(); 5];
        let slots = [string_slot(&["E1", "A1", "D2", "G2"])];
        let performance = compile_chart_session_with_bindings(
            &chart,
            &slots,
            &TuningSetupChoice::KeepCurrent,
            &[TrackBindingOverride {
                track_index: 3,
                slot_index: 0,
            }],
        )
        .unwrap();
        assert_eq!(performance.tracks[0].track_index, 3);
        assert_eq!(performance.tracks[0].events[0].source.track_index, 3);
        assert_eq!(highway::from_performance(&performance, 1200.0).len(), 1);
        assert_eq!(required_performance_counts(&performance).0, 1);
        assert!(
            compile_chart_session_with_bindings(
                &chart,
                &slots,
                &TuningSetupChoice::KeepCurrent,
                &[
                    TrackBindingOverride {
                        track_index: 3,
                        slot_index: 0
                    },
                    TrackBindingOverride {
                        track_index: 4,
                        slot_index: 0
                    }
                ]
            )
            .is_err()
        );
    }

    /// At least one runtime player is needed, and active rosters must fit prototype limits. AI_CODE
    #[test]
    fn gameplay_rejects_missing_bindings_and_excess_parts() {
        let mut chart = tuning_test_chart();
        assert!(
            compile_chart_session_performance(&chart, &[], &TuningSetupChoice::KeepCurrent)
                .is_err()
        );
        chart.tracks = vec![chart.tracks[0].clone(); 4];
        let slots = vec![string_slot(&["E1", "A1", "D2", "G2"]); 4];
        let overrides = (0..4)
            .map(|index| TrackBindingOverride {
                track_index: index,
                slot_index: index,
            })
            .collect::<Vec<_>>();
        let errors = compile_chart_session_with_bindings(
            &chart,
            &slots,
            &TuningSetupChoice::KeepCurrent,
            &overrides,
        )
        .unwrap_err();
        assert!(errors[0].contains("up to 3 string parts"));
    }

    /// Runtime lane counts can differ from score tuning; unbound performance has no highways. AI_CODE
    #[test]
    fn highway_lane_counts_follow_runtime_bindings() {
        let chart = tuning_test_chart();
        let slot = string_slot(&["E1", "A1", "D2", "G2", "B2", "E3", "A3"]);
        let performance =
            compile_chart_session_performance(&chart, &[slot], &TuningSetupChoice::KeepCurrent)
                .unwrap();
        assert_eq!(highway::from_performance(&performance, 1200.0)[0].lanes, 7);
        assert_eq!(chart.tracks[0].tuning.as_ref().unwrap().strings.len(), 4);
        let unbound =
            compile_performance_with_options(&chart, PerformanceOptions::default()).unwrap();
        assert!(highway::from_performance(&unbound, 1200.0).is_empty());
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

    /// Gameplay initializes without any presentation entities. AI_CODE
    #[test]
    fn chart_gameplay_system_initializes_without_visuals() {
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

    /// Hidden targets without renderer components still match and score sustains. AI_CODE
    #[test]
    fn gameplay_scores_hidden_string_without_render_components() {
        let chart = tuning_test_chart();
        let performance = compile_chart_session_performance(
            &chart,
            &[string_slot(&["E1", "A1", "D2", "G2"])],
            &TuningSetupChoice::KeepCurrent,
        )
        .unwrap();
        let source = performance.tracks[0].events[0].source.clone();
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart,
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Ok(performance),
        });
        app.insert_resource(InstrumentStream::test_stub());
        app.insert_resource(ChartStats::default());
        app.insert_resource(ChartFeedback::default());
        app.insert_resource(NextState::<AppState>::default());
        app.add_systems(Startup, setup_chart_gameplay);
        app.add_systems(
            Update,
            (
                chart_gameplay_system,
                chart_note_motion,
                chart_note_visibility,
            )
                .chain(),
        );
        app.update();

        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<ChartNoteTarget>>();
        let entity = query.single(app.world()).unwrap();
        assert_eq!(
            app.world().get::<ChartTargetSource>(entity).unwrap().0,
            source
        );
        let target = app.world().get::<ChartNoteTarget>(entity).unwrap();
        let pitch = target.pitch_hz;
        let duration = target.duration;
        assert!(duration > 0.0);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(100));
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(entity),
            Some(&Visibility::Inherited)
        );
        *app.world_mut().get_mut::<Visibility>(entity).unwrap() = Visibility::Hidden;
        app.world_mut().entity_mut(entity).remove::<Transform>();

        let send = |app: &App, slot, phase, duration_secs| {
            app.world()
                .resource::<InstrumentStream>()
                .sender
                .send(InstrumentEvent {
                    instrument: Instrument {
                        slot,
                        kind: InstrumentKind::Strings,
                        strings: 4,
                    },
                    strength: 1.0,
                    note: NoteData::Pitch(pitch),
                    noise_floor: 0.0,
                    phase,
                    duration_secs,
                })
                .unwrap();
        };
        send(&app, 1, NotePhase::Start, 0.0);
        app.update();
        assert!(!app.world().get::<ChartNoteTarget>(entity).unwrap().matched);
        assert_eq!(
            app.world().resource::<ChartFeedback>().message,
            "WRONG NOTE"
        );

        send(&app, 0, NotePhase::Start, 0.0);
        app.update();
        assert!(app.world().get::<ChartNoteTarget>(entity).unwrap().matched);
        assert_eq!(app.world().resource::<ChartStats>().correct_hits, 1);
        assert!(
            app.world()
                .resource::<ChartFeedback>()
                .message
                .starts_with("HIT")
        );

        send(&app, 0, NotePhase::End, duration);
        app.update();
        assert_eq!(app.world().resource::<ChartStats>().sustain_successful, 1);
        assert!(app.world().get::<ChartNoteTarget>(entity).unwrap().released);
        send(&app, 0, NotePhase::End, duration);
        app.update();
        assert_eq!(app.world().resource::<ChartStats>().sustain_successful, 1);
    }

    /// Optional drums and vocal slurs match without any visual components. AI_CODE
    #[test]
    fn gameplay_scores_unrendered_drum_and_vocal_targets() {
        let chart = tuning_test_chart();
        let performance = compile_chart_session_performance(
            &chart,
            &[string_slot(&["E1", "A1", "D2", "G2"])],
            &TuningSetupChoice::KeepCurrent,
        )
        .unwrap();
        let mut app = App::new();
        app.insert_resource(Time::<()>::default());
        app.insert_resource(ChartSession {
            chart,
            started_at: 0.0,
            tuning_choice: TuningSetupChoice::KeepCurrent,
            runtime_performance: Ok(performance),
        });
        app.insert_resource(InstrumentStream::test_stub());
        app.insert_resource(ChartStats::default());
        app.insert_resource(ChartFeedback::default());
        app.insert_resource(NextState::<AppState>::default());
        app.add_systems(Update, chart_gameplay_system);
        let drum = app
            .world_mut()
            .spawn(PercussionNoteTarget {
                slot_index: 1,
                trigger_note: Some(38),
                start: 0.0,
                duration: 0.0,
                required: false,
                matched: false,
                missed: false,
            })
            .id();
        let vocal = app
            .world_mut()
            .spawn(VocalNoteTarget {
                slot_index: 2,
                start: 0.0,
                duration: 0.5,
                pitch_hz: 440.0,
                required: true,
                slurred_from_previous: true,
                matched: false,
                missed: false,
                sustain_observed: 0.0,
            })
            .id();
        let sender = &app.world().resource::<InstrumentStream>().sender;
        for (kind, slot, phase, note, duration_secs) in [
            (
                InstrumentKind::Percussion,
                1,
                NotePhase::Start,
                NoteData::Midi(38),
                0.0,
            ),
            (
                InstrumentKind::Voice,
                2,
                NotePhase::Sustain,
                NoteData::Pitch(440.0),
                0.4,
            ),
        ] {
            sender
                .send(InstrumentEvent {
                    instrument: Instrument {
                        slot,
                        kind,
                        strings: 0,
                    },
                    strength: 1.0,
                    note,
                    noise_floor: 0.0,
                    phase,
                    duration_secs,
                })
                .unwrap();
        }
        app.update();
        assert!(
            app.world()
                .get::<PercussionNoteTarget>(drum)
                .unwrap()
                .matched
        );
        assert!(app.world().get::<VocalNoteTarget>(vocal).unwrap().matched);
        assert_eq!(app.world().resource::<ChartStats>().correct_hits, 1);
        assert_eq!(app.world().resource::<ChartFeedback>().message, "SLUR HIT");
        app.world()
            .resource::<InstrumentStream>()
            .sender
            .send(InstrumentEvent {
                instrument: Instrument {
                    slot: 2,
                    kind: InstrumentKind::Voice,
                    strings: 0,
                },
                strength: 0.0,
                note: NoteData::Pitch(440.0),
                noise_floor: 0.0,
                phase: NotePhase::End,
                duration_secs: 0.4,
            })
            .unwrap();
        app.update();
        assert_eq!(app.world().resource::<ChartStats>().sustain_successful, 1);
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
pub(crate) fn setup_chart_gameplay(
    mut commands: Commands,
    session: Res<ChartSession>,
    windows: Query<&Window>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut menu_cameras: Query<(Entity, &mut Camera), With<MenuCamera>>,
) {
    // \/ AI_CODE \/ 
    if let Ok(window) = windows.single() {
        commands.insert_resource(ChartViewport {
            width: window.width(),
            height: window.height(),
            highway_width: (window.width() - 80.0)
                .max(160.0)
                .min(highway::CHART_MAX_LAYOUT_WIDTH),
        });
    }
    // /\ AI_CODE /\
    // \/ AI_CODE \/ 
    if let Ok((entity, mut camera)) = menu_cameras.single_mut() {
        commands.entity(entity).insert(GameplayMenuCameraSettings {
            order: camera.order,
            clear_color: camera.clear_color,
        });
        camera.order = 10;
        camera.clear_color = ClearColorConfig::None;
    }
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(0.0, 48.0, 66.0)
            .looking_at(Vec3::new(0.0, 0.0, -30.0), Vec3::Y),
        ChartEntity,
    ));
    // /\ AI_CODE /\
    commands.spawn((
        Text2d::new(""),
        TextFont {
            font_size: FontSize::Px(30.0),
            ..default()
        },
        TextColor(Color::srgb(0.3, 1.0, 0.45)),
        Transform::from_xyz(0.0, -325.0, 6.0),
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
    let width = windows
        .single()
        .map(|window| window.width() - 80.0)
        .unwrap_or(1200.0);
    let highway_width = width.min(highway::CHART_MAX_LAYOUT_WIDTH);
    let highways = highway::from_performance(performance, highway_width);
    let models = build_chart_highways(performance, highway_width);
    for highway in &highways {
        let model = models
            .iter()
            .find(|model| model.track_index == highway.track_index)
            .unwrap();
        highway::spawn(
            &mut commands,
            meshes.as_deref_mut(),
            materials.as_deref_mut(),
            highway,
            model,
        );
    }
    let mut vocal_row = 0;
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

        let highway = highways
            .iter()
            .find(|highway| highway.track_index == track.track_index);
        let vocal_y = 275.0 - vocal_row as f32 * 55.0;
        if track.kind == InstrumentKind::Voice {
            commands.spawn((
                Text2d::new(format!("{} / P{}", track.name, slot_index + 1)),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_xyz(-500.0, vocal_y + 20.0, 3.0),
                ChartEntity,
            ));
            commands.spawn((
                Sprite::from_color(Color::srgb(0.2, 0.3, 0.3), Vec2::new(width, 2.0)),
                Transform::from_xyz(0.0, vocal_y, 0.0),
                ChartEntity,
            ));
            commands.spawn((
                Sprite::from_color(Color::WHITE, Vec2::new(3.0, 34.0)),
                Transform::from_xyz(-width / 2.0 + 100.0, vocal_y, 2.0),
                ChartEntity,
            ));
            vocal_row += 1;
        }
        let vocal_pitches = track
            .events
            .iter()
            .filter_map(|event| {
                if let RuntimeTarget::Voice(target) = &event.target {
                    Some(target.midi)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let vocal_min = vocal_pitches.iter().min().copied().unwrap_or(60) as f32;
        let vocal_range =
            (vocal_pitches.iter().max().copied().unwrap_or(72) as f32 - vocal_min).max(1.0);

        for event in &track.events {
            let guidance = runtime_guidance_label(event);
            match &event.target {
                RuntimeTarget::Strings(target) => {
                    let entity = commands
                        .spawn((
                            ChartNoteTarget {
                                slot_index,
                                start: event.start_seconds,
                                duration: event.duration_seconds,
                                pitch_hz: target.frequency_hz,
                                required: event.required,
                                slurred_from_previous: event.slurred_from_previous,
                                matched: false,
                                missed: false,
                                sustain_observed: 0.0,
                                released: false,
                            },
                            ChartTargetSource(event.source.clone()),
                            ChartEntity,
                        ))
                        .id();
                    let Some(highway) = highway else { continue };
                    let x = highway.lane_x(target.string);
                    let label = match CHART_NOTE_DISPLAY {
                        NoteDisplayMode::Fret => format!("{}", target.fret),
                        NoteDisplayMode::Note => format!("{} {}", target.fret, target.note_name),
                        NoteDisplayMode::Both => {
                            format!("{} {}", target.fret, target.note_name)
                        }
                    };
                    let world_x = highway.world_x(x);
                    let lane_width = highway.world_lane_width() * 0.8;
                    let mut target_entity = commands.entity(entity);
                    target_entity.insert((
                            Transform::from_xyz(
                                world_x,
                                0.0,
                                highway::target_z(event.start_seconds, 0.0),
                            ),
                            Visibility::Inherited,
                            HighwayNote2d {
                                hit_line_y: highway.hit_y,
                                top_y: highway.top_y,
                            },
                            HighwayNote3d {
                                world_x,
                                hit_z: highway::CHART_WORLD_HIT_Z,
                                far_z: highway::CHART_WORLD_FAR_Z,
                            },
                        ));
                    highway::spawn_note_shape(
                        &mut target_entity,
                        meshes.as_deref_mut(),
                        materials.as_deref_mut(),
                        string_note_shape(),
                        lane_width,
                        lane_color(target.string),
                        event.required,
                    );
                    commands.spawn((
                        Text2d::new(label),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Transform::default(),
                        Visibility::Hidden,
                        HighwayNoteLabel { target: entity, offset_y: 0.0 },
                        ChartEntity,
                    ));
                    let details = if event.required {
                        guidance
                    } else if guidance.is_empty() {
                        "OPTIONAL".to_string()
                    } else {
                        format!("OPTIONAL {guidance}")
                    };
                    if !details.is_empty() {
                        commands.spawn((
                            Text2d::new(details),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            Transform::default(),
                            Visibility::Hidden,
                            HighwayNoteLabel { target: entity, offset_y: 18.0 },
                            ChartEntity,
                        ));
                    }
                }
                RuntimeTarget::Percussion(target) => {
                    let trigger_note = midi_trigger_note(runtime_kit, &target.piece);
                    if trigger_note.is_none() {
                        diagnostics.push(format!(
                            "Percussion piece \"{}\" has no MIDI trigger in its bound kit",
                            target.piece
                        ));
                    }
                    let entity = commands
                        .spawn((
                            PercussionNoteTarget {
                                slot_index,
                                trigger_note,
                                start: event.start_seconds,
                                duration: event.duration_seconds,
                                required: event.required,
                                matched: false,
                                missed: false,
                            },
                            ChartTargetSource(event.source.clone()),
                            ChartEntity,
                        ))
                        .id();
                    let Some(highway) = highway else { continue };
                    let spans_lanes = target.lane_span.is_some();
                    let (x, width) =
                        highway::lane_target_geometry(highway, target.lane.unwrap_or(0), spans_lanes);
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
                    let label = if event.required {
                        label
                    } else {
                        format!("OPTIONAL\n{label}")
                    };
                    let world_x = highway.world_x(x);
                    let world_width = width * highway::CHART_WORLD_X_SCALE;
                    let shape = percussion_note_shape(target);
                    let mut target_entity = commands.entity(entity);
                    target_entity.insert((
                            Transform::from_xyz(
                                world_x,
                                0.0,
                                highway::target_z(event.start_seconds, 0.0),
                            ).with_scale(if shape == HighwayNoteShape::Cymbal {
                                Vec3::new(1.0, 0.18, 1.0)
                            } else {
                                Vec3::ONE
                            }),
                            Visibility::Inherited,
                            HighwayNote2d {
                                hit_line_y: highway.hit_y,
                                top_y: highway.top_y,
                            },
                            HighwayNote3d {
                                world_x,
                                hit_z: highway::CHART_WORLD_HIT_Z,
                                far_z: highway::CHART_WORLD_FAR_Z,
                            },
                        ));
                    highway::spawn_note_shape(
                        &mut target_entity,
                        meshes.as_deref_mut(),
                        materials.as_deref_mut(),
                        shape,
                        world_width,
                        color,
                        event.required,
                    );
                    commands.spawn((
                        Text2d::new(label),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Transform::default(),
                        Visibility::Hidden,
                        HighwayNoteLabel { target: entity, offset_y: 0.0 },
                        ChartEntity,
                    ));
                }
                RuntimeTarget::Voice(target) => {
                    let entity = commands
                        .spawn((
                            VocalNoteTarget {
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
                            ChartTargetSource(event.source.clone()),
                            ChartEntity,
                        ))
                        .id();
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
                    commands
                        .entity(entity)
                        .insert((
                            Text2d::new(label),
                            TextFont {
                                font_size: FontSize::Px(18.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.8, 1.0)),
                            Transform::from_xyz(0.0, vocal_y, 3.0),
                            VocalNote2d {
                                lane_y: vocal_y
                                    + ((target.midi as f32 - vocal_min) / vocal_range - 0.5) * 24.0,
                                hit_x: -width / 2.0 + 100.0,
                            },
                        ))
                        .with_children(|parent| {
                            parent.spawn((
                                Sprite::from_color(
                                    Color::srgb(0.4, 0.85, 0.8),
                                    Vec2::new(
                                        (event.duration_seconds * CHART_NOTE_SPEED).max(12.0),
                                        6.0,
                                    ),
                                ),
                                Transform::from_xyz(
                                    event.duration_seconds * CHART_NOTE_SPEED / 2.0,
                                    0.0,
                                    -1.0,
                                ),
                            ));
                        });
                }
            }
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
            Transform::from_xyz(0.0, -350.0, 6.0),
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

// \/ AI_CODE \/
/// Update the current 2D note positions and colors from gameplay target state. AI_CODE
pub(crate) fn chart_note_motion(
    time: Res<Time>,
    session: Res<ChartSession>,
    mut notes: Query<
        (
            &mut Transform,
            Option<&mut TextColor>,
            Option<&HighwayNote2d>,
            Option<&HighwayNote3d>,
            Option<&VocalNote2d>,
            Option<&ChartNoteTarget>,
            Option<&PercussionNoteTarget>,
            Option<&VocalNoteTarget>,
        ),
        Or<(With<HighwayNote2d>, With<VocalNote2d>)>,
    >,
) {
    let elapsed = time.elapsed_secs() - session.started_at;
    for (mut transform, color, highway, highway_3d, vocal_layout, string, drum, vocal) in &mut notes {
        if let (Some(_layout), Some(presentation)) = (highway, highway_3d) {
            let target = string
                .map(|note| (note.start, note.duration))
                .or_else(|| drum.map(|note| (note.start, note.duration)));
            if let Some((start, duration)) = target {
                let head_z = highway::target_z(start, elapsed);
                let sustain_depth = ((duration / highway::CHART_LOOKAHEAD_SECONDS)
                    * (presentation.hit_z - presentation.far_z).abs())
                    .max(highway::CHART_NOTE_DEPTH);
                transform.translation.x = presentation.world_x;
                transform.translation.y = 0.0;
                transform.translation.z = head_z - sustain_depth * 0.5;
                transform.scale.z = sustain_depth / highway::CHART_NOTE_DEPTH;
            }
        }
        if let (Some(layout), Some(note), Some(mut color)) = (vocal_layout, vocal, color) {
            transform.translation.x = layout.hit_x + (note.start - elapsed) * CHART_NOTE_SPEED;
            transform.translation.y = layout.lane_y;
            if note.missed {
                *color = TextColor(Color::srgb(1.0, 0.3, 0.3));
            } else if note.matched {
                *color = TextColor(Color::srgb(0.3, 1.0, 0.45));
            }
        }
    }
}
// /\ AI_CODE /\

/// Match inputs and update gameplay state without requiring render components. AI_CODE
pub(crate) fn chart_gameplay_system(
    mut commands: Commands,
    time: Res<Time>,
    session: Res<ChartSession>,
    stream: Res<InstrumentStream>,
    mut stats: ResMut<ChartStats>,
    mut feedback: ResMut<ChartFeedback>,
    mut next_state: ResMut<NextState<AppState>>,
    mut notes: Query<(Entity, &mut ChartNoteTarget)>,
    mut percussion_notes: Query<(Entity, &mut PercussionNoteTarget)>,
    mut vocal_notes: Query<(Entity, &mut VocalNoteTarget)>,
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
                    for (entity, note) in &mut notes {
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
                        if let Ok((_, mut note)) = notes.get_mut(entity) {
                            note.matched = true;
                            note.sustain_observed = duration;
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
                        .find(|(_, note)| {
                            note.slot_index == slot_index
                                && note.trigger_note == Some(midi_note)
                                && !note.matched
                                && (note.start - elapsed).abs() <= 0.25
                        })
                        .map(|(entity, _)| entity);
                    if let Some(entity) = best_match {
                        if let Ok((_, mut note)) = percussion_notes.get_mut(entity) {
                            note.matched = true;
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
                    for (entity, note) in &mut vocal_notes {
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
                        if let Ok((_, mut note)) = vocal_notes.get_mut(entity) {
                            note.matched = true;
                            note.sustain_observed = duration;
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
                    for (entity, mut note) in &mut notes {
                        if note.slot_index == slot_index
                            && note.slurred_from_previous
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.matched = true;
                            note.sustain_observed = duration;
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
                    for (_, mut note) in &mut notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && !note.released
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.sustain_observed = note.sustain_observed.max(duration);
                        }
                    }
                }
                InstrumentKind::Voice => {
                    let mut slur_hit = None;
                    for (entity, mut note) in &mut vocal_notes {
                        if note.slot_index == slot_index
                            && note.slurred_from_previous
                            && !note.matched
                            && (note.start - elapsed).abs() <= 0.25
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            note.matched = true;
                            note.sustain_observed = duration;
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
                    for (_, mut note) in &mut vocal_notes {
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
                    for (_, mut note) in &mut notes {
                        if note.slot_index == slot_index
                            && note.matched
                            && !note.released
                            && cents_error(pitch, note.pitch_hz).abs() <= 90.0
                        {
                            if note.required
                                && note.duration > 0.0
                                && duration.max(note.sustain_observed) >= note.duration * 0.7
                            {
                                stats.sustain_successful += 1;
                            }
                            note.released = true;
                        }
                    }
                }
                InstrumentKind::Voice => {
                    let mut ended = Vec::new();
                    for (entity, note) in &mut vocal_notes {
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
    for (_, mut note) in &mut notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
    }
    for (_, mut note) in &mut percussion_notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS DRUM".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
    }
    for (_, mut note) in &mut vocal_notes {
        if !note.matched && !note.missed && elapsed > note.start + 0.25 {
            note.missed = true;
            if note.required {
                feedback.message = "MISS VOCAL".into();
                feedback.until = time.elapsed_secs() + 0.75;
            }
        }
    }
    if elapsed > performance.duration_seconds + 1.0 {
        next_state.set(AppState::ChartReview);
    }
}

// \/ AI_CODE \/
/// Display the latest gameplay feedback independently of input matching. AI_CODE
pub(crate) fn chart_feedback_display(
    time: Res<Time>,
    feedback: Res<ChartFeedback>,
    mut feedback_text: Query<&mut Text2d, With<ChartFeedbackText>>,
) {
    if let Ok(mut text) = feedback_text.single_mut() {
        text.0 = if feedback.until >= time.elapsed_secs() {
            feedback.message.clone()
        } else {
            String::new()
        };
    }
}
// /\ AI_CODE /\

/// Keep future and expired targets out of neighboring highways and vocal strips. AI_CODE
pub(crate) fn chart_note_visibility(
    time: Res<Time>,
    session: Res<ChartSession>,
    mut visuals: Query<
        (
            &Transform,
            &mut Visibility,
            Option<&ChartNoteTarget>,
            Option<&PercussionNoteTarget>,
            Option<&VocalNoteTarget>,
            Option<&HighwayNote2d>,
            Option<&VocalNote2d>,
        ),
        Or<(
            With<ChartNoteTarget>,
            With<PercussionNoteTarget>,
            With<VocalNoteTarget>,
        )>,
    >,
) {
    let elapsed = time.elapsed_secs() - session.started_at;
    for (transform, mut visibility, string, drum, vocal, highway, vocal_layout) in &mut visuals {
        let target = string
            .map(|note| (note.start, note.duration))
            .or_else(|| drum.map(|note| (note.start, note.duration)));
        let visible = if let (Some((start, duration)), Some(_)) = (target, highway) {
            highway::note_visible(start, duration, elapsed)
        } else if let (Some(_), Some(layout)) = (vocal, vocal_layout) {
            transform.translation.x <= -layout.hit_x + 60.0
                && transform.translation.x >= layout.hit_x - 30.0
        } else {
            continue;
        };
        *visibility = if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

// \/ AI_CODE \/
/// Project each 3D note head into the HUD camera so its guidance follows the note. AI_CODE
pub(crate) fn chart_note_labels(
    time: Res<Time>,
    session: Res<ChartSession>,
    camera_3d: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    camera_2d: Query<(&Camera, &GlobalTransform), With<MenuCamera>>,
    notes: Query<
        (
            &HighwayNote3d,
            &Visibility,
            Option<&ChartNoteTarget>,
            Option<&PercussionNoteTarget>,
        ),
        Without<HighwayNoteLabel>,
    >,
    mut labels: Query<(&HighwayNoteLabel, &mut Transform, &mut Visibility)>,
) {
    let (Ok((camera_3d, transform_3d)), Ok((camera_2d, transform_2d))) =
        (camera_3d.single(), camera_2d.single())
    else {
        return;
    };
    let elapsed = time.elapsed_secs() - session.started_at;
    for (label, mut transform, mut visibility) in &mut labels {
        *visibility = Visibility::Hidden;
        let Ok((note, note_visibility, string, drum)) = notes.get(label.target) else {
            continue;
        };
        if *note_visibility == Visibility::Hidden {
            continue;
        }
        let Some(start) = string.map(|note| note.start).or_else(|| drum.map(|note| note.start))
        else {
            continue;
        };
        let head = Vec3::new(note.world_x, 0.1, highway::target_z(start, elapsed) - 0.4);
        if let Ok(screen) = camera_3d.world_to_viewport(transform_3d, head)
            && let Ok(position) = camera_2d.viewport_to_world_2d(transform_2d, screen)
        {
            transform.translation = (position + Vec2::Y * label.offset_y).extend(4.0);
            *visibility = Visibility::Inherited;
        }
    }
}
// /\ AI_CODE /\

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
    commands.remove_resource::<ChartViewport>();
}

// \/ AI_CODE \/
/// Restore the menu camera's original frame clearing and render order after gameplay. AI_CODE
pub(crate) fn restore_gameplay_menu_camera(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Camera, &GameplayMenuCameraSettings), With<MenuCamera>>,
) {
    for (entity, mut camera, settings) in &mut cameras {
        camera.order = settings.order;
        camera.clear_color = settings.clear_color;
        commands.entity(entity).remove::<GameplayMenuCameraSettings>();
    }
}
// /\ AI_CODE /\

// \/ AI_CODE \/ 
/// Update gameplay viewport state after a window resize without changing the song clock. AI_CODE
pub(crate) fn chart_viewport_resize(
    mut viewport: Option<ResMut<ChartViewport>>,
    windows: Query<&Window>,
    mut cameras: Query<(&Transform, &mut Projection), With<Camera3d>>,
) {
    if let (Some(viewport), Ok(window)) = (viewport.as_mut(), windows.single()) {
        viewport.width = window.width();
        viewport.height = window.height();
        if window.width() > 0.0 && window.height() > 0.0 {
            for (transform, mut projection) in &mut cameras {
                if let Projection::Perspective(perspective) = &mut *projection {
                    let hit = Vec3::new(0.0, 0.0, highway::CHART_WORLD_HIT_Z);
                    let depth = transform.forward().dot(hit - transform.translation);
                    if depth > 0.0 {
                        let aspect = window.width() / window.height();
                        perspective.fov = highway::framing_fov(viewport.highway_width, aspect, depth);
                    }
                }
            }
        }
    }
}
// /\ AI_CODE /\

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
    // \/ AI_CODE \/
    recording: Res<GameplayRecordingChoice>,
    stream: Res<InstrumentStream>,
    // /\ AI_CODE /\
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
        "OPEN BAND  //  SONG REVIEW\n\n{}\nTUNING SETUP: {tuning_setup}\n{runtime_status}\n\nCORRECT HITS  {:>3} / {:<3}\nSUSTAIN SUCCESS {:>5.1}%\nAVG ATTACK OFFSET {:>+6.1} ms\n{}\n\nEnter: songs     Esc: home",
        session.chart.title, stats.correct_hits, stats.total_notes, sustain_percent, average_offset, if recording.requested_for_session { recording_status_text(&stream.recording_status.get()) } else { String::new() },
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

// \/ AI_CODE \/
/// One stable lane in a chart gameplay highway.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct HighwayLane {
    pub(crate) index: usize,
    pub(crate) label: String,
    pub(crate) color: Color,
}

/// A presentation model built entirely from a compiled track binding.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) struct HighwayModel {
    pub(crate) track_index: usize,
    pub(crate) slot_index: usize,
    pub(crate) track_name: String,
    pub(crate) kind: InstrumentKind,
    pub(crate) lane_count: usize,
    pub(crate) lanes: Vec<HighwayLane>,
    pub(crate) center_x: f32,
    pub(crate) center_y: f32,
    pub(crate) hit_line_y: f32,
    pub(crate) lane_width: f32,
    pub(crate) top_y: f32,
}

impl HighwayModel {
    /// Return the horizontal position for a stable lane index.
    ///
    /// AI_CODE
    pub(crate) fn lane_x(&self, lane: usize) -> f32 {
        if self.lane_count <= 1 {
            return self.center_x;
        }
        let lane = lane.min(self.lane_count - 1) as f32;
        let left = self.center_x - (self.lane_count as f32 - 1.0) * self.lane_width * 0.5;
        left + lane * self.lane_width
    }
}

/// Build one active highway per bound, non-vocal runtime track.
///
/// AI_CODE
pub(crate) fn build_chart_highways(
    performance: &Performance,
    viewport_width: f32,
) -> Vec<HighwayModel> {
    let Some(report) = performance.binding_report.as_ref() else {
        return Vec::new();
    };

    let active_tracks = performance
        .tracks
        .iter()
        .filter(|track| track.kind != InstrumentKind::Voice && !track.events.is_empty())
        .filter_map(|track| {
            let binding = report
                .bindings
                .iter()
                .find(|binding| binding.track_index == track.track_index)?;
            Some((track, binding))
        })
        .collect::<Vec<_>>();

    if active_tracks.is_empty() {
        return Vec::new();
    }

    let parts = active_tracks
        .iter()
        .map(|(track, binding)| {
            let lanes = match track.kind {
                InstrumentKind::Strings => binding
                    .runtime_tuning
                    .as_ref()
                    .map_or(1, |tuning| tuning.strings.len()),
                InstrumentKind::Percussion => {
                    binding.runtime_kit.as_ref().map_or(1, |kit| kit.lanes)
                }
                InstrumentKind::Voice => 1,
            };
            (track.track_index, lanes)
        })
        .collect::<Vec<_>>();
    let geometry = highway::layout(&parts, viewport_width);

    active_tracks
        .into_iter()
        .zip(geometry)
        .map(|((track, binding), geometry)| {
            let lane_count = geometry.lanes;
            let lanes = match track.kind {
                InstrumentKind::Strings => (0..lane_count)
                    .map(|lane| {
                        let label = binding
                            .runtime_tuning
                            .as_ref()
                            .and_then(|tuning| tuning.strings.get(lane).cloned())
                            .unwrap_or_else(|| format!("S{}", lane + 1));
                        HighwayLane {
                            index: lane,
                            label,
                            color: lane_color(lane),
                        }
                    })
                    .collect(),
                InstrumentKind::Percussion => {
                    let labels = binding.runtime_kit.as_ref().map_or_else(Vec::new, |kit| {
                        (0..lane_count)
                            .map(|lane| {
                                kit.pieces
                                    .iter()
                                    .find(|piece| piece.lane == Some(lane))
                                    .map_or_else(
                                        || format!("LANE {}", lane + 1),
                                        |piece| piece.name.clone(),
                                    )
                            })
                            .collect()
                    });
                    (0..lane_count)
                        .map(|lane| HighwayLane {
                            index: lane,
                            label: labels
                                .get(lane)
                                .cloned()
                                .unwrap_or_else(|| format!("LANE {}", lane + 1)),
                            color: lane_color(lane).with_alpha(0.9),
                        })
                        .collect()
                }
                InstrumentKind::Voice => Vec::new(),
            };

            HighwayModel {
                track_index: track.track_index,
                slot_index: binding.slot_index,
                track_name: track.name.clone(),
                kind: track.kind,
                lane_count,
                lanes,
                center_x: geometry.center,
                center_y: (geometry.hit_y + geometry.top_y) / 2.0,
                hit_line_y: geometry.hit_y,
                lane_width: geometry.lane_width(),
                top_y: geometry.top_y,
            }
        })
        .collect()
}
// /\ AI_CODE /\
