use serde::Serialize;
use serde_json::Value;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{
    AudioFrame, AudioInput, AudioInputSource, InstrumentSlot, RecordingStatusHandle,
    finish_gameplay_take,
};

/// Nonblocking per-input recording route, independent of detector processing. AI_CODE
#[derive(Clone, Default)]
pub(super) struct CaptureTap {
    route: Arc<Mutex<Option<(usize, SyncSender<(usize, AudioFrame)>)>>>,
    enabled: Arc<AtomicBool>,
    dropped: Arc<AtomicU64>,
}

impl CaptureTap {
    /// Forward a block to the bounded recording queue without blocking the callback. AI_CODE
    pub(super) fn publish(&self, frame: &AudioFrame) {
        if !self.enabled.load(Ordering::Acquire) {
            return;
        }
        match self.route.try_lock() {
            Ok(route) => {
                if let Some((slot, sender)) = route.as_ref() {
                    let copy = AudioFrame {
                        samples: frame.samples.clone(),
                        callback_at: frame.callback_at,
                    };
                    if sender.try_send((*slot, copy)).is_err() {
                        self.dropped.fetch_add(1, Ordering::Relaxed);
                    }
                } else if self.enabled.load(Ordering::Acquire) {
                    self.dropped.fetch_add(1, Ordering::Relaxed);
                }
            }
            Err(_) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    /// Attach the queue before marking this input active for recording. AI_CODE
    fn attach(&self, slot: usize, sender: SyncSender<(usize, AudioFrame)>) -> Result<(), String> {
        let mut route = self
            .route
            .lock()
            .map_err(|_| "Recording route unavailable".to_string())?;
        *route = Some((slot, sender));
        self.enabled.store(true, Ordering::Release);
        Ok(())
    }

    /// Disable forwarding before removing the route. AI_CODE
    fn detach(&self) {
        self.enabled.store(false, Ordering::Release);
        if let Ok(mut route) = self.route.lock() {
            *route = None;
        }
    }
}

/// Control handle for the writer thread. AI_CODE
pub(super) struct TakeSession {
    control: mpsc::Sender<Option<Instant>>,
    thread: JoinHandle<()>,
}

impl TakeSession {
    /// Start capture before any detector work can consume the input queue. AI_CODE
    pub(super) fn start(
        request: TakeRequest,
        streams: &[AudioInput],
        slots: &[InstrumentSlot],
        status: RecordingStatusHandle,
    ) -> Result<Self, String> {
        let take = ActiveTake::start(request, streams, slots)?;
        let (sender, receiver) = mpsc::sync_channel(4096);
        let (control, controls) = mpsc::channel();
        let mut taps: Vec<CaptureTap> = Vec::new();
        for input in &take.inputs {
            if let Err(error) = input.tap.attach(input.slot, sender.clone()) {
                for tap in &taps {
                    tap.detach();
                }
                return Err(error);
            }
            taps.push(input.tap.clone());
        }
        drop(sender);
        status.set(super::RecordingStatus::Active(take.path()));
        let thread = thread::spawn(move || {
            let mut take = take;
            let mut interrupted = false;
            loop {
                while let Ok(command) = controls.try_recv() {
                    match command {
                        Some(at) => take.stop(at),
                        None => {
                            interrupted = true;
                            break;
                        }
                    }
                }
                if interrupted || take.ready_to_finish() {
                    break;
                }
                match receiver.recv_timeout(Duration::from_millis(10)) {
                    Ok((slot, frame)) => {
                        if let Err(error) = take.observe(slot, &frame) {
                            for tap in &taps {
                                tap.detach();
                            }
                            status.set(super::RecordingStatus::Error(format!(
                                "Gameplay take write failed: {error}"
                            )));
                            return;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        interrupted = true;
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            }
            for tap in &taps {
                tap.detach();
            }
            finish_gameplay_take(take, interrupted, &status);
        });
        Ok(Self { control, thread })
    }

    /// Request a stop at the song's monotonic clock boundary. AI_CODE
    pub(super) fn stop(&self, at: Instant) {
        let _ = self.control.send(Some(at));
    }

    /// Determine whether the writer has already finalized. AI_CODE
    pub(super) fn is_finished(&self) -> bool {
        self.thread.is_finished()
    }

    /// Stop and join the writer when the input worker shuts down. AI_CODE
    pub(super) fn join(self, interrupt: bool) {
        if interrupt {
            let _ = self.control.send(None);
        }
        let _ = self.thread.join();
    }
}

/// A pre-play request carrying the selected inputs and approximate song clock anchor. AI_CODE
pub(crate) struct TakeRequest {
    pub slots: Vec<usize>,
    pub omitted_midi_slots: Vec<usize>,
    pub chart: Value,
    pub bindings: Value,
    pub requested_at: Instant,
    pub song_start: Instant,
}

/// Tracks callback boundaries and loss counters for one selected input. AI_CODE
struct ActiveInput {
    slot: usize,
    tap: CaptureTap,
    dropped: Arc<AtomicU64>,
    errors: Arc<AtomicU64>,
    initial_dropped: u64,
    initial_errors: u64,
    passed_stop: bool,
}

/// A gameplay take that captures audio while the worker continues detection. AI_CODE
pub(super) struct ActiveTake {
    writer: TakeWriter,
    path: String,
    inputs: Vec<ActiveInput>,
    requested_at: Instant,
    song_start: Instant,
    stop_at: Option<Instant>,
    stop_received_at: Option<Instant>,
}

impl ActiveTake {
    /// Validate every requested slot before creating an isolated take. AI_CODE
    pub(super) fn start(
        request: TakeRequest,
        streams: &[AudioInput],
        slots: &[InstrumentSlot],
    ) -> Result<Self, String> {
        let mut inputs = Vec::new();
        let mut descriptions = Vec::new();
        for slot in &request.slots {
            let input = streams
                .iter()
                .find(|input| input.instrument.slot == *slot)
                .ok_or_else(|| {
                    format!(
                        "Input {} is not active; gameplay take not started",
                        slot + 1
                    )
                })?;
            let configuration = slots
                .get(*slot)
                .ok_or_else(|| format!("Input {} has no configuration", slot + 1))?;
            descriptions.push(TakeInput {
                slot: *slot,
                sample_rate: input.sample_rate,
                source: match input.source {
                    AudioInputSource::Device { .. } => "audio_device",
                    AudioInputSource::Keyboard { .. } => "synthetic_keyboard",
                },
                configuration: serde_json::to_value(configuration)
                    .map_err(|error| error.to_string())?,
            });
            inputs.push(ActiveInput {
                slot: *slot,
                tap: input.capture_tap.clone(),
                dropped: input.capture_tap.dropped.clone(),
                errors: input.stream_errors.clone(),
                initial_dropped: input.capture_tap.dropped.load(Ordering::Acquire),
                initial_errors: input.stream_errors.load(Ordering::Acquire),
                passed_stop: false,
            });
        }
        fs::create_dir_all("recordings/takes").map_err(|error| error.to_string())?;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos();
        let directory = PathBuf::from("recordings/takes")
            .join(format!("take-{timestamp}-{}", std::process::id()));
        let writer = TakeWriter::create(
            &directory,
            request.chart,
            request.bindings,
            descriptions,
            request.omitted_midi_slots,
        )?;
        Ok(Self {
            writer,
            path: directory.to_string_lossy().into_owned(),
            inputs,
            requested_at: request.requested_at,
            song_start: request.song_start,
            stop_at: None,
            stop_received_at: None,
        })
    }

    /// Return the local directory containing the take. AI_CODE
    pub(super) fn path(&self) -> String {
        self.path.clone()
    }

    /// Mark the desired end time; wait for every input to pass it. AI_CODE
    pub(super) fn stop(&mut self, at: Instant) {
        if self.stop_at.is_none() {
            self.stop_at = Some(at);
            self.stop_received_at = Some(Instant::now());
        }
    }

    /// Write pre-stop frames and observe post-stop callback watermarks. AI_CODE
    pub(super) fn observe(&mut self, slot: usize, frame: &AudioFrame) -> Result<(), String> {
        let Some(input) = self.inputs.iter_mut().find(|input| input.slot == slot) else {
            return Ok(());
        };
        if self.stop_at.is_some_and(|stop| frame.callback_at >= stop) {
            input.passed_stop = true;
        } else if frame.callback_at >= self.requested_at {
            let offset = if frame.callback_at >= self.song_start {
                frame
                    .callback_at
                    .duration_since(self.song_start)
                    .as_secs_f64()
            } else {
                -self
                    .song_start
                    .duration_since(frame.callback_at)
                    .as_secs_f64()
            };
            self.writer.write_frame(slot, &frame.samples, offset)?;
        }
        Ok(())
    }

    /// Finalize once all inputs pass the boundary, or time out a disconnected input. AI_CODE
    pub(super) fn ready_to_finish(&self) -> bool {
        self.stop_at.is_some_and(|_| {
            self.inputs.iter().all(|input| input.passed_stop)
                || self
                    .stop_received_at
                    .is_some_and(|received| received.elapsed() >= Duration::from_secs(2))
        })
    }

    /// Persist observed loss counters and mark missing callback boundaries incomplete. AI_CODE
    pub(super) fn finish(self, interrupted: bool) -> Result<bool, String> {
        let losses = self
            .inputs
            .iter()
            .map(|input| {
                (
                    input.slot,
                    input
                        .dropped
                        .load(Ordering::Acquire)
                        .saturating_sub(input.initial_dropped),
                    input
                        .errors
                        .load(Ordering::Acquire)
                        .saturating_sub(input.initial_errors),
                )
            })
            .collect::<Vec<_>>();
        self.writer.finish(
            &losses,
            interrupted || self.inputs.iter().any(|input| !input.passed_stop),
        )
    }
}

/// Description of a bound audio input to retain alongside its recording. AI_CODE
pub(super) struct TakeInput {
    pub slot: usize,
    pub sample_rate: u32,
    pub source: &'static str,
    pub configuration: Value,
}

/// One saved audio block's position in the file and callback-relative time. AI_CODE
#[derive(Serialize)]
struct FrameTiming {
    sample_offset: u64,
    sample_count: usize,
    callback_seconds_from_song_start: f64,
}

/// Metadata for an independently recorded audio input. AI_CODE
#[derive(Serialize)]
struct TakeTrack {
    slot: usize,
    file: String,
    sample_rate: u32,
    source: &'static str,
    configuration: Value,
    dropped_frames: u64,
    stream_errors: u64,
    frames: Vec<FrameTiming>,
}

/// A take is incomplete until all WAV files and this manifest are finalized. AI_CODE
#[derive(Serialize)]
struct TakeManifest {
    version: u8,
    status: &'static str,
    timing: &'static str,
    chart: Value,
    bindings: Value,
    omitted_midi_slots: Vec<usize>,
    incomplete_reasons: Vec<String>,
    tracks: Vec<TakeTrack>,
}

/// Worker-owned writers and metadata for a single gameplay take. AI_CODE
pub(super) struct TakeWriter {
    directory: PathBuf,
    manifest: TakeManifest,
    writers: Vec<hound::WavWriter<BufWriter<File>>>,
    sample_counts: Vec<u64>,
}

impl TakeWriter {
    /// Create distinct float WAV files and persist an initial incomplete manifest. AI_CODE
    pub(super) fn create(
        directory: &Path,
        chart: Value,
        bindings: Value,
        inputs: Vec<TakeInput>,
        omitted_midi_slots: Vec<usize>,
    ) -> Result<Self, String> {
        if inputs.is_empty() || inputs.iter().any(|input| input.sample_rate == 0) {
            return Err("A take needs at least one audio input with a valid sample rate".into());
        }
        if inputs
            .iter()
            .enumerate()
            .any(|(index, input)| inputs[..index].iter().any(|other| other.slot == input.slot))
        {
            return Err("A take cannot contain duplicate input slots".into());
        }
        fs::create_dir(directory).map_err(|error| error.to_string())?;
        let tracks = inputs
            .into_iter()
            .map(|input| TakeTrack {
                slot: input.slot,
                file: format!("slot-{}.wav", input.slot),
                sample_rate: input.sample_rate,
                source: input.source,
                configuration: input.configuration,
                dropped_frames: 0,
                stream_errors: 0,
                frames: Vec::new(),
            })
            .collect::<Vec<_>>();
        let manifest = TakeManifest {
            version: 1,
            status: "in_progress",
            timing: "callback arrival relative to scheduled song start; approximate, not hardware capture time; loss counts start when the worker accepts the request",
            chart,
            bindings,
            omitted_midi_slots,
            incomplete_reasons: Vec::new(),
            tracks,
        };
        write_manifest(directory, &manifest)?;
        let mut writers = Vec::new();
        for track in &manifest.tracks {
            let spec = hound::WavSpec {
                channels: 1,
                sample_rate: track.sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            };
            writers.push(
                hound::WavWriter::create(directory.join(&track.file), spec)
                    .map_err(|error| error.to_string())?,
            );
        }
        let sample_counts = vec![0; writers.len()];
        Ok(Self {
            directory: directory.to_owned(),
            manifest,
            writers,
            sample_counts,
        })
    }

    /// Append one input block without resampling or mixing it with other slots. AI_CODE
    pub(super) fn write_frame(
        &mut self,
        slot: usize,
        samples: &[f32],
        callback_seconds: f64,
    ) -> Result<(), String> {
        let Some(index) = self
            .manifest
            .tracks
            .iter()
            .position(|track| track.slot == slot)
        else {
            return Ok(());
        };
        if !callback_seconds.is_finite() || samples.iter().any(|sample| !sample.is_finite()) {
            return Err("Audio block contains non-finite timing or samples".into());
        }
        for sample in samples {
            self.writers[index]
                .write_sample(*sample)
                .map_err(|error| error.to_string())?;
        }
        self.manifest.tracks[index].frames.push(FrameTiming {
            sample_offset: self.sample_counts[index],
            sample_count: samples.len(),
            callback_seconds_from_song_start: callback_seconds,
        });
        self.sample_counts[index] += samples.len() as u64;
        Ok(())
    }

    /// Finalize WAVs and record whether any selected input lost or lacked data. AI_CODE
    pub(super) fn finish(
        mut self,
        losses: &[(usize, u64, u64)],
        interrupted: bool,
    ) -> Result<bool, String> {
        for track in &mut self.manifest.tracks {
            if let Some((_, dropped, errors)) =
                losses.iter().find(|(slot, _, _)| *slot == track.slot)
            {
                track.dropped_frames = *dropped;
                track.stream_errors = *errors;
            }
        }
        for writer in self.writers {
            writer.finalize().map_err(|error| error.to_string())?;
        }
        if interrupted {
            self.manifest
                .incomplete_reasons
                .push("Capture was interrupted or a stop boundary was not observed".into());
        }
        if !self.manifest.omitted_midi_slots.is_empty() {
            self.manifest
                .incomplete_reasons
                .push("Bound MIDI inputs were not recorded".into());
        }
        for track in &self.manifest.tracks {
            if track.dropped_frames > 0 {
                self.manifest.incomplete_reasons.push(format!(
                    "Slot {} dropped {} audio blocks",
                    track.slot, track.dropped_frames
                ));
            }
            if track.stream_errors > 0 {
                self.manifest.incomplete_reasons.push(format!(
                    "Slot {} reported {} stream errors",
                    track.slot, track.stream_errors
                ));
            }
            if track.frames.is_empty() {
                self.manifest
                    .incomplete_reasons
                    .push(format!("Slot {} has no audio frames", track.slot));
            }
        }
        let incomplete = !self.manifest.incomplete_reasons.is_empty();
        self.manifest.status = if incomplete { "incomplete" } else { "complete" };
        write_manifest(&self.directory, &self.manifest)?;
        Ok(incomplete)
    }
}

/// Save take metadata separately from the audio files. AI_CODE
fn write_manifest(directory: &Path, manifest: &TakeManifest) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(manifest).map_err(|error| error.to_string())?;
    let temporary = directory.join("take.json.tmp");
    fs::write(&temporary, data).map_err(|error| error.to_string())?;
    fs::rename(temporary, directory.join("take.json")).map_err(|error| error.to_string())
}

#[test]
/// Different slots retain their own unresampled samples and timing; dropped data is reported. AI_CODE
fn isolated_take_preserves_samples_and_reports_drops() {
    let directory = std::env::temp_dir().join(format!(
        "open-band-take-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut take = TakeWriter::create(
        &directory,
        serde_json::json!({"title":"test"}),
        serde_json::json!([]),
        vec![
            TakeInput {
                slot: 1,
                sample_rate: 44_100,
                source: "audio_device",
                configuration: serde_json::json!({}),
            },
            TakeInput {
                slot: 3,
                sample_rate: 48_000,
                source: "audio_device",
                configuration: serde_json::json!({}),
            },
        ],
        vec![],
    )
    .unwrap();
    let initial: Value =
        serde_json::from_slice(&fs::read(directory.join("take.json")).unwrap()).unwrap();
    assert_eq!(initial["status"], "in_progress");
    take.write_frame(1, &[0.25, -0.5], -0.25).unwrap();
    take.write_frame(3, &[0.75], 0.1).unwrap();
    take.write_frame(1, &[0.125], 0.2).unwrap();
    assert!(take.finish(&[(3, 1, 0)], false).unwrap());
    let manifest: Value =
        serde_json::from_slice(&fs::read(directory.join("take.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "incomplete");
    assert_eq!(manifest["tracks"][0]["frames"][1]["sample_offset"], 2);
    assert_eq!(manifest["tracks"][1]["dropped_frames"], 1);
    assert!(
        manifest["incomplete_reasons"][0]
            .as_str()
            .unwrap()
            .contains("dropped")
    );
    let mut first = hound::WavReader::open(directory.join("slot-1.wav")).unwrap();
    assert_eq!(first.spec().sample_rate, 44_100);
    assert_eq!(
        first
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap(),
        vec![0.25, -0.5, 0.125]
    );
    let mut second = hound::WavReader::open(directory.join("slot-3.wav")).unwrap();
    assert_eq!(second.spec().sample_rate, 48_000);
    assert_eq!(
        second
            .samples::<f32>()
            .collect::<Result<Vec<_>, _>>()
            .unwrap(),
        vec![0.75]
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
/// A full recording queue counts its own lost blocks without blocking the callback. AI_CODE
fn recording_tap_counts_its_own_queue_overflow() {
    let tap = CaptureTap::default();
    let (sender, receiver) = mpsc::sync_channel(1);
    tap.attach(4, sender).unwrap();
    let frame = AudioFrame {
        samples: vec![0.25],
        callback_at: Instant::now(),
    };
    tap.publish(&frame);
    tap.publish(&frame);
    tap.detach();
    assert_eq!(receiver.try_recv().unwrap().1.samples, vec![0.25]);
    assert_eq!(tap.dropped.load(Ordering::Acquire), 1);
}

#[test]
/// A delayed stop still gets a drain interval and a missing boundary is incomplete. AI_CODE
fn delayed_stop_waits_for_boundary_and_marks_missing_data() {
    let directory = std::env::temp_dir().join(format!(
        "open-band-stop-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let writer = TakeWriter::create(
        &directory,
        serde_json::json!({}),
        serde_json::json!([]),
        vec![TakeInput {
            slot: 0,
            sample_rate: 48_000,
            source: "audio_device",
            configuration: serde_json::json!({}),
        }],
        vec![],
    )
    .unwrap();
    let mut take = ActiveTake {
        writer,
        path: directory.to_string_lossy().into_owned(),
        inputs: vec![ActiveInput {
            slot: 0,
            tap: CaptureTap::default(),
            dropped: Arc::new(AtomicU64::new(0)),
            errors: Arc::new(AtomicU64::new(0)),
            initial_dropped: 0,
            initial_errors: 0,
            passed_stop: false,
        }],
        requested_at: Instant::now(),
        song_start: Instant::now(),
        stop_at: None,
        stop_received_at: None,
    };
    take.stop(Instant::now() - Duration::from_secs(3));
    assert!(!take.ready_to_finish());
    assert!(take.finish(false).unwrap());
    let manifest: Value =
        serde_json::from_slice(&fs::read(directory.join("take.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "incomplete");
    assert!(
        manifest["incomplete_reasons"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reason| reason.as_str().unwrap().contains("boundary"))
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
/// A saturated detector queue must not remove samples from the independent take. AI_CODE
fn detector_backlog_does_not_chop_gameplay_take() {
    use super::{
        AudioDetector, Instrument, InstrumentKind, RecordingStatus, RecordingStatusHandle,
    };
    let slot = InstrumentSlot::default_for(InstrumentKind::Strings);
    let input = AudioInput {
        source: AudioInputSource::Keyboard {
            next_frame: Instant::now(),
            sample_index: 0,
        },
        detector: AudioDetector::new(slot.kind, &slot.open_frequencies(), slot.detector, 48_000.0),
        instrument: Instrument {
            slot: 0,
            kind: InstrumentKind::Strings,
            strings: 4,
        },
        open_frequencies: slot.open_frequencies(),
        sample_rate: 48_000,
        dropped_frames: Arc::new(AtomicU64::new(0)),
        stream_errors: Arc::new(AtomicU64::new(0)),
        capture_tap: CaptureTap::default(),
    };
    let status = RecordingStatusHandle::new();
    let base = Instant::now();
    let session = TakeSession::start(
        TakeRequest {
            slots: vec![0],
            omitted_midi_slots: vec![],
            chart: serde_json::json!({}),
            bindings: serde_json::json!([]),
            requested_at: base,
            song_start: base,
        },
        std::slice::from_ref(&input),
        &[slot],
        status.clone(),
    )
    .unwrap();
    let path = match status.get() {
        RecordingStatus::Active(path) => path,
        _ => panic!("take did not start"),
    };
    let (detector_sender, _detector_receiver) = mpsc::sync_channel(1);
    for index in 0..2000u64 {
        let frame = AudioFrame {
            samples: vec![index as f32; 16],
            callback_at: base + Duration::from_millis(index),
        };
        input.capture_tap.publish(&frame);
        super::enqueue_audio_frame(&detector_sender, &input.dropped_frames, frame);
    }
    let stop = base + Duration::from_millis(2000);
    session.stop(stop);
    input.capture_tap.publish(&AudioFrame {
        samples: vec![0.0; 16],
        callback_at: stop,
    });
    session.join(false);
    assert!(input.dropped_frames.load(Ordering::Acquire) > 1000);
    let manifest: Value =
        serde_json::from_slice(&fs::read(PathBuf::from(&path).join("take.json")).unwrap()).unwrap();
    assert_eq!(manifest["status"], "complete");
    assert_eq!(manifest["tracks"][0]["dropped_frames"], 0);
    let mut wav = hound::WavReader::open(PathBuf::from(&path).join("slot-0.wav")).unwrap();
    let samples = wav.samples::<f32>().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(samples.len(), 2000 * 16);
    assert!(
        samples
            .chunks_exact(16)
            .enumerate()
            .all(|(index, block)| block.iter().all(|sample| *sample == index as f32))
    );
    fs::remove_dir_all(path).unwrap();
}
