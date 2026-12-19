mod state;

pub(crate) use state::*;

use super::*;

fn system_setup_camera(mut commands: Commands) {
    commands.spawn((Camera2d, MenuCamera));
}

/// Build and run the Bevy application.
pub(crate) fn run() {
    // \/ AI_CODE \/
    // Load persisted choices before scanning devices so saved IDs can be preselected.
    let (sender, receiver) = mpsc::channel();
    let settings = load_settings();
    let startup_state = initial_app_state();
    let device_selection = scan_devices(&settings);
    let input_slot_count = device_selection.slots.len();
    let input_levels = InputLevels::new(input_slot_count);
    let monitor_mixer = MonitorMixer::new(input_slot_count);
    let (recording_commands, recording_receiver) = mpsc::channel();
    let recording_status = RecordingStatusHandle::new();
    let (stop_sender, stop_receiver) = mpsc::channel();
    let (diagnostic_sender, diagnostic_receiver) = std::sync::mpsc::sync_channel(64);
    let diagnostics_enabled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let noise_floor_enabled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    // \/ AI_CODE \/
    let debug_keyboard = DebugKeyboardNotes::default();
    // /\ AI_CODE /\
    let input_thread = spawn_instrument_thread(
        sender.clone(),
        diagnostic_sender,
        diagnostics_enabled.clone(),
        noise_floor_enabled.clone(),
        debug_keyboard.clone(),
        input_config_from_settings(&settings),
        input_levels.clone(),
        monitor_mixer.clone(),
        recording_receiver,
        recording_status.clone(),
        stop_receiver,
    );

    // Start the input worker before Home so Live Session works immediately after launch.
    App::new()
        // /\ AI_CODE /\
        .add_systems(Startup, system_setup_camera)
        // \/ AI_CODE \/
        .insert_resource(ClearColor(Color::srgb(0.025, 0.035, 0.06)))
        .insert_resource(device_selection)
        .insert_resource(settings)
        // \/ AI_CODE \/
        .insert_resource(InstrumentStream {
            sender,
            events: Mutex::new(receiver),
            diagnostics: Mutex::new(diagnostic_receiver),
            diagnostics_enabled,
            noise_floor_enabled,
            debug_keyboard: debug_keyboard.clone(),
            input_levels,
            monitor_mixer,
            recording_commands,
            recording_status,
            _thread: Some(input_thread),
            stop_sender: Some(stop_sender),
            started: true,
        })
        // /\ AI_CODE /\
        .init_resource::<MenuSelection>()
        // \/ AI_CODE \/
        .insert_resource(debug_keyboard)
        .add_systems(Update, update_debug_keyboard)
        // /\ AI_CODE /\
        .init_resource::<RecordingMenu>()
        // \/ AI_CODE \/
        .init_resource::<GameplayRecordingChoice>()
        // /\ AI_CODE /\
        .insert_resource(Calibration {
            selected: 0,
            level: 0.0,
            peak: 0.0,
            samples: 0,
            last_pitch_hz: None,
            detected_pitch_hz: None,
            pitch_confidence: 0.0,
            noise_floor: 0.0,
            input_active: false,
        })
        .init_resource::<Score>()
        .init_resource::<DebugInputData>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Open band".into(),
                resolution: (1280, 720).into(),
                ..default()
            }),
            ..default()
        }))
        // \/ AI_CODE \/
        // Must come after DefaultPlugins: NavigationPlugin adds a system to the
        // `StateTransition` schedule, and if that schedule exists before `StatesPlugin`
        // builds it, the Exit -> Transition -> Enter ordering is never configured.
        .add_plugins(NavigationPlugin::default())
        // /\ AI_CODE /\
        .insert_state(startup_state)
        .add_systems(OnEnter(AppState::Home), setup_home)
        .add_systems(Update, system_home_input.run_if(in_state(AppState::Home)))
        .add_systems(Update, home_display.run_if(in_state(AppState::Home)))
        .add_systems(OnExit(AppState::Home), cleanup_menu)
        .add_systems(OnEnter(AppState::Settings), setup_settings)
        .add_systems(
            Update,
            system_settings_input.run_if(in_state(AppState::Settings)),
        )
        .add_systems(
            Update,
            system_settings_display.run_if(in_state(AppState::Settings)),
        )
        .add_systems(OnExit(AppState::Settings), cleanup_menu)
        // \/ AI_CODE \/
        .add_systems(OnEnter(AppState::Recorder), setup_recording_screen)
        .add_systems(
            Update,
            recording_screen_input.run_if(in_state(AppState::Recorder)),
        )
        .add_systems(
            Update,
            recording_screen_display.run_if(in_state(AppState::Recorder)),
        )
        .add_systems(OnExit(AppState::Recorder), cleanup_recording_screen)
        // /\ AI_CODE /\
        .add_systems(OnEnter(AppState::DeviceSelection), setup_device_selection)
        .add_systems(
            Update,
            device_selection_input.run_if(in_state(AppState::DeviceSelection)),
        )
        .add_systems(
            Update,
            device_selection_display.run_if(in_state(AppState::DeviceSelection)),
        )
        .add_systems(OnExit(AppState::DeviceSelection), cleanup_device_selection)
        .add_systems(OnEnter(AppState::Calibration), setup_calibration)
        .add_systems(
            Update,
            calibration_input.run_if(in_state(AppState::Calibration)),
        )
        .add_systems(
            Update,
            calibration_display.run_if(in_state(AppState::Calibration)),
        )
        .add_systems(OnExit(AppState::Calibration), cleanup_calibration)
        .add_systems(
            OnEnter(AppState::LatencyCalibration),
            settings_latency_calibration,
        )
        .add_systems(
            Update,
            latency_calibration_input.run_if(in_state(AppState::LatencyCalibration)),
        )
        .add_systems(
            Update,
            latency_calibration_display.run_if(in_state(AppState::LatencyCalibration)),
        )
        .add_systems(
            OnExit(AppState::LatencyCalibration),
            cleanup_latency_calibration,
        )
        .add_systems(OnEnter(AppState::Songs), setup_song_menu)
        .add_systems(Update, song_menu_input.run_if(in_state(AppState::Songs)))
        .add_systems(Update, song_menu_display.run_if(in_state(AppState::Songs)))
        .add_systems(OnExit(AppState::Songs), cleanup_song_menu)
        .add_systems(OnEnter(AppState::ChartPlayerSetup), setup_chart_players)
        .add_systems(
            Update,
            chart_players_system.run_if(in_state(AppState::ChartPlayerSetup)),
        )
        .add_systems(OnExit(AppState::ChartPlayerSetup), cleanup_chart_entities)
        // \/ AI_CODE \/
        .add_systems(
            OnEnter(AppState::ChartTuningSetup),
            setup_chart_tuning_setup,
        )
        .add_systems(
            Update,
            chart_tuning_setup_input.run_if(in_state(AppState::ChartTuningSetup)),
        )
        .add_systems(
            Update,
            chart_tuning_setup_display.run_if(in_state(AppState::ChartTuningSetup)),
        )
        .add_systems(
            OnExit(AppState::ChartTuningSetup),
            cleanup_chart_tuning_setup,
        )
        // /\ AI_CODE /\
        .add_systems(OnEnter(AppState::ChartCountdown), (setup_chart_countdown, start_gameplay_take))
        .add_systems(
            OnEnter(AppState::ChartTuningCheck),
            setup_chart_tuning_check,
        )
        .add_systems(
            Update,
            chart_tuning_check_system.run_if(in_state(AppState::ChartTuningCheck)),
        )
        .add_systems(OnExit(AppState::ChartTuningCheck), cleanup_chart_entities)
        .add_systems(
            Update,
            chart_countdown_system.run_if(in_state(AppState::ChartCountdown)),
        )
        .add_systems(OnExit(AppState::ChartCountdown), cleanup_chart_entities)
        .add_systems(OnEnter(AppState::ChartGameplay), setup_chart_gameplay)
        .add_systems(
            Update,
            (
                chart_gameplay_system,
                chart_menu_input,
                chart_note_motion,
                chart_feedback_display,
                chart_viewport_resize,
            )
                .chain()
                .run_if(in_state(AppState::ChartGameplay)),
        )
        .add_systems(
            Update,
            chart_note_visibility
                .after(chart_gameplay_system)
                .after(chart_note_motion)
                .run_if(in_state(AppState::ChartGameplay)),
        )
        .add_systems(
            Update,
            chart_note_labels
                .after(chart_note_visibility)
                .run_if(in_state(AppState::ChartGameplay)),
        )
        .add_systems(
            OnExit(AppState::ChartGameplay),
            (cleanup_chart_entities, restore_gameplay_menu_camera, stop_gameplay_take),
        )
        // \/ AI_CODE \/
        .add_systems(OnEnter(AppState::ChartReview), stop_gameplay_take)
        // /\ AI_CODE /\
        .add_systems(OnEnter(AppState::ChartReview), setup_chart_review)
        .add_systems(
            Update,
            chart_review_input.run_if(in_state(AppState::ChartReview)),
        )
        .add_systems(
            Update,
            chart_review_display.run_if(in_state(AppState::ChartReview)),
        )
        .add_systems(OnExit(AppState::ChartReview), cleanup_chart_review)
        // \/ AI_CODE \/
        .add_systems(OnEnter(AppState::Waterfall), setup_waterfall)
        .add_systems(
            Update,
            (
                waterfall_input,
                receive_waterfall_data,
                paint_waterfall,
                waterfall_text_display,
            )
                .run_if(in_state(AppState::Waterfall)),
        )
        .add_systems(OnExit(AppState::Waterfall), cleanup_waterfall)
        // /\ AI_CODE \/
        .add_systems(OnEnter(AppState::Gameplay), setup_gameplay)
        .add_systems(
            Update,
            (
                receive_instrument_events,
                move_notes,
                hit_notes,
                gameplay_menu_input,
                debug_input,
            )
                .run_if(in_state(AppState::Gameplay)),
        )
        .add_systems(OnExit(AppState::Gameplay), cleanup_gameplay)
        .add_systems(OnEnter(AppState::Editor), setup_editor)
        .add_systems(
            Update,
            editor_browse_input
                .run_if(in_state(AppState::Editor))
                .run_if(not(resource_exists::<EditorDocument>)),
        )
        .add_systems(
            Update,
            editor_browse_display
                .run_if(in_state(AppState::Editor))
                // \/ AI_CODE \/
                .run_if(not(resource_exists::<EditorDocument>))
                .after(editor_tracks_input),
                // /\ AI_CODE /\
        )
        .add_systems(
            Update,
            editor_tracks_input
                .run_if(in_state(AppState::Editor))
                .run_if(resource_exists::<EditorDocument>),
        )
        .add_systems(
            Update,
            editor_tracks_display
                .run_if(in_state(AppState::Editor))
                .run_if(resource_exists::<EditorDocument>),
        )
        // \\/ AI_CODE \\
        .add_systems(
            Update,
            sheet_toolbar_display
                .run_if(in_state(AppState::Editor))
                .run_if(resource_exists::<EditorDocument>),
        )
        // \\/ AI_CODE \\
        .add_systems(
            Update,
            (tab_fret_dialog_system, tab_view_system)
                .run_if(in_state(AppState::Editor))
                .run_if(resource_exists::<EditorDocument>)
                .after(editor_playback_system),
        )
        .add_systems(
            Update,
            editor_playback_system
                .run_if(in_state(AppState::Editor))
                .after(editor_tracks_input),
        )
        // /\\ AI_CODE /\\
        // /\\ AI_CODE /\\
        .add_systems(
            Update,
            sheet_view_system
                .run_if(in_state(AppState::Editor))
                .run_if(resource_exists::<EditorDocument>)
                .after(editor_tracks_input),
        )
        .add_systems(
            PreUpdate,
            editor_history_checkpoint.run_if(in_state(AppState::Editor)),
        )
        .add_systems(
            PostUpdate,
            editor_history_checkpoint.run_if(in_state(AppState::Editor)),
        )
        .add_systems(OnExit(AppState::Editor), cleanup_editor)
        .run();
    // /\ AI_CODE /\
}
