// \/ AI_CODE \/
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::Ordering;

use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui_widgets::{Activate, Button};
use inlet::InletEvent;

use crate::*;

const WATERFALL_WIDTH: usize = LOG_PITCH_BIN_COUNT;
const WATERFALL_HEIGHT: usize = 220;

/// Spectrum magnitudes and their original color-scale reference. AI_CODE
pub(crate) struct WaterfallRow {
    bins: Vec<f32>,
    noise_floor: f32,
}

#[derive(Clone, Debug)]
/// One active pitched event shown in the Waterfall right panel.
///
/// AI_CODE
pub(crate) struct ActiveNote {
    pub(crate) pitch_hz: f32,
    pub(crate) started: f32,
    pub(crate) duration_secs: f32,
    pub(crate) strength: f32,
}

#[derive(Resource)]
/// Screen-owned history and latest diagnostic values for the Waterfall.
///
/// AI_CODE
pub(crate) struct WaterfallView {
    pub(crate) slot: usize,
    pub(crate) history: VecDeque<WaterfallRow>,
    pub(crate) last_snapshot: Option<DetectorSnapshot>,
    pub(crate) active_notes: HashMap<u8, ActiveNote>,
    pub(crate) event_log: VecDeque<String>,
    pub(crate) dirty: bool,
    pub(crate) noise_floor_enabled: bool,
}

impl Default for WaterfallView {
    fn default() -> Self {
        Self {
            slot: 0,
            history: VecDeque::with_capacity(WATERFALL_HEIGHT),
            last_snapshot: None,
            active_notes: HashMap::new(),
            event_log: VecDeque::with_capacity(12),
            dirty: true,
            noise_floor_enabled: true,
        }
    }
}

#[derive(Resource)]
/// GPU texture handle used by the Waterfall image node.
///
/// AI_CODE
pub(crate) struct WaterfallImage(pub(crate) Handle<Image>);

#[derive(Component)]
/// Marker shared by entities owned by the Waterfall screen.
///
/// AI_CODE
pub(crate) struct WaterfallEntity;

#[derive(Component)]
/// Left detector-internals text.
///
/// AI_CODE
pub(crate) struct WaterfallLeftText;

#[derive(Component)]
/// Right event and active-note text.
///
/// AI_CODE
pub(crate) struct WaterfallRightText;

#[derive(Component)]
/// Pitch-axis label text.
///
/// AI_CODE
pub(crate) struct WaterfallAxisText;

/// Noise-floor toggle owned by the Waterfall screen; controls the detectors'
/// adaptive noise floor and the display color scale together. AI_CODE
#[derive(Component)]
struct WaterfallNoiseFloorButton;

/// Label for the noise-floor button in its enabled state. AI_CODE
const NOISE_FLOOR_ON_LABEL: &str = "Noise floor: ON";
/// Label for the noise-floor button in its disabled state. AI_CODE
const NOISE_FLOOR_OFF_LABEL: &str = "Noise floor: OFF (detector + fixed scale)";

/// Toggle the detectors' adaptive noise floor and switch the display to a
/// fixed color scale while it is off. AI_CODE
fn toggle_waterfall_noise_floor(
    activate: On<Activate>,
    stream: Res<InstrumentStream>,
    mut view: ResMut<WaterfallView>,
    mut buttons: Query<&mut Text, With<WaterfallNoiseFloorButton>>,
) {
    let Ok(mut text) = buttons.get_mut(activate.entity) else {
        return;
    };
    view.noise_floor_enabled = !view.noise_floor_enabled;
    view.dirty = true;
    stream
        .noise_floor_enabled
        .store(view.noise_floor_enabled, Ordering::Release);
    **text = if view.noise_floor_enabled {
        NOISE_FLOOR_ON_LABEL
    } else {
        NOISE_FLOOR_OFF_LABEL
    }
    .into();
}

/// Add or update active-note state for one normalized instrument event.
///
/// AI_CODE
fn update_active_note(view: &mut WaterfallView, event: InstrumentEvent, elapsed_secs: f32) {
    let key = event.note.midi_note();
    match event.phase {
        NotePhase::Start => {
            view.active_notes.insert(
                key,
                ActiveNote {
                    pitch_hz: event.note.pitch_note(),
                    started: elapsed_secs,
                    duration_secs: event.duration_secs,
                    strength: event.strength,
                },
            );
            view.event_log.push_back(format!(
                "START  {}  {:.2}",
                note_name(key),
                event.note.pitch_note()
            ));
        }
        NotePhase::Sustain => {
            view.active_notes
                .entry(key)
                .and_modify(|note| {
                    note.pitch_hz = event.note.pitch_note();
                    note.duration_secs = event.duration_secs;
                    note.strength = event.strength;
                })
                .or_insert(ActiveNote {
                    pitch_hz: event.note.pitch_note(),
                    started: elapsed_secs - event.duration_secs,
                    duration_secs: event.duration_secs,
                    strength: event.strength,
                });
        }
        NotePhase::End => {
            view.active_notes.remove(&key);
            view.event_log.push_back(format!(
                "END    {}  {:.2}",
                note_name(key),
                event.note.pitch_note()
            ));
        }
    }
    while view.event_log.len() > 12 {
        view.event_log.pop_front();
    }
}

/// Returns a compact scientific-pitch name for a MIDI note.
///
/// AI_CODE
fn note_name(midi: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = (midi as i16 / 12) - 1;
    format!("{}{}", NAMES[(midi % 12) as usize], octave)
}

/// Spawns the Waterfall page and enables worker diagnostic publishing.
///
/// AI_CODE
pub(crate) fn setup_waterfall(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    selection: Res<DeviceSelection>,
    stream: Res<InstrumentStream>,
) {
    let mut view = WaterfallView::default();
    view.slot = view.slot.min(selection.slots.len().saturating_sub(1));
    // Reflect the worker's current noise-floor state when re-entering the screen. AI_CODE
    let noise_floor_enabled = stream.noise_floor_enabled.load(Ordering::Acquire);
    view.noise_floor_enabled = noise_floor_enabled;
    view.dirty = true;
    commands.insert_resource(view);

    stream.diagnostics_enabled.store(true, Ordering::Release);
    if let Ok(receiver) = stream.diagnostics.lock() {
        while receiver.try_recv().is_ok() {}
    }
    if let Ok(receiver) = stream.events.lock() {
        while receiver.try_recv().is_ok() {}
    }

    let width = WATERFALL_WIDTH as u32;
    let height = WATERFALL_HEIGHT as u32;
    let image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0_u8; WATERFALL_WIDTH * WATERFALL_HEIGHT * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    let handle = images.add(image);
    commands.insert_resource(WaterfallImage(handle.clone()));

    commands.spawn((
        Text::new("OPEN BAND  //  WATERFALL"),
        TextFont {
            font_size: FontSize::Px(28.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.95, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(22.0),
            left: Val::Px(34.0),
            ..default()
        },
        WaterfallEntity,
    ));

    commands
        .spawn((
            Button::default(),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(22.0),
                right: Val::Px(34.0),
                padding: UiRect::all(Val::Px(10.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.13, 0.18, 0.19)),
            Text::new(if noise_floor_enabled {
                NOISE_FLOOR_ON_LABEL
            } else {
                NOISE_FLOOR_OFF_LABEL
            }),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            TextColor(Color::srgb(0.9, 0.95, 1.0)),
            WaterfallNoiseFloorButton,
            WaterfallEntity,
        ))
        .observe(toggle_waterfall_noise_floor);

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(78.0),
                left: Val::Px(34.0),
                right: Val::Px(34.0),
                bottom: Val::Px(34.0),
                column_gap: Val::Px(14.0),
                ..default()
            },
            WaterfallEntity,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("DETECTOR"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.85, 0.95)),
                Node {
                    width: Val::Percent(21.0),
                    height: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.04, 0.07, 0.92)),
                WaterfallLeftText,
                WaterfallEntity,
            ));
            parent
                .spawn((
                    Node {
                        width: Val::Percent(54.0),
                        height: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    WaterfallEntity,
                ))
                .with_children(|center| {
                    center.spawn((
                        ImageNode::new(handle),
                        Node {
                            width: Val::Percent(100.0),
                            flex_grow: 1.0,
                            ..default()
                        },
                        WaterfallEntity,
                    ));
                    center.spawn((
                        Text::new("30 Hz  |  C  |  1400 Hz"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.55, 0.68, 0.78)),
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(32.0),
                            ..default()
                        },
                        WaterfallAxisText,
                        WaterfallEntity,
                    ));
                });
            parent.spawn((
                Text::new("NOTES"),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.85, 0.95)),
                Node {
                    width: Val::Percent(25.0),
                    height: Val::Percent(100.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.025, 0.04, 0.07, 0.92)),
                WaterfallRightText,
                WaterfallEntity,
            ));
        });
}

/// Cycles the selected input slot and returns to Settings.
///
/// AI_CODE
pub(crate) fn waterfall_input(
    mut nav_events: MessageReader<InletEvent<NavigationMessage>>,
    mut view: ResMut<WaterfallView>,
    selection: Res<DeviceSelection>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    for event in nav_events.read() {
        match event.kind {
            NavigationMessage::Left => {
                if !selection.slots.is_empty() {
                    view.slot = view
                        .slot
                        .checked_sub(1)
                        .unwrap_or(selection.slots.len() - 1);
                    view.history.clear();
                    view.last_snapshot = None;
                    view.active_notes.clear();
                    view.event_log.clear();
                    view.dirty = true;
                }
            }
            NavigationMessage::Right => {
                if !selection.slots.is_empty() {
                    view.slot = (view.slot + 1) % selection.slots.len();
                    view.history.clear();
                    view.last_snapshot = None;
                    view.active_notes.clear();
                    view.event_log.clear();
                    view.dirty = true;
                }
            }
            NavigationMessage::Back => next_state.set(AppState::Settings),
            _ => {}
        }
    }
}

/// Drains normalized events and bounded diagnostic frames.
///
/// AI_CODE
pub(crate) fn receive_waterfall_data(
    stream: Res<InstrumentStream>,
    mut view: ResMut<WaterfallView>,
    time: Res<Time>,
) {
    if let Ok(receiver) = stream.events.lock() {
        for event in receiver.try_iter() {
            if event.instrument.slot == view.slot {
                update_active_note(&mut view, event, time.elapsed_secs());
            }
        }
    }
    if let Ok(receiver) = stream.diagnostics.lock() {
        for frame in receiver.try_iter() {
            if frame.slot != view.slot {
                continue;
            }
            view.history.push_back(WaterfallRow {
                bins: frame.spectrum.bins,
                noise_floor: snapshot_noise_floor(&frame.snapshot),
            });
            while view.history.len() > WATERFALL_HEIGHT {
                view.history.pop_front();
            }
            view.last_snapshot = Some(frame.snapshot);
            view.dirty = true;
        }
    }
}

fn snapshot_noise_floor(snapshot: &DetectorSnapshot) -> f32 {
    match snapshot {
        DetectorSnapshot::Mono(snapshot) => snapshot.noise_floor,
        DetectorSnapshot::Poly(snapshot) => snapshot.noise_floor,
        DetectorSnapshot::Bass(snapshot) => snapshot.mono.noise_floor,
    }
}

fn waterfall_color(magnitude: f32, noise_floor: f32) -> [u8; 4] {
    if magnitude <= f32::EPSILON {
        return [4, 8, 18, 255];
    }
    let db = 20.0 * (magnitude / noise_floor.max(1e-6)).log10();
    let level = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let (red, green, blue) = if level < 0.45 {
        let t = level / 0.45;
        (8.0 + 40.0 * t, 18.0 + 145.0 * t, 55.0 + 160.0 * t)
    } else if level < 0.8 {
        let t = (level - 0.45) / 0.35;
        (48.0 + 207.0 * t, 163.0 + 92.0 * t, 215.0 * (1.0 - t))
    } else {
        let t = (level - 0.8) / 0.2;
        (255.0, 255.0, 215.0 + 40.0 * t)
    };
    [red as u8, green as u8, blue as u8, 255]
}

/// Paints the latest history rows into the CPU-backed Bevy image.
///
/// AI_CODE
pub(crate) fn paint_waterfall(
    mut images: ResMut<Assets<Image>>,
    image: Res<WaterfallImage>,
    mut view: ResMut<WaterfallView>,
) {
    if !view.dirty {
        return;
    }
    let Some(mut image_asset) = images.get_mut(&image.0) else {
        return;
    };
    let Some(data) = image_asset.data.as_mut() else {
        return;
    };
    for pixel in data.chunks_exact_mut(4) {
        pixel.copy_from_slice(&[4, 8, 18, 255]);
    }
    for (row_index, row) in view.history.iter().rev().take(WATERFALL_HEIGHT).enumerate() {
        let reference = if view.noise_floor_enabled {
            // Keep the displayed range within 60 dB of the row's strongest bin
            // so a loud note far above a near-zero noise floor does not clamp
            // the whole row (including spectral leakage) to white. AI_CODE
            let peak = row.bins.iter().copied().fold(0.0_f32, f32::max);
            row.noise_floor.max(peak / 1000.0)
        } else {
            1.0
        };
        for (column, magnitude) in row.bins.iter().enumerate().take(WATERFALL_WIDTH) {
            let color = waterfall_color(*magnitude, reference);
            let offset = (row_index * WATERFALL_WIDTH + column) * 4;
            if let Some(pixel) = data.get_mut(offset..offset + 4) {
                pixel.copy_from_slice(&color);
            }
        }
    }
    view.dirty = false;
}

fn snapshot_text(snapshot: Option<&DetectorSnapshot>) -> String {
    let Some(snapshot) = snapshot else {
        return "WAITING FOR AUDIO\n\nNo diagnostic frame received.\n".into();
    };
    match snapshot {
        DetectorSnapshot::Mono(snapshot) => format!(
            "MONO\n\nlevel     {:.4}\naverage   {:.4}\nnoise     {:.4}\nYIN Hz    {}\nconfidence {:.3}\npending   {}\ncount     {}\nactive    {}",
            snapshot.level,
            snapshot.average,
            snapshot.noise_floor,
            snapshot
                .yin_pitch_hz
                .map_or("--".into(), |pitch| format!("{pitch:.2}")),
            snapshot.yin_confidence,
            snapshot
                .pending_pitch_hz
                .map_or("--".into(), |pitch| format!("{pitch:.2}")),
            snapshot.pending_count,
            snapshot
                .active_pitch_hz
                .map_or("--".into(), |pitch| format!("{pitch:.2}")),
        ),
        DetectorSnapshot::Poly(snapshot) => {
            let peaks = snapshot
                .peaks
                .iter()
                .take(6)
                .map(|(hz, strength)| format!("{hz:7.2} Hz  {strength:.3}"))
                .collect::<Vec<_>>()
                .join("\n");
            let tracks = snapshot
                .tracks
                .iter()
                .take(6)
                .map(|(hz, strength, missed)| format!("{hz:7.2} Hz  {strength:.3}  miss {missed}"))
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "POLY\n\nlevel     {:.4}\nnoise     {:.4}\nthreshold {:.4}\n\nPEAKS\n{}\n\nTRACKS\n{}",
                snapshot.level,
                snapshot.noise_floor,
                snapshot.peak_threshold,
                if peaks.is_empty() {
                    "none".into()
                } else {
                    peaks
                },
                if tracks.is_empty() {
                    "none".into()
                } else {
                    tracks
                },
            )
        }
        DetectorSnapshot::Bass(snapshot) => {
            let strings = snapshot
                .per_string
                .iter()
                .enumerate()
                .map(|(lane, (target, energy, baseline, ratio))| {
                    format!("{lane}: {target:7.2}  E {energy:.4}  B {baseline:.4}  R {ratio:.2}")
                })
                .collect::<Vec<_>>()
                .join("\n");
            format!(
                "BASS\n\nlevel {:.4}\nnoise {:.4}\nYIN  {}\nCONF {:.3}\nactive lane  {}\npending lane {}\npending count {}\n\nSTRINGS\n{}",
                snapshot.level,
                snapshot.mono.noise_floor,
                snapshot
                    .mono
                    .yin_pitch_hz
                    .map_or("--".into(), |pitch| format!("{pitch:.2}")),
                snapshot.mono.yin_confidence,
                snapshot
                    .active_lane
                    .map_or("--".into(), |lane| lane.to_string()),
                snapshot
                    .pending_lane
                    .map_or("--".into(), |lane| lane.to_string()),
                snapshot.pending_count,
                if strings.is_empty() {
                    "none".into()
                } else {
                    strings
                },
            )
        }
    }
}

/// Updates detector, active-note, event-log, and pitch-axis text.
///
/// AI_CODE
pub(crate) fn waterfall_text_display(
    view: Res<WaterfallView>,
    selection: Res<DeviceSelection>,
    time: Res<Time>,
    // \/ AI_CODE \/
    mut text: ParamSet<(
        Query<&mut Text, With<WaterfallLeftText>>,
        Query<&mut Text, With<WaterfallRightText>>,
        Query<&mut Text, With<WaterfallAxisText>>,
    )>,
    // /\ AI_CODE /\
) {
    let mut left = text.p0();
    if let Ok(mut text) = left.single_mut() {
        let slot_label = selection
            .slots
            .get(view.slot)
            .map(|slot| slot.label())
            .unwrap_or_else(|| "NO INPUT".into());
        *text = Text::new(format!(
            "SLOT {}  {}\n\n{}",
            view.slot + 1,
            slot_label,
            snapshot_text(view.last_snapshot.as_ref()),
        ));
    }
    drop(left);

    let mut right = text.p1();
    if let Ok(mut text) = right.single_mut() {
        let mut active = view
            .active_notes
            .iter()
            .map(|(key, note)| {
                format!(
                    "{}  {:.2} Hz  {:.2}s  {:.1}s ago  x{:.2}",
                    note_name(*key),
                    note.pitch_hz,
                    note.duration_secs,
                    time.elapsed_secs().max(note.started) - note.started,
                    note.strength,
                )
            })
            .collect::<Vec<_>>();
        active.sort();
        let log = view
            .event_log
            .iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n");
        *text = Text::new(format!(
            "ACTIVE\n{}\n\nRECENT EVENTS\n{}\n\nLeft/Right: slot   Esc: settings",
            if active.is_empty() {
                "none".into()
            } else {
                active.join("\n")
            },
            if log.is_empty() { "none".into() } else { log },
        ));
    }
    drop(right);

    let mut axis = text.p2();
    if let Ok(mut text) = axis.single_mut() {
        let open_strings = selection
            .slots
            .get(view.slot)
            .map(|slot| {
                slot.open_frequencies()
                    .iter()
                    .enumerate()
                    .map(|(lane, hz)| {
                        format!(
                            "L{} {} {:.2}",
                            lane + 1,
                            note_name(NoteData::Pitch(*hz).midi_note()),
                            hz
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("  |  ")
            })
            .unwrap_or_else(|| "no open strings".into());
        *text = Text::new(format!(
            "30 Hz  |  C1  C2  C3  C4  C5  |  1400 Hz\nOPEN STRINGS: {open_strings}",
        ));
    }
}

/// Despawns Waterfall entities and stops diagnostic publication.
///
/// AI_CODE
pub(crate) fn cleanup_waterfall(
    mut commands: Commands,
    stream: Res<InstrumentStream>,
    entities: Query<Entity, With<WaterfallEntity>>,
) {
    stream.diagnostics_enabled.store(false, Ordering::Release);
    for entity in &entities {
        commands.entity(entity).despawn();
    }
    commands.remove_resource::<WaterfallView>();
    commands.remove_resource::<WaterfallImage>();
}

#[test]
/// A loud bin over a near-zero noise floor caps the row's display range at 60 dB
/// below the peak, so leakage bins stay dim instead of clamping to white. AI_CODE
fn waterfall_loud_row_does_not_white_out_leakage_bins() {
    let mut images = Assets::<Image>::default();
    let handle = images.add(Image::new(
        Extent3d {
            width: WATERFALL_WIDTH as u32,
            height: WATERFALL_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; WATERFALL_WIDTH * WATERFALL_HEIGHT * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    ));
    let mut view = WaterfallView::default();
    let mut bins = vec![1e-5; WATERFALL_WIDTH];
    bins[3] = 0.5;
    view.history.push_back(WaterfallRow {
        bins,
        noise_floor: 1e-6,
    });
    let mut app = App::new();
    app.insert_resource(images)
        .insert_resource(WaterfallImage(handle.clone()))
        .insert_resource(view)
        .add_systems(Update, paint_waterfall);
    app.update();
    let images = app.world().resource::<Assets<Image>>();
    let pixels = images.get(&handle).unwrap().data.as_ref().unwrap();
    // Reference is capped at peak / 1000 (60 dB below the strongest bin).
    let reference = 0.5 / 1000.0;
    let white = waterfall_color(0.5, reference);
    assert_eq!(&pixels[3 * 4..3 * 4 + 4], white);
    assert_eq!(&pixels[..4], waterfall_color(1e-5, reference));
    assert_ne!(&pixels[..4], white);
}

#[test]
/// History retains its scale; toggling also works with editor buttons but no editor document. AI_CODE
fn waterfall_history_preserves_original_color_scale() {
    let mut images = Assets::<Image>::default();
    let handle = images.add(Image::new(
        Extent3d {
            width: WATERFALL_WIDTH as u32,
            height: WATERFALL_HEIGHT as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; WATERFALL_WIDTH * WATERFALL_HEIGHT * 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    ));
    let mut view = WaterfallView::default();
    view.history.push_back(WaterfallRow {
        bins: vec![0.001; WATERFALL_WIDTH],
        noise_floor: 0.01,
    });
    let mut app = App::new();
    app.insert_resource(images)
        .insert_resource(WaterfallImage(handle.clone()))
        .insert_resource(view)
        .insert_resource(InstrumentStream::test_stub())
        .add_systems(Startup, setup_editor)
        .add_systems(Update, paint_waterfall);
    app.update();
    let original = app
        .world()
        .resource::<Assets<Image>>()
        .get(&handle)
        .unwrap()
        .data
        .as_ref()
        .unwrap()[..4]
        .to_vec();
    {
        let mut view = app.world_mut().resource_mut::<WaterfallView>();
        view.history.push_back(WaterfallRow {
            bins: vec![0.001; WATERFALL_WIDTH],
            noise_floor: 0.1,
        });
        view.last_snapshot = Some(DetectorSnapshot::Poly(PolySnapshot {
            level: 0.001,
            noise_floor: 0.1,
            peak_threshold: 0.1,
            peaks: vec![],
            tracks: vec![],
        }));
        view.dirty = true;
    }
    app.update();
    let images = app.world().resource::<Assets<Image>>();
    let pixels = images.get(&handle).unwrap().data.as_ref().unwrap();
    assert_eq!(
        &pixels[WATERFALL_WIDTH * 4..WATERFALL_WIDTH * 4 + 4],
        original
    );
    assert_ne!(&pixels[..4], original);

    let button = app
        .world_mut()
        .spawn((Text::new(NOISE_FLOOR_ON_LABEL), WaterfallNoiseFloorButton))
        .observe(toggle_waterfall_noise_floor)
        .id();
    app.world_mut().trigger(Activate { entity: button });
    assert!(!app.world().resource::<WaterfallView>().noise_floor_enabled);
    // The toggle must also disable the detectors' shared noise-floor flag. AI_CODE
    assert!(
        !app.world()
            .resource::<InstrumentStream>()
            .noise_floor_enabled
            .load(Ordering::Acquire)
    );
    assert_eq!(
        app.world().entity(button).get::<Text>().unwrap().0,
        NOISE_FLOOR_OFF_LABEL
    );
    app.update();
    {
        let images = app.world().resource::<Assets<Image>>();
        let pixels = images.get(&handle).unwrap().data.as_ref().unwrap();
        let fixed_color = waterfall_color(0.001, 1.0);
        assert_eq!(&pixels[..4], fixed_color);
        assert_eq!(
            &pixels[WATERFALL_WIDTH * 4..WATERFALL_WIDTH * 4 + 4],
            fixed_color
        );
        assert_ne!(fixed_color.as_slice(), original);
    }
    app.world_mut().trigger(Activate { entity: button });
    app.update();
    let images = app.world().resource::<Assets<Image>>();
    let pixels = images.get(&handle).unwrap().data.as_ref().unwrap();
    assert_eq!(
        &pixels[WATERFALL_WIDTH * 4..WATERFALL_WIDTH * 4 + 4],
        original
    );
    assert_ne!(&pixels[..4], original);
    assert!(app.world().resource::<WaterfallView>().noise_floor_enabled);
    assert!(
        app.world()
            .resource::<InstrumentStream>()
            .noise_floor_enabled
            .load(Ordering::Acquire)
    );
}

#[test]
/// Start, sustain, and end events produce and release active-note bookkeeping.
/// AI_CODE
fn waterfall_active_note_start_sustain_end() {
    let instrument = Instrument {
        slot: 0,
        kind: InstrumentKind::Strings,
        strings: 4,
    };
    let mut view = WaterfallView::default();
    update_active_note(
        &mut view,
        InstrumentEvent {
            instrument,
            strength: 0.8,
            note: NoteData::Pitch(55.0),
            noise_floor: 0.01,
            phase: NotePhase::Start,
            duration_secs: 0.0,
        },
        1.0,
    );
    assert!(view.active_notes.contains_key(&33));
    update_active_note(
        &mut view,
        InstrumentEvent {
            instrument,
            strength: 0.7,
            note: NoteData::Pitch(55.0),
            noise_floor: 0.01,
            phase: NotePhase::Sustain,
            duration_secs: 0.25,
        },
        1.25,
    );
    assert_eq!(
        view.active_notes.get(&33).map(|note| note.duration_secs),
        Some(0.25)
    );
    update_active_note(
        &mut view,
        InstrumentEvent {
            instrument,
            strength: 0.0,
            note: NoteData::Pitch(55.0),
            noise_floor: 0.01,
            phase: NotePhase::End,
            duration_secs: 0.5,
        },
        1.5,
    );
    assert!(view.active_notes.is_empty());
}
// /\ AI_CODE /\
