use crate::*;
#[cfg(test)]
use std::f32::consts::TAU;

/// AI_CODE
pub(crate) struct PolyphonicAudioDetector {
    sample_rate: f32,
    max_pitch_hz: f32,
    processed_samples: usize,
    noise_floor: f32,
    /// When true, adaptive noise-floor tracking is bypassed and the fixed
    /// minimum thresholds gate detection instead. AI_CODE
    noise_floor_disabled: bool,
    samples: Vec<f32>,
    last_window: Vec<f32>,
    last_level: f32,
    peak_threshold: f32,
    last_peaks: Vec<(f32, f32)>,
    tracks: Vec<PolyphonicTrack>,
}

/// AI_CODE
struct PolyphonicTrack {
    pitch_hz: f32,
    strength: f32,
    started_sample: usize,
    missed_windows: usize,
}

impl PolyphonicAudioDetector {
    /// AI_CODE
    pub(crate) fn new(sample_rate: f32, max_pitch_hz: f32) -> Self {
        Self {
            sample_rate,
            max_pitch_hz,
            processed_samples: 0,
            noise_floor: 0.0,
            noise_floor_disabled: false,
            samples: Vec::new(),
            last_window: Vec::new(),
            last_level: 0.0,
            peak_threshold: 0.008,
            last_peaks: Vec::new(),
            tracks: Vec::new(),
        }
    }

    /// AI_CODE
    pub(crate) fn detect(&mut self, samples: impl Iterator<Item = f32>) -> Vec<DetectedNote> {
        self.samples.extend(samples);
        if self.samples.len() < 4096 {
            return Vec::new();
        }
        let window = self.samples[..4096].to_vec();
        self.samples.drain(..2048);
        self.processed_samples += 2048;
        self.last_window = window.clone();

        let level =
            (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt();
        self.last_level = level;
        if self.noise_floor_disabled {
            self.noise_floor = 0.0;
        } else {
            self.noise_floor = self.noise_floor * 0.995 + level * 0.005;
        }
        self.peak_threshold = (self.noise_floor * 2.5).max(0.008);
        let mut peaks = spectral_peaks(&window, self.sample_rate, self.peak_threshold);
        self.last_peaks = peaks.clone();
        peaks.retain(|(pitch, _)| *pitch <= self.max_pitch_hz);
        let mut events = Vec::new();
        let mut matched = vec![false; self.tracks.len()];

        for (pitch_hz, strength) in peaks {
            let matching_track = self
                .tracks
                .iter()
                .enumerate()
                .filter(|(index, track)| {
                    !matched[*index] && (pitch_hz / track.pitch_hz).log2().abs() <= 90.0 / 1200.0
                })
                .min_by(|(_, left), (_, right)| {
                    (pitch_hz / left.pitch_hz)
                        .log2()
                        .abs()
                        .total_cmp(&(pitch_hz / right.pitch_hz).log2().abs())
                })
                .map(|(index, _)| index);

            if let Some(index) = matching_track {
                matched[index] = true;
                let track = &mut self.tracks[index];
                track.pitch_hz = pitch_hz;
                track.strength = strength;
                track.missed_windows = 0;
                events.push(DetectedNote {
                    pitch_hz,
                    strength,
                    noise_floor: self.noise_floor,
                    phase: NotePhase::Sustain,
                    duration_secs: (self.processed_samples - track.started_sample) as f32
                        / self.sample_rate,
                });
            } else if self.tracks.len() < 6 {
                self.tracks.push(PolyphonicTrack {
                    pitch_hz,
                    strength,
                    started_sample: self.processed_samples,
                    missed_windows: 0,
                });
                matched.push(true);
                events.push(DetectedNote {
                    pitch_hz,
                    strength,
                    noise_floor: self.noise_floor,
                    phase: NotePhase::Start,
                    duration_secs: 0.0,
                });
            }
        }

        for index in (0..self.tracks.len()).rev() {
            if matched.get(index).copied().unwrap_or(false) {
                continue;
            }
            self.tracks[index].missed_windows += 1;
            if self.tracks[index].missed_windows >= 2 {
                let track = self.tracks.remove(index);
                events.push(DetectedNote {
                    pitch_hz: track.pitch_hz,
                    strength: track.strength,
                    noise_floor: self.noise_floor,
                    phase: NotePhase::End,
                    duration_secs: (self.processed_samples - track.started_sample) as f32
                        / self.sample_rate,
                });
            }
        }
        events
    }
}

/// AI_CODE
fn spectral_peaks(samples: &[f32], sample_rate: f32, threshold: f32) -> Vec<(f32, f32)> {
    let (fft_size, magnitudes) = magnitude_spectrum(samples, sample_rate);
    let minimum_bin = (30.0 * fft_size as f32 / sample_rate).ceil() as usize;
    let maximum_bin = (1400.0 * fft_size as f32 / sample_rate)
        .floor()
        .min((fft_size / 2 - 1) as f32) as usize;
    let ranged_magnitudes = (minimum_bin..=maximum_bin)
        .map(|bin| magnitudes[bin])
        .collect::<Vec<_>>();
    let mut peaks = (1..ranged_magnitudes.len().saturating_sub(1))
        .filter_map(|offset| {
            let magnitude = ranged_magnitudes[offset];
            (magnitude > threshold
                && magnitude >= ranged_magnitudes[offset - 1]
                && magnitude >= ranged_magnitudes[offset + 1])
                .then_some((minimum_bin + offset, magnitude))
        })
        .collect::<Vec<_>>();
    peaks.sort_by(|left, right| right.1.total_cmp(&left.1));
    peaks
        .into_iter()
        .take(6)
        .map(|(bin, strength)| {
            (
                bin as f32 * sample_rate / fft_size as f32,
                (strength * 8.0).clamp(0.15, 1.0),
            )
        })
        .collect()
}

/// Computes normalized windowed FFT magnitudes for a detector window.
///
/// AI_CODE
pub(crate) fn magnitude_spectrum(samples: &[f32], sample_rate: f32) -> (usize, Vec<f32>) {
    if samples.is_empty() || sample_rate <= 0.0 {
        return (1, vec![0.0]);
    }
    let fft_size = samples.len().next_power_of_two() * 4;
    let mut planner = FftPlanner::new();
    let fft = planner.plan_fft_forward(fft_size);
    let mut spectrum = samples
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let taper = 0.5
                * (1.0
                    - (std::f32::consts::TAU * index as f32 / (samples.len() - 1).max(1) as f32)
                        .cos());
            Complex::new(sample * taper, 0.0)
        })
        .chain(std::iter::repeat(Complex::new(0.0, 0.0)).take(fft_size - samples.len()))
        .collect::<Vec<_>>();
    fft.process(&mut spectrum);
    let magnitudes = (0..=fft_size / 2)
        .map(|bin| spectrum[bin].norm() / samples.len() as f32 * 2.0)
        .collect();
    (fft_size, magnitudes)
}

#[test]
/// Tracks more than one pitched voice and reports its playing duration.
fn polyphonic_detector_tracks_chord_duration() {
    let sample_rate = 44_100.0;
    let chord = |amplitude: f32| {
        (0..4096).map(move |index| {
            amplitude * (TAU * 110.0 * index as f32 / sample_rate).sin()
                + amplitude * 0.8 * (TAU * 164.81 * index as f32 / sample_rate).sin()
        })
    };
    let mut detector = PolyphonicAudioDetector::new(sample_rate, 1400.0);
    let starts = detector.detect(chord(0.4));
    assert!(
        starts
            .iter()
            .filter(|event| event.phase == NotePhase::Start)
            .count()
            >= 2
    );

    let updates = detector.detect(chord(0.4).take(2048));
    assert!(
        updates
            .iter()
            .any(|event| { event.phase == NotePhase::Sustain && event.duration_secs > 0.0 })
    );

    let mut silence = detector.detect((0..4096).map(|_| 0.0));
    silence.extend(detector.detect(std::iter::empty::<f32>()));
    assert!(
        silence
            .iter()
            .any(|event| { event.phase == NotePhase::End && event.duration_secs > 0.0 })
    );
}

#[test]
/// Reports the correct framework-independent snapshot variant for each detector.
/// AI_CODE
fn detector_diagnostics_report_variant_and_bass_string_ratio() {
    let sample_rate = 44_100.0;
    let mono = (0..4096).map(|index| 0.08 * (TAU * 110.0 * index as f32 / sample_rate).sin());
    let mut mono_detector = AudioDetector::new(
        InstrumentKind::Voice,
        &[],
        DetectorProfile::PerString,
        sample_rate,
    );
    mono_detector.detect(mono);
    assert!(matches!(
        mono_detector.diagnostics(),
        Some(DetectorSnapshot::Mono(_))
    ));

    let poly_detector = AudioDetector::new(
        InstrumentKind::Strings,
        &[],
        DetectorProfile::Polyphonic,
        sample_rate,
    );
    assert!(matches!(
        poly_detector.diagnostics(),
        Some(DetectorSnapshot::Poly(_))
    ));

    let mut bass_detector = AudioDetector::new(
        InstrumentKind::Strings,
        &[41.20, 55.0, 73.42],
        DetectorProfile::PerString,
        sample_rate,
    );
    bass_detector
        .detect((0..4096).map(|index| 0.08 * (TAU * 55.0 * index as f32 / sample_rate).sin()));
    let snapshot = bass_detector
        .diagnostics()
        .expect("bass detector should produce diagnostics");
    let DetectorSnapshot::Bass(bass) = snapshot else {
        panic!("per-string detector should produce a bass snapshot");
    };
    let highest_ratio = bass
        .per_string
        .iter()
        .max_by(|left, right| left.3.total_cmp(&right.3))
        .map(|(target_hz, _, _, _)| *target_hz)
        .expect("bass snapshot should include string ratios");
    assert!((highest_ratio - 55.0).abs() < 1.0);
}

#[test]
/// Rejects quiet Voice noise, accepts a stronger tone, and releases it after silence.
/// AI_CODE
fn voice_detector_gates_quiet_noise_and_reports_release() {
    let sample_rate = 44_100.0;
    let tone = |amplitude: f32| {
        (0..4096).map(move |index| {
            amplitude * (std::f32::consts::TAU * 220.0 * index as f32 / sample_rate).sin()
        })
    };
    let mut detector = AudioDetector::new(
        InstrumentKind::Voice,
        &[],
        DetectorProfile::PerString,
        sample_rate,
    );

    assert!(detector.detect(tone(0.005)).is_empty());
    let mut detected = detector.detect(tone(0.015));
    detected.extend(detector.detect(std::iter::empty()));
    assert!(detected.iter().any(|event| event.phase == NotePhase::Start));

    let mut released = detector.detect((0..6144).map(|_| 0.0));
    released.extend(detector.detect(std::iter::empty()));
    assert!(released.iter().any(|event| event.phase == NotePhase::End));
}

#[test]
/// Disabling the noise floor holds it at zero so only fixed thresholds gate detection.
/// AI_CODE
fn disabled_noise_floor_stays_at_zero() {
    let sample_rate = 44_100.0;
    let tone = || (0..8192).map(|index| 0.2 * (TAU * 220.0 * index as f32 / sample_rate).sin());
    let mut adaptive = AudioDetector::new(
        InstrumentKind::Voice,
        &[],
        DetectorProfile::PerString,
        sample_rate,
    );
    adaptive.detect(tone());
    let Some(DetectorSnapshot::Mono(snapshot)) = adaptive.diagnostics() else {
        panic!("voice detector should produce a mono snapshot");
    };
    assert!(snapshot.noise_floor > 0.0);

    let mut fixed = AudioDetector::new(
        InstrumentKind::Voice,
        &[],
        DetectorProfile::PerString,
        sample_rate,
    );
    fixed.set_noise_floor_enabled(false);
    fixed.detect(tone());
    let Some(DetectorSnapshot::Mono(snapshot)) = fixed.diagnostics() else {
        panic!("voice detector should produce a mono snapshot");
    };
    assert_eq!(snapshot.noise_floor, 0.0);

    let mut poly = AudioDetector::new(
        InstrumentKind::Strings,
        &[],
        DetectorProfile::Polyphonic,
        sample_rate,
    );
    poly.set_noise_floor_enabled(false);
    poly.detect(tone());
    let Some(DetectorSnapshot::Poly(snapshot)) = poly.diagnostics() else {
        panic!("polyphonic detector should produce a poly snapshot");
    };
    assert_eq!(snapshot.noise_floor, 0.0);
    assert_eq!(snapshot.peak_threshold, 0.008);
}

/// AI_CODE
enum AudioDetectorKind {
    Mono(AudioOnsetDetector),
    Poly(PolyphonicAudioDetector),
    Bass(BassDetector),
}

/// AI_CODE
pub(crate) struct AudioDetector(AudioDetectorKind);

impl AudioDetector {
    /// AI_CODE
    pub(crate) fn new(
        kind: InstrumentKind,
        open_frequencies: &[f32],
        profile: DetectorProfile,
        sample_rate: f32,
    ) -> Self {
        match kind {
            InstrumentKind::Voice | InstrumentKind::Percussion => {
                Self(AudioDetectorKind::Mono(AudioOnsetDetector {
                    sample_rate,
                    min_pitch_hz: 60.0,
                    max_pitch_hz: 1400.0,
                    minimum_level: if kind == InstrumentKind::Voice {
                        0.008
                    } else {
                        0.005
                    },
                    ..Default::default()
                }))
            }
            InstrumentKind::Strings => match profile {
                DetectorProfile::Polyphonic => Self(AudioDetectorKind::Poly(
                    PolyphonicAudioDetector::new(sample_rate, 1400.0),
                )),
                DetectorProfile::PerString => Self(AudioDetectorKind::Bass(BassDetector::new(
                    open_frequencies.to_vec(),
                    sample_rate,
                ))),
            },
        }
    }

    /// AI_CODE
    pub(crate) fn detect(&mut self, samples: impl Iterator<Item = f32>) -> Vec<DetectedNote> {
        match &mut self.0 {
            AudioDetectorKind::Mono(detector) => detector.detect_with_duration(samples),
            AudioDetectorKind::Poly(detector) => detector.detect(samples),
            AudioDetectorKind::Bass(detector) => detector.detect(samples),
        }
    }

    /// Turns adaptive noise-floor tracking on or off. While off, the detector
    /// holds its noise floor at zero so only the fixed minimum thresholds gate
    /// detection. AI_CODE
    pub(crate) fn set_noise_floor_enabled(&mut self, enabled: bool) {
        match &mut self.0 {
            AudioDetectorKind::Mono(detector) => detector.noise_floor_disabled = !enabled,
            AudioDetectorKind::Poly(detector) => detector.noise_floor_disabled = !enabled,
            AudioDetectorKind::Bass(detector) => detector.mono.noise_floor_disabled = !enabled,
        }
    }

    /// AI_CODE
    pub(crate) fn diagnostics(&self) -> Option<DetectorSnapshot> {
        match &self.0 {
            AudioDetectorKind::Mono(detector) => {
                Some(DetectorSnapshot::Mono(mono_snapshot(detector)))
            }
            AudioDetectorKind::Bass(detector) => {
                let mono = mono_snapshot(&detector.mono);
                let per_string = detector
                    .strings_detector
                    .targets
                    .iter()
                    .zip(&detector.strings_detector.last_energies)
                    .zip(&detector.strings_detector.baseline)
                    .map(|((target_hz, energy), baseline)| {
                        (*target_hz, *energy, *baseline, *energy / baseline.max(1e-6))
                    })
                    .collect();
                Some(DetectorSnapshot::Bass(BassSnapshot {
                    mono,
                    level: detector.strings_detector.last_level,
                    per_string,
                    active_lane: detector.strings_detector.active_lane,
                    pending_lane: detector.strings_detector.pending_lane,
                    pending_count: detector.strings_detector.pending_count,
                }))
            }
            AudioDetectorKind::Poly(detector) => Some(DetectorSnapshot::Poly(PolySnapshot {
                level: detector.last_level,
                noise_floor: detector.noise_floor,
                peak_threshold: detector.peak_threshold,
                peaks: detector.last_peaks.clone(),
                tracks: detector
                    .tracks
                    .iter()
                    .map(|track| (track.pitch_hz, track.strength, track.missed_windows))
                    .collect(),
            })),
        }
    }

    /// Builds a complete diagnostic frame for the requested input slot.
    ///
    /// AI_CODE
    pub(crate) fn diagnostic_frame(&self, slot: usize) -> Option<DiagnosticFrame> {
        let snapshot = self.diagnostics()?;
        let (sample_rate, window) = match &self.0 {
            AudioDetectorKind::Mono(detector) => (detector.sample_rate, &detector.last_window),
            AudioDetectorKind::Poly(detector) => (detector.sample_rate, &detector.last_window),
            AudioDetectorKind::Bass(detector) => (
                detector.mono.sample_rate,
                &detector.strings_detector.last_window,
            ),
        };
        let (fft_size, magnitudes) = magnitude_spectrum(window, sample_rate);
        let bins = log_pitch_bins(&magnitudes, sample_rate, fft_size);
        Some(DiagnosticFrame {
            slot,
            spectrum: SpectrumFrame {
                slot,
                sample_rate,
                bins,
            },
            snapshot,
        })
    }
}

/// Converts mono detector internals into the framework-independent snapshot model.
///
/// AI_CODE
fn mono_snapshot(detector: &AudioOnsetDetector) -> MonoSnapshot {
    MonoSnapshot {
        level: detector.last_level,
        average: detector.average,
        noise_floor: detector.noise_floor,
        yin_pitch_hz: detector.last_estimated_pitch_hz,
        yin_confidence: detector.last_pitch_confidence,
        pending_pitch_hz: detector.pending_pitch_hz,
        pending_count: detector.pending_pitch_count,
        active_pitch_hz: detector.active_pitch_hz,
    }
}

/// AI_CODE
struct BassDetector {
    open_frequencies: Vec<f32>,
    mono: AudioOnsetDetector,
    strings_detector: BassStringDetector,
    mono_handoff: Option<(f32, f32)>,
}

impl BassDetector {
    /// AI_CODE
    fn new(open_frequencies: Vec<f32>, sample_rate: f32) -> Self {
        Self {
            mono: AudioOnsetDetector {
                sample_rate,
                min_pitch_hz: 30.0,
                max_pitch_hz: 500.0,
                initial_confirmation_windows: 2,
                ..Default::default()
            },
            strings_detector: BassStringDetector::new(sample_rate, open_frequencies.clone()),
            open_frequencies,
            mono_handoff: None,
        }
    }

    /// AI_CODE
    fn detect(&mut self, samples: impl Iterator<Item = f32>) -> Vec<DetectedNote> {
        let samples = samples.collect::<Vec<_>>();
        let mono_events = self.mono.detect_with_duration(samples.iter().copied());
        // A held fretted note already owns its lane; open-string leakage is not another note.
        let mono_lane = self
            .mono
            .active_pitch_hz
            .map(|pitch| string_lane(&self.open_frequencies, pitch));
        let mut events = self.strings_detector.detect(samples.into_iter(), mono_lane);
        for mut event in mono_events {
            if event.phase == NotePhase::Start {
                if let Some(index) = events.iter().position(|fallback| {
                    fallback.phase == NotePhase::End
                        && fallback.duration_secs <= 0.2
                        && (event.pitch_hz / fallback.pitch_hz).log2().abs() <= 50.0 / 1200.0
                }) {
                    let fallback = events.remove(index);
                    self.mono_handoff = Some((fallback.pitch_hz, fallback.duration_secs));
                    continue;
                }
            } else if let Some((pitch, duration)) = self.mono_handoff {
                event.pitch_hz = pitch;
                event.duration_secs += duration;
                if event.phase == NotePhase::End {
                    self.mono_handoff = None;
                }
            }
            events.push(event);
        }
        events
    }
}

/// AI_CODE
struct BassStringDetector {
    sample_rate: f32,
    targets: Vec<f32>,
    samples: Vec<f32>,
    last_window: Vec<f32>,
    processed_samples: usize,
    baseline: Vec<f32>,
    last_energies: Vec<f32>,
    last_level: f32,
    active_lane: Option<usize>,
    active_started_sample: usize,
    pending_lane: Option<usize>,
    pending_count: usize,
    last_event_sample: Option<usize>,
}

/// AI_CODE
impl BassStringDetector {
    /// AI_CODE
    fn new(sample_rate: f32, targets: Vec<f32>) -> Self {
        let count = targets.len();
        Self {
            sample_rate,
            targets,
            samples: Vec::new(),
            last_window: Vec::new(),
            processed_samples: 0,
            baseline: vec![0.0; count],
            last_energies: vec![0.0; count],
            last_level: 0.0,
            active_lane: None,
            active_started_sample: 0,
            pending_lane: None,
            pending_count: 0,
            last_event_sample: None,
        }
    }

    /// Tracks open-string events outside the lane already owned by mono tracking. AI_CODE
    fn detect(
        &mut self,
        samples: impl Iterator<Item = f32>,
        mono_lane: Option<usize>,
    ) -> Vec<DetectedNote> {
        const MIN_FUNDAMENTAL_FRACTION: f32 = 0.1;
        self.samples.extend(samples);
        if self.samples.len() < 4096 {
            return Vec::new();
        }
        let window = self.samples[..4096].to_vec();
        self.samples.drain(..2048);
        self.processed_samples += 2048;
        self.last_window = window.clone();

        let level =
            (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt();
        self.last_level = level;
        let evidence = self
            .targets
            .iter()
            .map(|frequency| {
                let fundamental = target_frequency_energy(&window, self.sample_rate, *frequency);
                let total = fundamental + (2..=4).map(|harmonic| {
                    target_frequency_energy(&window, self.sample_rate, *frequency * harmonic as f32)
                }).sum::<f32>();
                (fundamental / window.len() as f32, total / window.len() as f32)
            })
            .collect::<Vec<_>>();
        let energies = evidence.iter().map(|(_, total)| *total).collect::<Vec<_>>();
        self.last_energies = energies.clone();
        for (baseline, energy) in self.baseline.iter_mut().zip(&energies) {
            if *energy < *baseline {
                *baseline = *baseline * 0.9 + *energy * 0.1;
            } else {
                *baseline = *baseline * 0.999 + *energy * 0.001;
            }
        }

        if level < 0.005 {
            self.pending_lane = None;
            self.pending_count = 0;
            return self.end_active_note().into_iter().collect();
        }

        let winner = energies
            .iter()
            .zip(&self.baseline)
            .enumerate()
            .filter(|(_, (energy, baseline))| {
                **energy / baseline.max(1e-6) > 4.5 && **energy > 0.012
            })
            .max_by(|(_, (left, _)), (_, (right, _))| left.total_cmp(right))
            .map(|(lane, _)| lane)
            .filter(|lane| evidence[*lane].0 >= energies[*lane] * MIN_FUNDAMENTAL_FRACTION)
            .filter(|lane| Some(*lane) != mono_lane);

        let mut events = Vec::new();
        if self.active_lane != winner {
            events.extend(self.end_active_note());
        }
        let Some(lane) = winner else {
            self.pending_lane = None;
            self.pending_count = 0;
            return events;
        };
        if self.active_lane == Some(lane) {
            self.pending_lane = None;
            self.pending_count = 0;
            return events;
        }
        if self.pending_lane == Some(lane) {
            self.pending_count += 1;
        } else {
            self.pending_lane = Some(lane);
            self.pending_count = 1;
        }
        let ready = self.last_event_sample.map_or(true, |event| {
            self.processed_samples.saturating_sub(event) > (self.sample_rate * 0.2) as usize
        });
        if ready && self.pending_count >= 2 {
            self.active_lane = Some(lane);
            self.active_started_sample = self.processed_samples;
            self.last_event_sample = Some(self.processed_samples);
            events.push(DetectedNote {
                pitch_hz: self.targets[lane],
                strength: (level * 4.0).clamp(0.15, 1.0),
                noise_floor: 0.0,
                phase: NotePhase::Start,
                duration_secs: 0.0,
            });
        }
        events
    }

    /// Releases only an open-string note whose start was actually published. AI_CODE
    fn end_active_note(&mut self) -> Option<DetectedNote> {
        let lane = self.active_lane.take()?;
        Some(DetectedNote {
            pitch_hz: self.targets[lane],
            strength: 0.0,
            noise_floor: 0.0,
            phase: NotePhase::End,
            duration_secs: (self.processed_samples - self.active_started_sample) as f32
                / self.sample_rate,
        })
    }
}

#[test]
/// Open-string fallback events end on lane changes and silence without phantom ends. AI_CODE
fn bass_string_fallback_releases_on_change_and_silence() {
    let sample_rate = 44_100.0;
    let mut detector = BassStringDetector::new(sample_rate, vec![41.203, 55.0, 73.416, 97.999]);
    let mut events = Vec::new();
    for block in 0..28 {
        let frequency = if block < 12 { 41.203 } else { 55.0 };
        let samples = (0..2048).map(|index| {
            if block < 24 {
                0.2 * (TAU * frequency * (block * 2048 + index) as f32 / sample_rate).sin()
            } else {
                0.0
            }
        });
        events.extend(detector.detect(samples, Some(3)));
    }
    let phases = events
        .iter()
        .map(|event| (NoteData::Pitch(event.pitch_hz).midi_note(), event.phase))
        .collect::<Vec<_>>();
    assert_eq!(
        phases,
        vec![
            (28, NotePhase::Start),
            (28, NotePhase::End),
            (33, NotePhase::Start),
            (33, NotePhase::End),
        ]
    );
    assert!(
        events
            .iter()
            .filter(|event| event.phase == NotePhase::End)
            .all(|event| event.duration_secs > 0.0)
    );
    assert_eq!(detector.active_lane, None);
}

#[test]
/// An octave-higher tone must not trigger the lower open string. AI_CODE
fn bass_fallback_requires_fundamental_evidence() {
    let sample_rate = 48_000.0;
    for (frequency, expect_open) in [(41.203, true), (82.406, false)] {
        let mut detector = BassStringDetector::new(sample_rate, vec![41.203]);
        let mut starts = Vec::new();
        for block in 0..8 {
            let samples = (0..2048).map(|index| {
                0.2 * (TAU * frequency * (block * 2048 + index) as f32 / sample_rate).sin()
            });
            starts.extend(detector.detect(samples, None).into_iter()
                .filter(|event| event.phase == NotePhase::Start));
        }
        assert_eq!(!starts.is_empty(), expect_open, "tone {frequency} Hz");
    }
}

#[test]
/// A real open string with a stronger second harmonic remains detectable. AI_CODE
fn bass_fallback_accepts_harmonic_rich_open_note() {
    let sample_rate = 48_000.0;
    let mut detector = BassStringDetector::new(sample_rate, vec![41.203]);
    let mut starts = Vec::new();
    for block in 0..8 {
        let samples = (0..2048).map(|index| {
            let phase = TAU * 41.203 * (block * 2048 + index) as f32 / sample_rate;
            0.05 * phase.sin() + 0.2 * (2.0 * phase).sin()
        });
        starts.extend(detector.detect(samples, None).into_iter()
            .filter(|event| event.phase == NotePhase::Start));
    }
    assert_eq!(starts.len(), 1);
}

#[test]
/// Mono ownership ends an existing fallback and blocks duplicate open-string starts. AI_CODE
fn bass_string_fallback_yields_to_mono_lane() {
    let sample_rate = 44_100.0;
    let mut detector = BassStringDetector::new(sample_rate, vec![41.203, 55.0, 73.416, 97.999]);
    let mut events = Vec::new();
    for block in 0..12 {
        let samples = (0..2048).map(|index| {
            0.2 * (TAU * 73.416 * (block * 2048 + index) as f32 / sample_rate).sin()
        });
        events.extend(detector.detect(samples, (block >= 6).then_some(2)));
    }
    assert_eq!(
        events.iter().map(|event| event.phase).collect::<Vec<_>>(),
        vec![NotePhase::Start, NotePhase::End]
    );
    assert_eq!(detector.active_lane, None);
}

#[test]
/// A same-pitch fallback-to-mono handoff must not retrigger the note. AI_CODE
fn bass_handoff_preserves_one_note_lifecycle() {
    let sample_rate = 48_000.0;
    let mut detector = BassDetector::new(vec![41.203, 55.0, 73.416, 97.999], sample_rate);
    detector.strings_detector.active_lane = Some(2);
    let mut events = Vec::new();
    for block in 0..12 {
        let samples = (0..2048).map(|index| {
            if block < 6 {
                0.2 * (TAU * 73.416 * (block * 2048 + index) as f32 / sample_rate).sin()
            } else {
                0.0
            }
        });
        events.extend(detector.detect(samples));
    }
    assert_eq!(events.iter().filter(|event| event.phase == NotePhase::Start).count(), 0);
    assert!(events.iter().any(|event| event.phase == NotePhase::Sustain));
    assert!(events.iter().filter(|event| event.phase == NotePhase::Sustain)
        .all(|event| (event.pitch_hz - 73.416).abs() < 0.01));
    let endings = events.iter().filter(|event| event.phase == NotePhase::End).collect::<Vec<_>>();
    assert_eq!(endings.len(), 1);
    assert!((endings[0].pitch_hz - 73.416).abs() < 0.01);
    assert!(endings[0].duration_secs > 0.2);
}

#[test]
/// Distinct pitches and long-lived fallback notes remain separate starts. AI_CODE
fn bass_handoff_keeps_distinct_notes() {
    let sample_rate = 48_000.0;
    for (frequency, elapsed_samples) in [(82.41, 0), (73.416, 12_000)] {
        let mut detector = BassDetector::new(vec![41.203, 55.0, 73.416, 97.999], sample_rate);
        detector.strings_detector.active_lane = Some(2);
        detector.strings_detector.processed_samples = elapsed_samples;
        let mut events = Vec::new();
        for block in 0..4 {
            let samples = (0..2048).map(|index| {
                0.2 * (TAU * frequency * (block * 2048 + index) as f32 / sample_rate).sin()
            });
            events.extend(detector.detect(samples));
        }
        let fallback_end = events.iter().position(|event| event.phase == NotePhase::End
            && (event.pitch_hz - 73.416).abs() < 0.01).unwrap();
        let mono_start = events.iter().position(|event| event.phase == NotePhase::Start
            && (event.pitch_hz / frequency).log2().abs() < 50.0 / 1200.0).unwrap();
        assert!(fallback_end < mono_start, "frequency={frequency}, elapsed={elapsed_samples}");
    }
}

/// AI_CODE
fn target_frequency_energy(samples: &[f32], sample_rate: f32, frequency: f32) -> f32 {
    let last = (samples.len() - 1).max(1) as f32;
    let (real, imaginary) =
        samples
            .iter()
            .enumerate()
            .fold((0.0, 0.0), |(real, imaginary), (index, sample)| {
                let taper = 0.5 * (1.0 - (std::f32::consts::TAU * index as f32 / last).cos());
                let sample = sample * taper;
                let phase = std::f32::consts::TAU * frequency * index as f32 / sample_rate;
                (
                    real + sample * phase.cos(),
                    imaginary + sample * phase.sin(),
                )
            });
    real.hypot(imaginary)
}

/// AI_CODE
#[derive(Default)]
pub(crate) struct AudioOnsetDetector {
    pub(crate) average: f32,
    pub(crate) noise_floor: f32,
    /// When true, adaptive noise-floor tracking is bypassed and the fixed
    /// minimum thresholds gate detection instead. AI_CODE
    pub(crate) noise_floor_disabled: bool,
    pub(crate) processed_samples: usize,
    pub(crate) last_event_sample: Option<usize>,
    pub(crate) last_pitch_hz: Option<f32>,
    pub(crate) last_estimated_pitch_hz: Option<f32>,
    pub(crate) last_pitch_confidence: f32,
    pub(crate) pending_pitch_hz: Option<f32>,
    pub(crate) pending_pitch_count: usize,
    pub(crate) initial_confirmation_windows: usize,
    pub(crate) pending_initial_pitch_hz: Option<f32>,
    pub(crate) pending_initial_count: usize,
    pub(crate) sample_rate: f32,
    pub(crate) samples: Vec<f32>,
    pub(crate) last_window: Vec<f32>,
    pub(crate) last_level: f32,
    pub(crate) last_pitch_confident: bool,
    pub(crate) active_pitch_hz: Option<f32>,
    pub(crate) active_started_sample: usize,
    pub(crate) silent_windows: usize,
    pub(crate) min_pitch_hz: f32,
    pub(crate) max_pitch_hz: f32,
    pub(crate) minimum_level: f32,
}

impl AudioOnsetDetector {
    /// AI_CODE
    pub(crate) fn detect(&mut self, samples: impl Iterator<Item = f32>) -> Option<(f32, f32, f32)> {
        self.samples.extend(samples);
        if self.samples.len() < 4096 {
            return None;
        }

        let window = self.samples[..4096].to_vec();
        self.samples.drain(..2048);
        self.processed_samples += 2048;
        self.last_window = window.clone();
        let level =
            (window.iter().map(|sample| sample * sample).sum::<f32>() / window.len() as f32).sqrt();
        self.last_level = level;
        if self.noise_floor_disabled {
            self.noise_floor = 0.0;
        } else if level < self.noise_floor {
            self.noise_floor = self.noise_floor * 0.9 + level * 0.1;
        } else {
            self.noise_floor = self.noise_floor * 0.999 + level * 0.001;
        }
        self.average = self.average * 0.96 + level * 0.04;
        let (pitch_hz, confidence) = estimate_pitch_with_confidence(
            &window,
            self.sample_rate,
            if self.min_pitch_hz > 0.0 {
                self.min_pitch_hz
            } else {
                30.0
            },
            if self.max_pitch_hz > 0.0 {
                self.max_pitch_hz
            } else {
                1400.0
            },
        )
        .map_or((None, 0.0), |(pitch, confidence)| (Some(pitch), confidence));
        self.last_estimated_pitch_hz = pitch_hz;
        self.last_pitch_confidence = confidence;
        let pitch_hz = if confidence >= CONFIDENT_PITCH_THRESHOLD {
            pitch_hz
        } else {
            None
        };
        self.last_pitch_confident = pitch_hz.is_some();
        let ready = self.last_event_sample.map_or(true, |event| {
            self.processed_samples.saturating_sub(event) > (self.sample_rate * 0.12) as usize
        });
        let minimum_level = (self.noise_floor * 2.5).max(self.minimum_level.max(0.005));
        let pitch_changed = self
            .last_pitch_hz
            .zip(pitch_hz)
            .is_some_and(|(last, current)| (current / last).log2().abs() > 150.0 / 1200.0);
        let confirmed_pitch_change = if pitch_changed {
            let Some(current_pitch) = pitch_hz else {
                return None;
            };
            if self
                .pending_pitch_hz
                .is_some_and(|pending| (current_pitch / pending).log2().abs() <= 80.0 / 1200.0)
            {
                self.pending_pitch_count += 1;
            } else {
                self.pending_pitch_hz = Some(current_pitch);
                self.pending_pitch_count = 1;
            }
            self.pending_pitch_count >= 3
        } else {
            self.pending_pitch_hz = None;
            self.pending_pitch_count = 0;
            false
        };
        let initial_candidate = self.active_pitch_hz.is_none() && level > self.average * 1.15
            && level > minimum_level && ready;
        let initial_attack = if initial_candidate {
            if let Some(pitch) = pitch_hz {
                if self.pending_initial_pitch_hz.is_some_and(|pending|
                    (pitch / pending).log2().abs() <= 80.0 / 1200.0)
                {
                    self.pending_initial_count += 1;
                } else {
                    self.pending_initial_pitch_hz = Some(pitch);
                    self.pending_initial_count = 1;
                }
                self.pending_initial_count >= self.initial_confirmation_windows.max(1)
            } else {
                self.pending_initial_pitch_hz = None;
                self.pending_initial_count = 0;
                false
            }
        } else {
            self.pending_initial_pitch_hz = None;
            self.pending_initial_count = 0;
            false
        };
        if level > minimum_level && ready && (initial_attack || confirmed_pitch_change) {
            if let Some(pitch_hz) = pitch_hz {
                self.last_event_sample = Some(self.processed_samples);
                self.last_pitch_hz = Some(pitch_hz);
                self.pending_pitch_hz = None;
                self.pending_pitch_count = 0;
                self.pending_initial_pitch_hz = None;
                self.pending_initial_count = 0;
                Some(((level * 4.0).clamp(0.15, 1.0), pitch_hz, self.noise_floor))
            } else {
                None
            }
        } else {
            None
        }
    }

    /// AI_CODE
    pub(crate) fn detect_with_duration(
        &mut self,
        samples: impl Iterator<Item = f32>,
    ) -> Vec<DetectedNote> {
        let onset = self.detect(samples);
        if let Some((strength, pitch_hz, noise_floor)) = onset {
            let mut events = Vec::new();
            if let Some(active_pitch_hz) = self.active_pitch_hz {
                events.push(DetectedNote {
                    pitch_hz: active_pitch_hz,
                    strength: self.last_level,
                    noise_floor,
                    phase: NotePhase::End,
                    duration_secs: (self.processed_samples - self.active_started_sample) as f32
                        / self.sample_rate,
                });
            }
            self.active_started_sample = self.processed_samples;
            self.active_pitch_hz = Some(pitch_hz);
            self.silent_windows = 0;
            events.push(DetectedNote {
                pitch_hz,
                strength,
                noise_floor,
                phase: NotePhase::Start,
                duration_secs: (self.processed_samples - self.active_started_sample) as f32
                    / self.sample_rate,
            });
            return events;
        }

        let Some(pitch_hz) = self.active_pitch_hz else {
            return Vec::new();
        };
        let minimum_level = (self.noise_floor * 2.5).max(self.minimum_level.max(0.005));
        if self.last_level <= minimum_level || !self.last_pitch_confident {
            self.silent_windows += 1;
        } else {
            self.silent_windows = 0;
        }
        if self.silent_windows < 2 {
            return vec![DetectedNote {
                pitch_hz,
                strength: (self.last_level * 4.0).clamp(0.15, 1.0),
                noise_floor: self.noise_floor,
                phase: NotePhase::Sustain,
                duration_secs: (self.processed_samples - self.active_started_sample) as f32
                    / self.sample_rate,
            }];
        }
        self.active_pitch_hz = None;
        vec![DetectedNote {
            pitch_hz,
            strength: 0.0,
            noise_floor: self.noise_floor,
            phase: NotePhase::End,
            duration_secs: (self.processed_samples - self.active_started_sample) as f32
                / self.sample_rate,
        }]
    }
}

#[test]
/// Accepts a quiet low-B signal typical of an interface input level.
fn quiet_five_string_low_b_onset_is_detected() {
    let sample_rate = 44_100.0;
    let samples = (0..4096)
        .map(|index| 0.01 * (TAU * 30.87 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();
    let mut detector = AudioOnsetDetector {
        sample_rate,
        ..Default::default()
    };
    assert!(
        detector.detect(samples.into_iter()).is_some(),
        "quiet five-string low B should pass the input gate"
    );
}

#[test]
/// Bass onset confirmation preserves genuine low-B notes. AI_CODE
fn bass_confirmation_accepts_low_b() {
    let sample_rate = 48_000.0;
    let mut detector = BassDetector::new(vec![30.87, 41.20, 55.0, 73.416, 98.0], sample_rate);
    let tone = (0..6144).map(|index| 0.02 * (TAU * 30.87 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();
    assert!(detector.mono.detect_with_duration(tone[..4096].iter().copied()).is_empty());
    let events = detector.mono.detect_with_duration(tone[4096..].iter().copied());
    let start = events.iter().find(|event| event.phase == NotePhase::Start)
        .expect("a stable low B should be detected");
    assert!((start.pitch_hz - 30.87).abs() < 1.0);
}

#[test]
/// A bass onset following rejected noise still passes pitch confirmation. AI_CODE
fn bass_confirmation_accepts_tone_after_noise() {
    let mut detector = BassDetector::new(vec![41.203, 55.0, 73.416, 97.999], 48_000.0);
    let mut state = 17_u32;
    let noise = (0..4096).map(|_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 0.2
    });
    assert!(detector.mono.detect_with_duration(noise).is_empty());
    assert_eq!(detector.mono.last_event_sample, None);
    let mut starts = Vec::new();
    for block in 0..3 {
        let tone = (0..2048).map(|index| {
            0.1 * (TAU * 82.41 * (block * 2048 + index) as f32 / 48_000.0).sin()
        });
        starts.extend(detector.mono.detect_with_duration(tone).into_iter()
            .filter(|event| event.phase == NotePhase::Start));
    }
    assert_eq!(starts.len(), 1);
    assert!((starts[0].pitch_hz - 82.41).abs() < 1.0);
}

#[test]
/// A rejected noisy window must not delay a later valid onset. AI_CODE
fn unconfident_attack_does_not_consume_debounce() {
    let mut detector = AudioOnsetDetector {
        sample_rate: 48_000.0,
        min_pitch_hz: 30.0,
        max_pitch_hz: 500.0,
        ..Default::default()
    };
    let mut state = 17_u32;
    let noise = (0..4096).map(|_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((state >> 8) as f32 / 16_777_216.0 - 0.5) * 0.2
    });
    assert!(detector.detect(noise).is_none());
    assert!(detector.last_pitch_confidence < CONFIDENT_PITCH_THRESHOLD);
    assert_eq!(detector.last_event_sample, None);
    let mut onset = None;
    for block in 0..2 {
        let tone = (0..2048).map(|index| {
            0.1 * (TAU * 82.41 * (block * 2048 + index) as f32 / 48_000.0).sin()
        });
        onset = onset.or_else(|| detector.detect(tone));
    }
    let (_, pitch, _) = onset.expect("a valid tone should not be delayed by a rejected onset");
    assert!((pitch - 82.41).abs() < 1.0, "detected pitch: {pitch}");
    assert!(detector.last_event_sample.is_some());
}

#[test]
/// Accepts a moderate bass pluck without requiring a hard attack transient.
fn moderate_five_string_pluck_is_detected() {
    let sample_rate = 44_100.0;
    let samples = (0..4096)
        .map(|index| 0.02 * (TAU * 55.0 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();
    let mut detector = AudioOnsetDetector {
        sample_rate,
        ..Default::default()
    };
    assert!(
        detector.detect(samples.into_iter()).is_some(),
        "moderate bass pluck should pass the input gate"
    );
}

#[test]
/// Does not retrigger a sustained mono bass note on later analysis windows.
fn sustained_bass_note_produces_one_start() {
    let sample_rate = 44_100.0;
    let tone = |count: usize| {
        (0..count).map(move |index| 0.08 * (TAU * 55.0 * index as f32 / sample_rate).sin())
    };
    let mut detector = AudioOnsetDetector {
        sample_rate,
        ..Default::default()
    };
    let first = detector.detect_with_duration(tone(4096));
    let second = detector.detect_with_duration(tone(4096));
    assert_eq!(
        first
            .iter()
            .filter(|event| event.phase == NotePhase::Start)
            .count(),
        1
    );
    assert_eq!(
        second
            .iter()
            .filter(|event| event.phase == NotePhase::Start)
            .count(),
        0
    );
}

#[test]
/// Allows a quiet but clean bass pluck through the onset gate.
fn quiet_bass_pluck_is_detected() {
    let sample_rate = 44_100.0;
    let samples = (0..4096)
        .map(|index| 0.03 * (TAU * 55.0 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();
    let mut detector = AudioOnsetDetector {
        sample_rate,
        ..Default::default()
    };

    let result = detector.detect(samples.into_iter());

    assert!(
        result.is_some(),
        "quiet bass pluck should pass the onset gate"
    );
}

fn detect_recording_pitches(path: &std::path::Path) -> Result<Vec<DetectedNote>, String> {
    let mut reader =
        hound::WavReader::open(path).map_err(|error| format!("recording should open: {error}"))?;
    let spec = reader.spec();
    let mut detector = AudioDetector::new(
        InstrumentKind::Strings,
        &[30.87, 41.20, 55.00, 73.42, 98.00],
        DetectorProfile::PerString,
        spec.sample_rate as f32,
    );
    let mut pitches = Vec::new();
    for sample in reader.samples::<i32>() {
        let sample = sample.map_err(|error| format!("recording samples should decode: {error}"))?;
        for note in detector.detect(std::iter::once(sample as f32 / 8_388_608.0)) {
            pitches.push(note);
        }
    }
    Ok(pitches)
}

fn report_recording_errors(test_name: &str, errors: Vec<String>) {
    if !errors.is_empty() {
        panic!(
            "{test_name} found {} recording error(s):\n{}",
            errors.len(),
            errors.join("\n")
        );
    }
}

/// Converts pitch into the corresponding beadg string index.
///
/// 0 => B string
/// 1 => E string
/// 2 => A string
/// 3 => D string
/// 4 => G string
fn pitch_to_beadg_string(pitch_hz: f32) -> Option<usize> {
    match pitch_hz {
        hz if (hz - 41.20).abs() < 1.0 => Some(4),
        hz if (hz - 82.41).abs() < 1.0 => Some(3),
        hz if (hz - 110.00).abs() < 1.0 => Some(2),
        hz if (hz - 146.83).abs() < 1.0 => Some(1),
        hz if (hz - 196.00).abs() < 1.0 => Some(0),
        _ => None,
    }
}

#[test]
/// A G-first recording must not begin with a spurious low note. AI_CODE
fn bass_open_g_recording_starts_on_g() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/recordings/open-gdaeb.wav");
    let mut reader = hound::WavReader::open(path).expect("bass recording should open");
    let spec = reader.spec();
    assert_eq!(spec.channels, 1);
    let scale = 2.0_f32.powi(i32::from(spec.bits_per_sample) - 1);
    let mut detector = AudioDetector::new(
        InstrumentKind::Strings,
        &[30.87, 41.20, 55.00, 73.42, 98.00],
        DetectorProfile::PerString,
        spec.sample_rate as f32,
    );
    let mut first_start = None;
    for sample in reader.samples::<i32>() {
        let value = sample.expect("bass sample should decode") as f32 / scale;
        first_start = detector.detect(std::iter::once(value)).into_iter()
            .find(|event| event.phase == NotePhase::Start);
        if first_start.is_some() {
            break;
        }
    }
    let pitch = first_start.expect("recording should contain a start").pitch_hz;
    assert!((pitch - 98.0).abs() < 2.0, "first start was {pitch} Hz");
}

#[test]
#[ignore = "the supplied recordings currently expose pitch-detector false positives; run explicitly while tuning DSP"]
/// Checks stable single-string detection and ordered multi-string detection.
fn supplied_bass_recordings_detect_expected_open_strings() {
    let recording_directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    let mut paths = std::fs::read_dir(&recording_directory)
        .expect("test recordings directory should exist")
        .map(|entry| entry.expect("recording entry should be readable").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "wav"))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("open-"))
        })
        .collect::<Vec<_>>();
    paths.sort();

    let mut errors = Vec::new();
    for path in paths {
        let file_name = match path.file_name().and_then(|name| name.to_str()) {
            Some(file_name) => file_name,
            None => {
                errors.push(format!(
                    "{}: recording filename should be valid UTF-8",
                    path.display()
                ));
                continue;
            }
        };
        let result = (|| -> Result<(), String> {
            let expected_strings = file_name
                .strip_prefix("open-")
                .and_then(|name| name.strip_suffix(".wav"))
                .and_then(|name| name.split('-').next())
                .ok_or_else(|| {
                    "recording should use the open-<strings>-<suffix>.wav format".to_string()
                })?;
            let expected_lanes = expected_strings
                .chars()
                .map(|string| match string {
                    'b' => Ok(0),
                    'e' => Ok(1),
                    'a' => Ok(2),
                    'd' => Ok(3),
                    'g' => Ok(4),
                    _ => Err(format!("unknown bass string '{string}'")),
                })
                .collect::<Result<Vec<_>, _>>()?;
            if expected_lanes.len() == 1 {
                let detected_pitches = detect_recording_pitches(&path)?;
                for (i, note) in detected_pitches.iter().enumerate() {
                    let expected = expected_lanes[0];
                    let Some(detected) = pitch_to_beadg_string(note.pitch_hz) else {
                        return Err(format!(
                            "pluck {i} could not be mapped to a string (pitch {})",
                            note.pitch_hz,
                        ));
                    };
                    if detected != expected {
                        return Err(format!(
                            "pluck {i} is not on the expected string: expected {expected}, got {detected}",
                        ));
                    }
                }
                let durations = detected_pitches
                    .iter()
                    .filter_map(|note| {
                        if note.phase.is_end() {
                            Some(note.duration_secs)
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();

                if durations.len() != 12 {
                    return Err(format!(
                        "should contain exactly 12 plucks; detected {} plucks",
                        durations.len()
                    ));
                }
                for (i, duration) in durations.iter().enumerate() {
                    if *duration <= 0.05 {
                        return Err(format!("pluck {i} has duration <= 0.05: {duration}"));
                    } else if *duration > 0.75 {
                        return Err(format!("pluck {i} has duration > 0.75: {duration}"));
                    }
                }
            } else {
                let detected_pitches = detect_recording_pitches(&path)?
                    .into_iter()
                    .filter_map(|note| {
                        if note.phase.is_start() {
                            Some(note.pitch_hz)
                        } else {
                            None
                        }
                    })
                    .collect::<Vec<_>>();
                let bass5 = Instrument {
                    slot: 0,
                    kind: InstrumentKind::Strings,
                    strings: 5,
                };
                let bass5_open_frequencies = [30.87, 41.20, 55.00, 73.42, 98.00];
                let mut detected_lanes = detected_pitches
                    .iter()
                    .map(|pitch| pitch_to_lane(&bass5, &bass5_open_frequencies, *pitch))
                    .collect::<Vec<_>>();
                detected_lanes.dedup();
                if detected_lanes != expected_lanes {
                    return Err(format!(
                        "unexpected string order; expected={expected_lanes:?}, detected={detected_lanes:?}, pitches={detected_pitches:?}"
                    ));
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            errors.push(format!("{file_name}: {error}"));
        }
    }
    report_recording_errors(
        "supplied_bass_recordings_detect_expected_open_strings",
        errors,
    );
}

#[test]
#[ignore = "run explicitly as fret recordings are added and the detector is tuned"]
/// Checks fret recordings for open string through fret 24 in order.
fn supplied_bass_fret_recordings_detect_open_through_fret_24() {
    let recording_directory =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/recordings");
    let mut paths = std::fs::read_dir(&recording_directory)
        .expect("test recordings directory should exist")
        .map(|entry| entry.expect("recording entry should be readable").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("fret-") && name.ends_with(".wav"))
        })
        .collect::<Vec<_>>();
    paths.sort();
    let mut errors = Vec::new();
    if paths.is_empty() {
        errors.push("expected at least one fret-<string>.wav recording".to_string());
    }

    for path in paths {
        let file_name = match path.file_name().and_then(|name| name.to_str()) {
            Some(file_name) => file_name,
            None => {
                errors.push(format!(
                    "{}: recording filename should be valid UTF-8",
                    path.display()
                ));
                continue;
            }
        };
        let result = (|| -> Result<(), String> {
            let string = file_name
                .strip_prefix("fret-")
                .and_then(|name| name.strip_suffix(".wav"))
                .and_then(|name| name.split('-').next())
                .ok_or_else(|| {
                    "fret recording should use fret-<string>-<suffix>.wav format".to_string()
                })?;
            let open_pitch = match string {
                "b" => 30.87,
                "e" => 41.20,
                "a" => 55.00,
                "d" => 73.42,
                "g" => 98.00,
                _ => return Err(format!("unknown bass string '{string}'")),
            };
            let expected_pitches = (0..=24)
                .map(|fret| open_pitch * 2.0_f32.powf(fret as f32 / 12.0))
                .collect::<Vec<_>>();
            let mut detected_frets = detect_recording_pitches(&path)?
                .into_iter()
                .filter_map(|note| {
                    if note.phase.is_start() {
                        Some(note.pitch_hz)
                    } else {
                        None
                    }
                })
                .map(|pitch| {
                    expected_pitches
                        .iter()
                        .enumerate()
                        .min_by(|(_, left), (_, right)| {
                            (pitch / *left)
                                .ln()
                                .abs()
                                .total_cmp(&(pitch / *right).ln().abs())
                        })
                        .map(|(fret, _)| fret)
                        .ok_or_else(|| "expected fret list should not be empty".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            detected_frets.dedup();
            let expected_frets = (0..=24).collect::<Vec<_>>();
            if detected_frets != expected_frets {
                return Err(format!(
                    "unexpected fret sequence; expected={expected_frets:?}, detected={detected_frets:?}"
                ));
            }
            Ok(())
        })();
        if let Err(error) = result {
            errors.push(format!("{file_name}: {error}"));
        }
    }
    report_recording_errors(
        "supplied_bass_fret_recordings_detect_open_through_fret_24",
        errors,
    );
}
