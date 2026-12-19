pub(crate) const RECORDING_ENVIRONMENT_VARIABLE: &str = "BAND_HERO_RECORDING";

use crate::audio::{DetectorSnapshot, DiagnosticFrame, NoteData};
use crate::{
    AudioDetector, Instrument, InstrumentEvent, InstrumentKind, InstrumentSlot, Kit, LANES,
    NotePhase,
};

/// Runtime device configuration consumed by the input worker.
pub(crate) struct InputConfig {
    pub(crate) slots: Vec<InstrumentSlot>,
}
use bevy::prelude::*;
use cpal::Sample;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use midir::{Ignore, MidiInput};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

// \/ AI_CODE \/
mod take;
use take::{ActiveTake, CaptureTap, TakeSession};
pub(crate) use take::TakeRequest;
// /\ AI_CODE /\

// \/ AI_CODE \/
pub(crate) const DEBUG_KEYBOARD_DEVICE: &str = "open-band:debug-keyboard";
const DEBUG_SAMPLE_RATE: u32 = 44_100;
const DEBUG_FRAME_SAMPLES: usize = 441;

/// Keyboard note state shared between Bevy and the input worker.
///
/// Each byte contains a MIDI note plus one, or zero when that string is silent. AI_CODE
#[derive(Resource, Clone, Default)]
pub(crate) struct DebugKeyboardNotes(Arc<AtomicU64>);

/// Keys in fret order for each of the four standard bass strings. AI_CODE
const DEBUG_STRING_KEYS: [&[KeyCode]; 4] = [
    &[
        KeyCode::KeyZ,
        KeyCode::KeyX,
        KeyCode::KeyC,
        KeyCode::KeyV,
        KeyCode::KeyB,
        KeyCode::KeyN,
        KeyCode::KeyM,
        KeyCode::Comma,
        KeyCode::Period,
        KeyCode::Slash,
    ],
    &[
        KeyCode::KeyA,
        KeyCode::KeyS,
        KeyCode::KeyD,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::Semicolon,
        KeyCode::Quote,
    ],
    &[
        KeyCode::KeyQ,
        KeyCode::KeyW,
        KeyCode::KeyE,
        KeyCode::KeyR,
        KeyCode::KeyT,
        KeyCode::KeyY,
        KeyCode::KeyU,
        KeyCode::KeyI,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
        KeyCode::Backslash,
    ],
    &[
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
        KeyCode::Minus,
        KeyCode::Equal,
    ],
];

/// Publish the highest pressed fret on each string while a playable screen is active. AI_CODE
pub(crate) fn update_debug_keyboard(
    keyboard: Res<ButtonInput<KeyCode>>,
    state: Res<State<crate::AppState>>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    notes: Res<DebugKeyboardNotes>,
) {
    let active = windows.single().is_ok_and(|window| window.focused)
        && matches!(
            state.get(),
            crate::AppState::Gameplay
                | crate::AppState::ChartCountdown
                | crate::AppState::ChartGameplay
                | crate::AppState::Calibration
                | crate::AppState::Waterfall
        );
    notes.0.store(
        debug_keyboard_pressed_notes(&keyboard, active),
        Ordering::Release,
    );
}

/// Convert pressed physical keys to one MIDI pitch per string. AI_CODE
fn debug_keyboard_pressed_notes(keyboard: &ButtonInput<KeyCode>, active: bool) -> u64 {
    let mut packed = 0u64;
    if active {
        for (string, keys) in DEBUG_STRING_KEYS.iter().enumerate() {
            if let Some(fret) = keys.iter().rposition(|key| keyboard.pressed(*key)) {
                let midi = [28u8, 33, 38, 43][string] + fret as u8;
                packed |= u64::from(midi + 1) << (string * 8);
            }
        }
    }
    packed
}

/// Render one continuous block of synthetic tones from packed string notes. AI_CODE
fn debug_keyboard_samples(notes: u64, sample_index: u64) -> Vec<f32> {
    let frequencies = (0..4)
        .filter_map(|string| {
            let encoded = ((notes >> (string * 8)) & 0xff) as u8;
            (encoded > 0).then(|| NoteData::Midi(encoded - 1).pitch_note())
        })
        .collect::<Vec<_>>();
    (0..DEBUG_FRAME_SAMPLES)
        .map(|index| {
            let time = (sample_index + index as u64) as f64 / f64::from(DEBUG_SAMPLE_RATE);
            frequencies
                .iter()
                .map(|hz| (std::f64::consts::TAU * f64::from(*hz) * time).sin() as f32 * 0.2)
                .sum()
        })
        .collect()
}

#[test]
/// Keyboard rows map from EADG open notes to their last frets and clear outside play. AI_CODE
fn debug_keyboard_maps_strings_and_frets() {
    let mut keys = ButtonInput::<KeyCode>::default();
    for row in DEBUG_STRING_KEYS {
        keys.press(row[0]);
    }
    let notes = debug_keyboard_pressed_notes(&keys, true);
    for (string, midi) in [28u64, 33, 38, 43].into_iter().enumerate() {
        assert_eq!((notes >> (string * 8)) & 0xff, midi + 1);
        keys.press(*DEBUG_STRING_KEYS[string].last().unwrap());
    }
    let notes = debug_keyboard_pressed_notes(&keys, true);
    for (string, midi) in [37u64, 43, 50, 54].into_iter().enumerate() {
        assert_eq!((notes >> (string * 8)) & 0xff, midi + 1);
    }
    assert_eq!(debug_keyboard_pressed_notes(&keys, false), 0);
}

#[test]
/// Losing window focus clears held debug notes until the game regains focus. AI_CODE
fn debug_keyboard_releases_notes_when_window_loses_focus() {
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .insert_resource(State::new(crate::AppState::Calibration))
        .init_resource::<DebugKeyboardNotes>()
        .add_systems(Update, update_debug_keyboard);
    let window = app
        .world_mut()
        .spawn((Window::default(), bevy::window::PrimaryWindow))
        .id();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::KeyZ);
    app.update();
    assert_eq!(
        app.world()
            .resource::<DebugKeyboardNotes>()
            .0
            .load(Ordering::Acquire),
        29
    );
    app.world_mut()
        .entity_mut(window)
        .get_mut::<Window>()
        .unwrap()
        .focused = false;
    app.update();
    assert_eq!(
        app.world()
            .resource::<DebugKeyboardNotes>()
            .0
            .load(Ordering::Acquire),
        0
    );
}

#[test]
/// Synthesized E1 audio reaches the real detector and silence releases it. AI_CODE
fn debug_keyboard_audio_drives_detector() {
    let mut detector = AudioDetector::new(
        InstrumentKind::Strings,
        &[41.203, 55.0, 73.416, 97.999],
        crate::DetectorProfile::PerString,
        DEBUG_SAMPLE_RATE as f32,
    );
    let mut events = Vec::new();
    for block in 0..30 {
        events
            .extend(detector.detect(
                debug_keyboard_samples(29, block * DEBUG_FRAME_SAMPLES as u64).into_iter(),
            ));
    }
    assert!(
        events
            .iter()
            .any(|event| event.phase == NotePhase::Start && (event.pitch_hz - 41.2).abs() < 2.0)
    );
    for block in 30..60 {
        events.extend(
            detector
                .detect(debug_keyboard_samples(0, block * DEBUG_FRAME_SAMPLES as u64).into_iter()),
        );
    }
    assert!(events.iter().any(|event| event.phase == NotePhase::End));
}

#[test]
/// Short and held C#2 notes must not create an open-D alias or leave notes active. AI_CODE
fn debug_keyboard_fretted_note_has_balanced_events() {
    for noise_floor_enabled in [true, false] {
        for held_blocks in [25, 50] {
            let mut detector = AudioDetector::new(
                InstrumentKind::Strings,
                &[41.203, 55.0, 73.416, 97.999],
                crate::DetectorProfile::PerString,
                DEBUG_SAMPLE_RATE as f32,
            );
            detector.set_noise_floor_enabled(noise_floor_enabled);
            let mut keys = ButtonInput::<KeyCode>::default();
            keys.press(KeyCode::KeyG);
            let notes = debug_keyboard_pressed_notes(&keys, true);
            let mut events = Vec::new();
            for block in 0..held_blocks + 40 {
                events.extend(detector.detect(
                    debug_keyboard_samples(
                        if block < held_blocks { notes } else { 0 },
                        block * DEBUG_FRAME_SAMPLES as u64,
                    )
                    .into_iter(),
                ));
            }
            let starts = events
                .iter()
                .filter(|event| event.phase == NotePhase::Start)
                .map(|event| NoteData::Pitch(event.pitch_hz).midi_note())
                .collect::<Vec<_>>();
            let ends = events
                .iter()
                .filter(|event| event.phase == NotePhase::End)
                .map(|event| NoteData::Pitch(event.pitch_hz).midi_note())
                .collect::<Vec<_>>();
            assert_eq!(
                starts,
                vec![37],
                "hold={held_blocks}, floor={noise_floor_enabled}"
            );
            assert_eq!(ends, starts, "every started note must end after release");
        }
    }
}
// /\ AI_CODE /\

#[derive(Resource)]
/// Shared event channel and lifetime handles for the input worker.
///
/// AI_CODE
pub(crate) struct InstrumentStream {
    pub(crate) sender: Sender<InstrumentEvent>,
    pub(crate) events: Mutex<Receiver<InstrumentEvent>>,
    pub(crate) diagnostics: Mutex<Receiver<DiagnosticFrame>>,
    pub(crate) diagnostics_enabled: Arc<AtomicBool>,
    /// Shared flag read by the input worker; when false, detectors bypass
    /// adaptive noise-floor tracking. AI_CODE
    pub(crate) noise_floor_enabled: Arc<AtomicBool>,
    // \/ AI_CODE \/
    pub(crate) debug_keyboard: DebugKeyboardNotes,
    // /\ AI_CODE /\
    pub(crate) input_levels: InputLevels,
    pub(crate) monitor_mixer: MonitorMixer,
    pub(crate) recording_commands: Sender<RecordingCommand>,
    pub(crate) recording_status: RecordingStatusHandle,
    pub(crate) _thread: Option<thread::JoinHandle<()>>,
    pub(crate) stop_sender: Option<Sender<()>>,
    pub(crate) started: bool,
}

#[cfg(test)]
impl InstrumentStream {
    /// Builds a stream resource with no running worker for system tests. AI_CODE
    pub(crate) fn test_stub() -> Self {
        let (sender, receiver) = std::sync::mpsc::channel();
        let (_diagnostic_sender, diagnostic_receiver) = sync_channel(1);
        Self {
            sender,
            events: Mutex::new(receiver),
            diagnostics: Mutex::new(diagnostic_receiver),
            diagnostics_enabled: Arc::new(AtomicBool::new(false)),
            noise_floor_enabled: Arc::new(AtomicBool::new(true)),
            debug_keyboard: DebugKeyboardNotes::default(),
            input_levels: InputLevels::new(1),
            monitor_mixer: MonitorMixer::new(1),
            recording_commands: std::sync::mpsc::channel().0,
            recording_status: RecordingStatusHandle::new(),
            _thread: None,
            stop_sender: None,
            started: false,
        }
    }
}

/// Commands sent from the recorder screen to the input worker.
///
/// AI_CODE
pub(crate) enum RecordingCommand {    Start(Vec<usize>),
    Stop,
    // \/ AI_CODE \/
    StartTake(TakeRequest),
    StopTake(Instant),
    // /\ AI_CODE /\
}

/// Current recorder state displayed by the recorder screen.
///
/// AI_CODE
#[derive(Clone, Debug)]
pub(crate) enum RecordingStatus {
    Inactive(Option<String>),
    Starting,
    Active(String),
    Stopping(Option<String>),
    Error(String),
}

/// Thread-safe recorder status shared between UI and input worker.
///
/// AI_CODE
#[derive(Clone)]
pub(crate) struct RecordingStatusHandle(Arc<Mutex<RecordingStatus>>);

impl RecordingStatusHandle {
    /// AI_CODE
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(RecordingStatus::Inactive(None))))
    }

    /// AI_CODE
    pub(crate) fn get(&self) -> RecordingStatus {
        self.0
            .lock()
            .map(|status| status.clone())
            .unwrap_or_else(|_| RecordingStatus::Error("Recorder status unavailable".into()))
    }

    /// AI_CODE
    pub(crate) fn set(&self, status: RecordingStatus) {
        if let Ok(mut current) = self.0.lock() {
            *current = status;
        }
    }
}

/// Latest raw audio level and frame timestamp for each input slot.
///
/// AI_CODE
#[derive(Clone)]
pub(crate) struct InputLevels(Arc<Mutex<Vec<Option<InputLevelReading>>>>);

/// AI_CODE
struct InputLevelReading {
    rms: f32,
    detected_pitch_hz: Option<f32>,
    pitch_confidence: f32,
    noise_floor: f32,
    updated_at: Instant,
}

impl InputLevels {
    /// AI_CODE
    pub(crate) fn new(slot_count: usize) -> Self {
        let mut levels = Vec::new();
        levels.resize_with(slot_count, || None);
        Self(Arc::new(Mutex::new(levels)))
    }

    /// AI_CODE
    pub(crate) fn resize(&self, slot_count: usize) {
        if let Ok(mut levels) = self.0.lock() {
            levels.resize_with(slot_count, || None);
        }
    }

    /// AI_CODE
    pub(crate) fn latest(&self, slot: usize) -> Option<(f32, bool, Option<f32>, f32, f32)> {
        let levels = self.0.lock().ok()?;
        let reading = levels.get(slot)?.as_ref()?;
        Some((
            reading.rms,
            reading.updated_at.elapsed() < Duration::from_millis(500),
            reading.detected_pitch_hz,
            reading.pitch_confidence,
            reading.noise_floor,
        ))
    }

    /// AI_CODE
    fn update(
        &self,
        slot: usize,
        rms: f32,
        detected_pitch_hz: Option<f32>,
        pitch_confidence: f32,
        noise_floor: f32,
    ) {
        if let Ok(mut levels) = self.0.lock()
            && let Some(level) = levels.get_mut(slot)
        {
            *level = Some(InputLevelReading {
                rms,
                detected_pitch_hz,
                pitch_confidence,
                noise_floor,
                updated_at: Instant::now(),
            });
        }
    }
}

/// AI_CODE
pub(crate) struct AudioInput {
    // \/ AI_CODE \/
    source: AudioInputSource,
    // /\ AI_CODE /\
    pub(crate) detector: AudioDetector,
    pub(crate) instrument: Instrument,
    pub(crate) open_frequencies: Vec<f32>,
    pub(crate) sample_rate: u32,
    // \/ AI_CODE \/
    dropped_frames: Arc<AtomicU64>,
    stream_errors: Arc<AtomicU64>,
    capture_tap: CaptureTap,
    // /\ AI_CODE /\
}

// \/ AI_CODE \/
/// A callback's audio data and its arrival time on the host's monotonic clock. AI_CODE
struct AudioFrame {
    samples: Vec<f32>,
    callback_at: Instant,
}

/// Source of audio blocks processed by the instrument worker. AI_CODE
enum AudioInputSource {
    Device {
        _stream: cpal::Stream,
        frames: Receiver<AudioFrame>,
    },
    Keyboard {
        next_frame: Instant,
        sample_index: u64,
    },
}
// /\ AI_CODE /\
/// Shared bounded audio rings used to monitor live audio inputs.
///
/// AI_CODE
#[derive(Clone)]
pub(crate) struct MonitorMixer(Arc<Mutex<Vec<Arc<MonitorSource>>>>);

/// AI_CODE
struct MonitorSource {
    samples: Box<[AtomicU32]>,
    write_index: AtomicUsize,
    read_index: AtomicUsize,
    sample_rate: AtomicU32,
    phase_bits: AtomicU64,
}

const MONITOR_RING_CAPACITY: usize = 2048;

impl MonitorSource {
    /// AI_CODE
    fn new() -> Self {
        Self {
            samples: (0..MONITOR_RING_CAPACITY)
                .map(|_| AtomicU32::new(0.0f32.to_bits()))
                .collect(),
            write_index: AtomicUsize::new(0),
            read_index: AtomicUsize::new(0),
            sample_rate: AtomicU32::new(0),
            phase_bits: AtomicU64::new(0.0f64.to_bits()),
        }
    }

    /// Publish input samples without locking or waiting for the output callback.
    /// If the ring overruns, discard the oldest samples so monitoring stays live.
    ///
    /// AI_CODE
    fn push(&self, sample_rate: u32, samples: &[f32]) {
        let previous_rate = self.sample_rate.swap(sample_rate, Ordering::AcqRel);
        if previous_rate != 0 && previous_rate != sample_rate {
            self.read_index.store(0, Ordering::Release);
            self.write_index.store(0, Ordering::Release);
            self.phase_bits.store(0.0f64.to_bits(), Ordering::Release);
        }

        for sample in samples {
            let write = self.write_index.load(Ordering::Relaxed);
            let mut read = self.read_index.load(Ordering::Acquire);
            if write.wrapping_sub(read) >= MONITOR_RING_CAPACITY {
                let earliest = write + 1 - MONITOR_RING_CAPACITY;
                loop {
                    if read >= earliest {
                        break;
                    }
                    match self.read_index.compare_exchange_weak(
                        read,
                        earliest,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => break,
                        Err(current) => read = current,
                    }
                }
            }
            self.samples[write & (MONITOR_RING_CAPACITY - 1)]
                .store(sample.to_bits(), Ordering::Relaxed);
            self.write_index
                .store(write.wrapping_add(1), Ordering::Release);
        }
    }

    /// Read one linearly resampled sample from this source's lock-free ring.
    ///
    /// AI_CODE
    fn next_sample(&self, output_rate: u32) -> Option<f32> {
        let source_rate = self.sample_rate.load(Ordering::Acquire);
        if source_rate == 0 || output_rate == 0 {
            return None;
        }

        for _ in 0..2 {
            let read = self.read_index.load(Ordering::Acquire);
            let write = self.write_index.load(Ordering::Acquire);
            let available = write.wrapping_sub(read).min(MONITOR_RING_CAPACITY);
            if available == 0 {
                return None;
            }

            let first = f32::from_bits(
                self.samples[read & (MONITOR_RING_CAPACITY - 1)].load(Ordering::Relaxed),
            );
            let second = if available > 1 {
                f32::from_bits(
                    self.samples[(read + 1) & (MONITOR_RING_CAPACITY - 1)].load(Ordering::Relaxed),
                )
            } else {
                first
            };
            let phase = f64::from_bits(self.phase_bits.load(Ordering::Relaxed));
            let sample = first + (second - first) * phase as f32;
            let next_phase = phase + source_rate as f64 / output_rate as f64;
            let consumed = (next_phase.floor() as usize).min(available);
            if consumed > 0
                && self
                    .read_index
                    .compare_exchange(
                        read,
                        read.wrapping_add(consumed),
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    )
                    .is_err()
            {
                continue;
            }
            self.phase_bits
                .store((next_phase - consumed as f64).to_bits(), Ordering::Relaxed);
            return Some(sample);
        }
        None
    }
}

impl MonitorMixer {
    /// AI_CODE
    pub(crate) fn new(slot_count: usize) -> Self {
        Self(Arc::new(Mutex::new(
            (0..slot_count)
                .map(|_| Arc::new(MonitorSource::new()))
                .collect(),
        )))
    }

    /// AI_CODE
    pub(crate) fn resize(&self, slot_count: usize) {
        if let Ok(mut sources) = self.0.lock() {
            sources.resize_with(slot_count, || Arc::new(MonitorSource::new()));
        }
    }

    /// Get the input ring for one slot while opening its audio stream.
    ///
    /// AI_CODE
    fn source(&self, slot: usize) -> Option<Arc<MonitorSource>> {
        self.0.lock().ok()?.get(slot).cloned()
    }

    /// Snapshot output rings when opening the output stream.
    ///
    /// AI_CODE
    fn sources(&self) -> Vec<Arc<MonitorSource>> {
        self.0
            .lock()
            .map_or_else(|_| Vec::new(), |sources| sources.clone())
    }

    /// Mix currently available sources into interleaved output-rate samples.
    ///
    /// AI_CODE
    fn render<T>(
        sources: &[Arc<MonitorSource>],
        output: &mut [T],
        channels: usize,
        output_rate: u32,
    ) where
        T: cpal::Sample + cpal::SizedSample + cpal::FromSample<f32>,
    {
        let channels = channels.max(1);
        for frame in output.chunks_mut(channels) {
            let mut mixed = 0.0;
            let active_sources = sources
                .iter()
                .filter(|source| source.sample_rate.load(Ordering::Acquire) > 0)
                .count();
            for source in sources {
                if let Some(sample) = source.next_sample(output_rate) {
                    mixed += sample;
                }
            }
            let sample = if active_sources == 0 {
                0.0
            } else {
                (mixed / active_sources as f32).clamp(-1.0, 1.0)
            };
            for output_sample in frame {
                *output_sample = sample.to_sample::<T>();
            }
        }
    }
}

#[test]
fn monitor_mixer_averages_sources_and_outputs_stereo() {
    let mixer = MonitorMixer::new(2);
    mixer.source(0).unwrap().push(48_000, &[0.25; 4]);
    mixer.source(1).unwrap().push(48_000, &[0.75; 4]);
    let mut output = [0.0; 8];
    MonitorMixer::render(&mixer.sources(), &mut output, 2, 48_000);
    assert_eq!(output, [0.5; 8]);
}

#[test]
fn monitor_ring_drops_old_audio_on_overrun() {
    let source = MonitorSource::new();
    let mut samples = vec![0.25; MONITOR_RING_CAPACITY];
    samples[0] = 0.75;
    source.push(48_000, &samples);
    source.push(48_000, &[0.5]);
    let mixer = MonitorMixer(Arc::new(Mutex::new(vec![Arc::new(source)])));
    let mut output = [0.0; 1];
    MonitorMixer::render(&mixer.sources(), &mut output, 1, 48_000);
    assert_eq!(output[0], 0.25);
}

type WavRecorder = hound::WavWriter<BufWriter<File>>;

/// Open configured audio and MIDI inputs on a dedicated worker thread.
///
/// AI_CODE
pub(crate) fn spawn_instrument_thread(
    sender: Sender<InstrumentEvent>,
    diagnostic_sender: SyncSender<DiagnosticFrame>,
    diagnostics_enabled: Arc<AtomicBool>,
    noise_floor_enabled: Arc<AtomicBool>,
    // \/ AI_CODE \/
    debug_keyboard: DebugKeyboardNotes,
    // /\ AI_CODE /\
    config: InputConfig,
    input_levels: InputLevels,
    monitor_mixer: MonitorMixer,
    recording_commands: Receiver<RecordingCommand>,
    recording_status: RecordingStatusHandle,
    stop_receiver: Receiver<()>,
) -> thread::JoinHandle<()> {
    // Keep device ownership on a worker so real-time callbacks never block Bevy.
    thread::spawn(move || {
        if let Ok(path) = std::env::var(RECORDING_ENVIRONMENT_VARIABLE) {
            // \/ AI_CODE \/
            drop(recording_commands);
            // /\ AI_CODE /\
            let slot = config
                .slots
                .iter()
                .position(|slot| slot.kind == InstrumentKind::Strings)
                .map(|index| (index, config.slots[index].clone()))
                .unwrap_or((0, InstrumentSlot::default_for(InstrumentKind::Strings)));
            run_recording_input(
                &path,
                slot.0,
                &slot.1,
                sender,
                diagnostic_sender,
                diagnostics_enabled,
                noise_floor_enabled,
                stop_receiver,
            );
            return;
        }

        let host = cpal::default_host();
        let output_stream = open_monitor_output(&host, monitor_mixer.clone());
        let mut streams = Vec::new();
        let mut midi_connections = Vec::new();
        let mut recorder: Option<(WavRecorder, String, Vec<usize>)> = None;
        // \/ AI_CODE \/
        let mut gameplay_take: Option<TakeSession> = None;
        // /\ AI_CODE /\

        for (index, slot) in config.slots.iter().enumerate() {
            match slot.kind {
                InstrumentKind::Strings | InstrumentKind::Voice => {
                    // \/ AI_CODE \/
                    if slot.kind == InstrumentKind::Strings
                        && slot.device.as_deref() == Some(DEBUG_KEYBOARD_DEVICE)
                    {
                        let open_frequencies = slot.open_frequencies();
                        streams.push(AudioInput {
                            source: AudioInputSource::Keyboard {
                                next_frame: Instant::now(),
                                sample_index: 0,
                            },
                            detector: AudioDetector::new(
                                slot.kind,
                                &open_frequencies,
                                slot.detector,
                                DEBUG_SAMPLE_RATE as f32,
                            ),
                            instrument: Instrument {
                                slot: index,
                                kind: slot.kind,
                                strings: open_frequencies.len() as u8,
                            },
                            open_frequencies,
                            sample_rate: DEBUG_SAMPLE_RATE,
                            dropped_frames: Arc::new(AtomicU64::new(0)),
                            stream_errors: Arc::new(AtomicU64::new(0)),
                            capture_tap: CaptureTap::default(),
                        });
                        continue;
                    }
                    // /\ AI_CODE /\
                    match monitor_mixer
                        .source(index)
                        .ok_or_else(|| "monitor source is unavailable".to_string())
                        .and_then(|source| open_audio_input(&host, index, slot, source))
                    {
                        Ok(input) => streams.push(input),
                        Err(error) => {
                            eprintln!("slot {index} ({:?}) input unavailable: {error}", slot.kind)
                        }
                    }
                }
                InstrumentKind::Percussion => {
                    if let Some(connection) = open_midi_input(
                        sender.clone(),
                        index,
                        slot.kit_or_default(),
                        slot.device.as_deref(),
                    ) {
                        midi_connections.push(connection);
                    } else {
                        eprintln!("slot {index} (Percussion) MIDI input unavailable");
                    }
                }
            }
        }

        loop {
            while let Ok(command) = recording_commands.try_recv() {
                match command {
                    RecordingCommand::Start(armed_slots) => {
                        if recorder.is_none() && gameplay_take.is_none() {
                            let active_slots = armed_slots
                                .into_iter()
                                .filter(|slot| {
                                    streams.iter().any(|input| input.instrument.slot == *slot)
                                })
                                .collect::<Vec<_>>();
                            if active_slots.is_empty() {
                                recording_status.set(RecordingStatus::Error(
                                    "None of the armed audio inputs are active.".into(),
                                ));
                                continue;
                            }
                            match create_wav_recorder() {
                                Ok((writer, path)) => {
                                    recording_status.set(RecordingStatus::Active(path.clone()));
                                    recorder = Some((writer, path, active_slots));
                                }
                                Err(error) => {
                                    recording_status.set(RecordingStatus::Error(error));
                                }
                            }
                        }
                    }
                    RecordingCommand::Stop => {
                        if let Some((writer, path, _)) = recorder.take() {
                            match writer.finalize() {
                                Ok(()) => {
                                    recording_status.set(RecordingStatus::Inactive(Some(path)));
                                }
                                Err(error) => {
                                    recording_status.set(RecordingStatus::Error(error.to_string()));
                                }
                            }
                        }
                    }
                    // \/ AI_CODE \/
                    RecordingCommand::StartTake(request) => {
                        if recorder.is_some() || gameplay_take.is_some() {
                            recording_status.set(RecordingStatus::Error("Another recording is active.".into()));
                        } else {
                            match TakeSession::start(request, &streams, &config.slots, recording_status.clone()) {
                                Ok(take) => {
                                    gameplay_take = Some(take);
                                }
                                Err(error) => recording_status.set(RecordingStatus::Error(error)),
                            }
                        }
                    }
                    RecordingCommand::StopTake(at) => {
                        if let Some(take) = gameplay_take.as_ref() { take.stop(at); }
                    }
                    // /\ AI_CODE /\
                }
            }
            let mut stopping = false;
            let mut processed_frame = false;
            let mut recording_frames = Vec::new();
            let recording_active = recorder.is_some();
            for input in &mut streams {
                if stop_receiver.try_recv().is_ok() {
                    stopping = true;
                    break;
                }
                // \/ AI_CODE \/
                let frame = match &mut input.source {
                    AudioInputSource::Device { frames, .. } => frames.try_recv().ok(),
                    AudioInputSource::Keyboard {
                        next_frame,
                        sample_index,
                    } => {
                        let now = Instant::now();
                        if now >= *next_frame {
                            *next_frame = now + Duration::from_millis(10);
                            let frame = debug_keyboard_samples(
                                debug_keyboard.0.load(Ordering::Acquire),
                                *sample_index,
                            );
                            *sample_index += DEBUG_FRAME_SAMPLES as u64;
                            let frame = AudioFrame { samples: frame, callback_at: now };
                            input.capture_tap.publish(&frame);
                            Some(frame)
                        } else {
                            None
                        }
                    }
                };
                if let Some(frame) = frame {
                    // /\ AI_CODE /\
                    let frame = frame.samples;
                    processed_frame = true;
                    if stop_receiver.try_recv().is_ok() {
                        stopping = true;
                        break;
                    }
                    let rms = (frame.iter().map(|sample| sample * sample).sum::<f32>()
                        / frame.len().max(1) as f32)
                        .sqrt();
                    if recording_active {
                        if recorder
                            .as_ref()
                            .is_some_and(|(_, _, armed)| armed.contains(&input.instrument.slot))
                        {
                            recording_frames.push((
                                input.instrument.slot,
                                input.sample_rate,
                                frame,
                            ));
                        }
                    } else {
                        input
                            .detector
                            .set_noise_floor_enabled(noise_floor_enabled.load(Ordering::Acquire));
                        send_detected_events(
                            &mut input.detector,
                            frame.into_iter(),
                            input.instrument,
                            &sender,
                        );
                        if diagnostics_enabled.load(Ordering::Acquire) {
                            if let Some(frame) =
                                input.detector.diagnostic_frame(input.instrument.slot)
                            {
                                let _ = diagnostic_sender.try_send(frame);
                            }
                        }
                        let (detected_pitch_hz, pitch_confidence, noise_floor) =
                            match input.detector.diagnostics() {
                                Some(DetectorSnapshot::Mono(snapshot)) => (
                                    snapshot.yin_pitch_hz,
                                    snapshot.yin_confidence,
                                    snapshot.noise_floor,
                                ),
                                Some(DetectorSnapshot::Bass(snapshot)) => (
                                    snapshot.mono.yin_pitch_hz,
                                    snapshot.mono.yin_confidence,
                                    snapshot.mono.noise_floor,
                                ),
                                Some(DetectorSnapshot::Poly(snapshot)) => {
                                    (None, 0.0, snapshot.noise_floor)
                                }
                                None => (None, 0.0, 0.0),
                            };
                        input_levels.update(
                            input.instrument.slot,
                            rms,
                            detected_pitch_hz,
                            pitch_confidence,
                            noise_floor,
                        );
                    }
                }
                if stopping {
                    break;
                }
            }
            if let Some((writer, _, armed_slots)) = recorder.as_mut()
                && let Err(error) = write_mixed_frames(writer, &recording_frames, armed_slots)
            {
                let path = recorder.as_ref().map(|(_, path, _)| path.clone());
                recording_status.set(RecordingStatus::Error(format!(
                    "Could not write WAV file{}: {error}",
                    path.map_or_else(String::new, |path| format!(" {path}"))
                )));
                recorder = None;
            }
            // \/ AI_CODE \/
            if gameplay_take.as_ref().is_some_and(TakeSession::is_finished) {
                if let Some(take) = gameplay_take.take() {
                    take.join(false);
                }
            }
            // /\ AI_CODE /\
            if stopping {
                if let Some((writer, path, _)) = recorder.take() {
                    let _ = writer.finalize();
                    recording_status.set(RecordingStatus::Inactive(Some(path)));
                }
                break;
            }
            if !processed_frame
                && stop_receiver
                    .recv_timeout(Duration::from_millis(10))
                    .is_ok()
            {
                break;
            }
            if streams.is_empty() && midi_connections.is_empty() {
                eprintln!(
                    "No instrument inputs are active; choose available devices in the dialog."
                );
                break;
            }
        }
        // \/ AI_CODE \/
        if let Some(take) = gameplay_take.take() {
            take.join(true);
        }
        // /\ AI_CODE /\
        drop(output_stream);
    })
}

// \/ AI_CODE \/
/// Finalize a take and expose incomplete capture or I/O failures to the UI. AI_CODE
fn finish_gameplay_take(take: ActiveTake, interrupted: bool, status: &RecordingStatusHandle) {
    let path = take.path();
    match take.finish(interrupted) {
        Ok(false) => status.set(RecordingStatus::Inactive(Some(path))),
        Ok(true) => status.set(RecordingStatus::Error(format!("Incomplete gameplay take; see {path}/take.json"))),
        Err(error) => status.set(RecordingStatus::Error(format!("Could not finalize gameplay take {path}: {error}"))),
    }
}
// /\ AI_CODE /\

/// Open one CPAL input and attach the onset/pitch callback.
///
/// AI_CODE
fn open_audio_input(
    host: &cpal::Host,
    slot_index: usize,
    slot: &InstrumentSlot,
    monitor_source: Arc<MonitorSource>,
) -> Result<AudioInput, String> {
    let open_frequencies = slot.open_frequencies();
    let instrument = Instrument {
        slot: slot_index,
        kind: slot.kind,
        strings: open_frequencies.len() as u8,
    };
    let device = find_input_device(host, slot.device.as_deref())?;
    let supported = device
        .default_input_config()
        .map_err(|error| error.to_string())?;
    let config = supported.config();
    let channels = config.channels as usize;
    let dropped_frames = Arc::new(AtomicU64::new(0));
    let capture_tap = CaptureTap::default();
    let stream_errors = Arc::new(AtomicU64::new(0));
    let errors = stream_errors.clone();
    let error_callback = move |error| {
        errors.fetch_add(1, Ordering::Relaxed);
        eprintln!("audio input error: {error}");
    };
    let (frame_sender, frame_receiver) = sync_channel(256);

    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build_audio_stream::<f32>(
            &device,
            &config,
            channels,
            frame_sender.clone(),
            monitor_source.clone(),
            config.sample_rate,
            dropped_frames.clone(),
            capture_tap.clone(),
            error_callback,
        ),
        cpal::SampleFormat::I16 => build_audio_stream::<i16>(
            &device,
            &config,
            channels,
            frame_sender.clone(),
            monitor_source.clone(),
            config.sample_rate,
            dropped_frames.clone(),
            capture_tap.clone(),
            error_callback,
        ),
        cpal::SampleFormat::I32 => build_audio_stream::<i32>(
            &device,
            &config,
            channels,
            frame_sender.clone(),
            monitor_source.clone(),
            config.sample_rate,
            dropped_frames.clone(),
            capture_tap.clone(),
            error_callback,
        ),
        cpal::SampleFormat::U16 => build_audio_stream::<u16>(
            &device,
            &config,
            channels,
            frame_sender,
            monitor_source,
            config.sample_rate,
            dropped_frames.clone(),
            capture_tap.clone(),
            error_callback,
        ),
        format => return Err(format!("unsupported sample format {format:?}")),
    }
    .map_err(|error| error.to_string())?;

    stream.play().map_err(|error| error.to_string())?;
    println!(
        "Listening to slot {slot_index} ({:?}) on {device}",
        slot.kind
    );
    Ok(AudioInput {
        // \/ AI_CODE \/
        source: AudioInputSource::Device {
            _stream: stream,
            frames: frame_receiver,
        },
        // /\ AI_CODE /\
        detector: AudioDetector::new(
            slot.kind,
            &open_frequencies,
            slot.detector,
            config.sample_rate as f32,
        ),
        instrument,
        open_frequencies,
        sample_rate: config.sample_rate,
        dropped_frames,
        stream_errors,
        capture_tap,
    })
}

/// Open the default output device and render the live audio monitor mix.
///
/// AI_CODE
fn open_monitor_output(host: &cpal::Host, mixer: MonitorMixer) -> Option<cpal::Stream> {
    let device = host.default_output_device()?;
    let supported = match device.default_output_config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("audio monitor output unavailable: {error}");
            return None;
        }
    };
    let config = supported.config();
    let channels = config.channels as usize;
    let sample_rate = config.sample_rate;
    let sources = mixer.sources();
    let error_callback = |error| eprintln!("audio monitor output error: {error}");
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build_monitor_output_stream::<f32>(
            &device,
            config,
            channels,
            sample_rate,
            sources,
            error_callback,
        ),
        cpal::SampleFormat::I16 => build_monitor_output_stream::<i16>(
            &device,
            config,
            channels,
            sample_rate,
            sources,
            error_callback,
        ),
        cpal::SampleFormat::U16 => build_monitor_output_stream::<u16>(
            &device,
            config,
            channels,
            sample_rate,
            sources,
            error_callback,
        ),
        format => {
            eprintln!("audio monitor output unavailable: unsupported sample format {format:?}");
            return None;
        }
    };
    match stream {
        Ok(stream) => match stream.play() {
            Ok(()) => {
                println!("Audio input monitoring on {device}");
                Some(stream)
            }
            Err(error) => {
                eprintln!("audio monitor output unavailable: {error}");
                None
            }
        },
        Err(error) => {
            eprintln!("audio monitor output unavailable: {error}");
            None
        }
    }
}

/// Build one output callback that converts directly from the normalized monitor mix.
///
/// AI_CODE
fn build_monitor_output_stream<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    sample_rate: u32,
    sources: Vec<Arc<MonitorSource>>,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::Sample + cpal::SizedSample + cpal::FromSample<f32>,
{
    device.build_output_stream::<T, _, _>(
        config,
        move |data: &mut [T], _| MonitorMixer::render(&sources, data, channels, sample_rate),
        error_callback,
        None,
    )
}

/// Create a mono 16-bit WAV recorder under the local `recordings` directory.
///
/// AI_CODE
fn create_wav_recorder() -> Result<(WavRecorder, String), String> {
    fs::create_dir_all("recordings").map_err(|error| error.to_string())?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_millis();
    let path = PathBuf::from("recordings").join(format!("open-band-{timestamp}.wav"));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let writer = hound::WavWriter::create(&path, spec).map_err(|error| error.to_string())?;
    Ok((writer, path.to_string_lossy().into_owned()))
}

/// Resample and average the currently available armed input frames into the WAV mix.
///
/// AI_CODE
fn write_mixed_frames(
    writer: &mut WavRecorder,
    frames: &[(usize, u32, Vec<f32>)],
    armed_slots: &[usize],
) -> Result<(), hound::Error> {
    let frames = frames
        .iter()
        .filter(|(slot, _, _)| armed_slots.contains(slot))
        .collect::<Vec<_>>();
    if frames.is_empty() || armed_slots.is_empty() {
        return Ok(());
    }
    let resampled = frames
        .iter()
        .map(|(_, sample_rate, samples)| resample_mono(samples, *sample_rate, 44_100))
        .collect::<Vec<_>>();
    let output_len = resampled.iter().map(Vec::len).max().unwrap_or_default();
    for index in 0..output_len {
        let mixed = resampled
            .iter()
            .map(|samples| samples.get(index).copied().unwrap_or(0.0))
            .sum::<f32>()
            / armed_slots.len() as f32;
        writer.write_sample((mixed.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)?;
    }
    Ok(())
}

/// Linearly resample one mono frame to the recording's fixed sample rate.
///
/// AI_CODE
fn resample_mono(samples: &[f32], source_rate: u32, target_rate: u32) -> Vec<f32> {
    if samples.is_empty() || source_rate == 0 || target_rate == 0 {
        return Vec::new();
    }
    let output_len = (samples.len() as u64 * target_rate as u64 / source_rate as u64) as usize;
    (0..output_len)
        .map(|index| {
            let source_position = index as f32 * source_rate as f32 / target_rate as f32;
            let left = source_position.floor() as usize;
            let right = (left + 1).min(samples.len() - 1);
            let fraction = source_position - left as f32;
            samples[left] * (1.0 - fraction) + samples[right] * fraction
        })
        .collect()
}

#[test]
/// Writes a mono WAV containing only the armed, averaged audio sources.
/// AI_CODE
fn mixed_recording_wav_averages_armed_audio_frames() {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock should be after Unix epoch")
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "open-band-mix-test-{}-{timestamp}.wav",
        std::process::id()
    ));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).expect("create test WAV");
    write_mixed_frames(
        &mut writer,
        &[
            (0, 44_100, vec![0.4; 4]),
            (1, 44_100, vec![0.4; 4]),
            (2, 44_100, vec![0.9; 4]),
        ],
        &[0, 1],
    )
    .expect("write mixed samples");
    writer.finalize().expect("finalize test WAV");

    let mut reader = hound::WavReader::open(&path).expect("open test WAV");
    assert_eq!(reader.spec().channels, 1);
    assert_eq!(reader.spec().sample_rate, 44_100);
    let samples = reader
        .samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .expect("read test samples");
    assert_eq!(samples.len(), 4);
    assert!(samples.iter().all(|sample| (*sample - 13_107).abs() <= 1));
    fs::remove_file(path).expect("remove test WAV");
}

/// Build a typed CPAL callback that converts samples into normalized events.
///
/// AI_CODE
fn build_audio_stream<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    channels: usize,
    sender: SyncSender<AudioFrame>,
    monitor_source: Arc<MonitorSource>,
    sample_rate: u32,
    dropped_frames: Arc<AtomicU64>,
    capture_tap: CaptureTap,
    error_callback: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error>
where
    T: cpal::Sample + cpal::SizedSample,
    f32: cpal::FromSample<T>,
{
    device.build_input_stream(
        *config,
        move |data: &[T], _| {
            let callback_at = Instant::now();
            let mono = data
                .chunks(channels)
                .map(|frame| {
                    frame
                        .iter()
                        .map(|sample| sample.to_sample::<f32>())
                        .sum::<f32>()
                        / frame.len().max(1) as f32
                })
                .collect::<Vec<_>>();
            monitor_source.push(sample_rate, &mono);
            let frame = AudioFrame { samples: mono, callback_at };
            capture_tap.publish(&frame);
            enqueue_audio_frame(&sender, &dropped_frames, frame);
        },
        error_callback,
        None,
    )
}

// \/ AI_CODE \/
/// Enqueue without blocking the audio callback and count discarded blocks. AI_CODE
fn enqueue_audio_frame(sender: &SyncSender<AudioFrame>, dropped: &AtomicU64, frame: AudioFrame) {
    if sender.try_send(frame).is_err() {
        dropped.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
/// Queue overflow is visible instead of silently losing an audio block. AI_CODE
fn audio_queue_reports_dropped_frames() {
    let (sender, receiver) = sync_channel(1);
    let dropped = AtomicU64::new(0);
    enqueue_audio_frame(&sender, &dropped, AudioFrame { samples: vec![0.1], callback_at: Instant::now() });
    enqueue_audio_frame(&sender, &dropped, AudioFrame { samples: vec![0.2], callback_at: Instant::now() });
    assert_eq!(receiver.try_recv().unwrap().samples, vec![0.1]);
    assert_eq!(dropped.load(Ordering::Relaxed), 1);
}

#[test]
/// A gameplay take preserves synthetic audio while the worker still emits notes. AI_CODE
fn gameplay_take_records_while_detection_runs() {
    let (sender, events) = std::sync::mpsc::channel();
    let (diagnostic_sender, _diagnostics) = sync_channel(64);
    let (recording_commands, recording_receiver) = std::sync::mpsc::channel();
    let (stop_sender, stop_receiver) = std::sync::mpsc::channel();
    let status = RecordingStatusHandle::new();
    let keyboard = DebugKeyboardNotes::default();
    let mut slot = InstrumentSlot::default_for(InstrumentKind::Strings);
    slot.device = Some(DEBUG_KEYBOARD_DEVICE.into());
    let worker = spawn_instrument_thread(
        sender, diagnostic_sender, Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(true)),
        keyboard.clone(), InputConfig { slots: vec![slot] }, InputLevels::new(1), MonitorMixer::new(1),
        recording_receiver, status.clone(), stop_receiver,
    );
    let now = Instant::now();
    recording_commands.send(RecordingCommand::StartTake(TakeRequest {
        slots: vec![0], omitted_midi_slots: vec![], chart: serde_json::json!({"title":"worker test"}),
        bindings: serde_json::json!([{"track_index":0,"slot_index":0}]), requested_at: now,
        song_start: now + Duration::from_secs(1),
    })).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let path = loop {
        match status.get() {
            RecordingStatus::Active(path) => break path,
            RecordingStatus::Error(error) => panic!("start failed: {error}"),
            _ if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => panic!("timed out waiting for recording"),
        }
    };
    keyboard.0.store(34, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let event = events.recv_timeout(deadline.saturating_duration_since(Instant::now())).expect("detector event during recording");
        if event.phase == NotePhase::Start { break; }
    }
    recording_commands.send(RecordingCommand::StopTake(Instant::now())).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match status.get() {
            RecordingStatus::Inactive(Some(_)) => break,
            RecordingStatus::Error(error) => panic!("take failed: {error}"),
            _ if Instant::now() < deadline => thread::sleep(Duration::from_millis(10)),
            _ => panic!("timed out finalizing take"),
        }
    }
    stop_sender.send(()).unwrap();
    worker.join().unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(PathBuf::from(&path).join("take.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "complete");
    assert_eq!(manifest["tracks"][0]["source"], "synthetic_keyboard");
    assert!(manifest["tracks"][0]["frames"].as_array().unwrap().len() > 1);
    let mut wav = hound::WavReader::open(PathBuf::from(&path).join("slot-0.wav")).unwrap();
    assert!(wav.samples::<f32>().any(|sample| sample.unwrap().abs() > 0.1));
    fs::remove_dir_all(path).unwrap();
}
// /\ AI_CODE /\

/// Read a mono 24-bit WAV file and feed it through the same detector as live audio.
///
/// AI_CODE
fn run_recording_input(
    path: &str,
    slot_index: usize,
    slot: &InstrumentSlot,
    sender: Sender<InstrumentEvent>,
    diagnostic_sender: SyncSender<DiagnosticFrame>,
    diagnostics_enabled: Arc<AtomicBool>,
    noise_floor_enabled: Arc<AtomicBool>,
    stop_receiver: Receiver<()>,
) {
    let open_frequencies = slot.open_frequencies();
    let instrument = Instrument {
        slot: slot_index,
        kind: slot.kind,
        strings: open_frequencies.len() as u8,
    };
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let mut reader = hound::WavReader::open(path)?;
        let spec = reader.spec();
        let mut detector = AudioDetector::new(
            slot.kind,
            &open_frequencies,
            slot.detector,
            spec.sample_rate as f32,
        );
        for sample in reader.samples::<i32>() {
            if stop_receiver.try_recv().is_ok() {
                return Ok(());
            }
            detector.set_noise_floor_enabled(noise_floor_enabled.load(Ordering::Acquire));
            send_detected_events(
                &mut detector,
                std::iter::once(sample? as f32 / 8_388_608.0),
                instrument,
                &sender,
            );
            if diagnostics_enabled.load(Ordering::Acquire) {
                if let Some(frame) = detector.diagnostic_frame(slot_index) {
                    let _ = diagnostic_sender.try_send(frame);
                }
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        eprintln!("Could not play recording {path}: {error}");
    }
}

/// Convert detector output into the event shape consumed by gameplay and calibration.
///
/// AI_CODE
fn send_detected_events(
    detector: &mut AudioDetector,
    samples: impl Iterator<Item = f32>,
    instrument: Instrument,
    sender: &Sender<InstrumentEvent>,
) {
    for detected in detector.detect(samples) {
        let _ = sender.send(InstrumentEvent {
            instrument,
            strength: detected.strength,
            note: NoteData::Pitch(detected.pitch_hz),
            noise_floor: detected.noise_floor,
            phase: detected.phase,
            duration_secs: detected.duration_secs,
        });
    }
}

/// AI_CODE
fn find_input_device(host: &cpal::Host, requested: Option<&str>) -> Result<cpal::Device, String> {
    if let Some(requested) = requested {
        if let Ok(id) = cpal::DeviceId::from_str(requested) {
            if let Some(device) = host.device_by_id(&id) {
                return Ok(device);
            }
        }
    }
    let devices = host.input_devices().map_err(|error| error.to_string())?;
    for device in devices {
        let name = device.to_string();
        if requested.is_none_or(|wanted| name == wanted) {
            return Ok(device);
        }
    }
    Err(requested.map_or_else(
        || "no input device is available".into(),
        |name| format!("no input device matched {name}"),
    ))
}

/// AI_CODE
fn open_midi_input(
    sender: Sender<InstrumentEvent>,
    slot_index: usize,
    kit: Kit,
    requested: Option<&str>,
) -> Option<midir::MidiInputConnection<()>> {
    let mut input = MidiInput::new("open-band-percussion").ok()?;
    input.ignore(Ignore::None);
    let port = input
        .ports()
        .into_iter()
        .enumerate()
        .find(|(index, port)| {
            let name = input.port_name(port).unwrap_or_default();
            requested.is_none_or(|wanted| {
                wanted == format!("midi:{index}") || name == wanted || name.contains(wanted)
            })
        })?
        .1;
    let name = input.port_name(&port).unwrap_or_default();
    let instrument = Instrument {
        slot: slot_index,
        kind: InstrumentKind::Percussion,
        strings: 0,
    };
    let connection = input
        .connect(
            &port,
            "open-band-midi-input",
            move |_, message, _| {
                if message.len() >= 3 && message[0] & 0xf0 == 0x90 && message[2] > 0 {
                    let _ = sender.send(InstrumentEvent {
                        instrument,
                        strength: message[2] as f32 / 127.0,
                        note: NoteData::Midi(message[1]),
                        noise_floor: 0.0,
                        phase: NotePhase::Start,
                        duration_secs: 0.0,
                    });
                }
            },
            (),
        )
        .ok()?;
    println!("Listening to slot {slot_index} (Percussion) on {name}");
    Some(connection)
}

/// Resolves a raw MIDI note to a gameplay lane using the kit's configured pieces instead
/// of a hardcoded note table. A `lane_span` piece (e.g. kick) uses a dedicated lane past
/// the kit's regular lanes; an unrecognized note falls back to the same dedicated lane.
///
/// AI_CODE
fn percussion_lane_for_trigger(kit: &Kit, note: u8) -> usize {
    let trigger = format!("midi:{note}");
    let spanning_lane = kit.lanes.min(LANES - 1);
    kit.pieces
        .iter()
        .find(|piece| piece.trigger == trigger)
        .map_or(spanning_lane, |piece| {
            piece.lane.map_or(spanning_lane, |lane| lane.min(LANES - 1))
        })
}
