pub(crate) mod detector;
pub(crate) use detector::*;

pub(crate) const LANES: usize = 5;

pub(crate) const LOG_PITCH_MIN_HZ: f32 = 30.0;
pub(crate) const LOG_PITCH_MAX_HZ: f32 = 1400.0;
pub(crate) const LOG_PITCH_BIN_COUNT: usize = 200;

/// Magnitudes for one complete detector window on a fixed log-pitch grid.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SpectrumFrame {
    pub(crate) slot: usize,
    pub(crate) sample_rate: f32,
    pub(crate) bins: Vec<f32>,
}

/// Internal state captured by one of the instrument detector implementations.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum DetectorSnapshot {
    Mono(MonoSnapshot),
    Poly(PolySnapshot),
    Bass(BassSnapshot),
}

/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MonoSnapshot {
    pub(crate) level: f32,
    pub(crate) average: f32,
    pub(crate) noise_floor: f32,
    pub(crate) yin_pitch_hz: Option<f32>,
    pub(crate) yin_confidence: f32,
    pub(crate) pending_pitch_hz: Option<f32>,
    pub(crate) pending_count: usize,
    pub(crate) active_pitch_hz: Option<f32>,
}

/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PolySnapshot {
    pub(crate) level: f32,
    pub(crate) noise_floor: f32,
    pub(crate) peak_threshold: f32,
    pub(crate) peaks: Vec<(f32, f32)>,
    pub(crate) tracks: Vec<(f32, f32, usize)>,
}

/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BassSnapshot {
    pub(crate) mono: MonoSnapshot,
    pub(crate) level: f32,
    pub(crate) per_string: Vec<(f32, f32, f32, f32)>,
    pub(crate) active_lane: Option<usize>,
    pub(crate) pending_lane: Option<usize>,
    pub(crate) pending_count: usize,
}

/// Diagnostic frame combining the spectrum and detector internals for a single slot.
///
/// AI_CODE
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DiagnosticFrame {
    pub(crate) slot: usize,
    pub(crate) spectrum: SpectrumFrame,
    pub(crate) snapshot: DetectorSnapshot,
}

/// Converts a fixed log-pitch bin index into its frequency in Hz.
///
/// AI_CODE
pub(crate) fn bin_to_hz(bin: usize, bin_count: usize) -> f32 {
    if bin_count <= 1 {
        return LOG_PITCH_MIN_HZ;
    }
    let position = (bin as f32 / (bin_count - 1) as f32).clamp(0.0, 1.0);
    LOG_PITCH_MIN_HZ * (LOG_PITCH_MAX_HZ / LOG_PITCH_MIN_HZ).powf(position)
}

/// Converts a frequency to the nearest fixed log-pitch bin.
///
/// AI_CODE
pub(crate) fn hz_to_bin(frequency_hz: f32, bin_count: usize) -> usize {
    if bin_count <= 1 {
        return 0;
    }
    let normalized = ((frequency_hz / LOG_PITCH_MIN_HZ).ln()
        / (LOG_PITCH_MAX_HZ / LOG_PITCH_MIN_HZ).ln())
    .clamp(0.0, 1.0);
    (normalized * (bin_count - 1) as f32).round() as usize
}

/// Resamples linear FFT magnitudes onto a fixed 30 Hz to 1400 Hz log-pitch grid.
///
/// AI_CODE
pub(crate) fn log_pitch_bins(magnitudes: &[f32], sample_rate: f32, fft_size: usize) -> Vec<f32> {
    if magnitudes.is_empty() || sample_rate <= 0.0 || fft_size <= 1 {
        return vec![0.0; LOG_PITCH_BIN_COUNT];
    }
    (0..LOG_PITCH_BIN_COUNT)
        .map(|bin| {
            let frequency = bin_to_hz(bin, LOG_PITCH_BIN_COUNT);
            let position = frequency * fft_size as f32 / sample_rate;
            let lower = position.floor() as usize;
            let upper = position
                .ceil()
                .min(magnitudes.len().saturating_sub(1) as f32) as usize;
            let lower = lower.min(magnitudes.len().saturating_sub(1));
            if lower == upper {
                magnitudes[lower]
            } else {
                let fraction = position - lower as f32;
                magnitudes[lower] * (1.0 - fraction) + magnitudes[upper] * fraction
            }
        })
        .collect()
}

use super::InstrumentKind;
#[cfg(test)]
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
/// A configured instrument input: which slot it came from, its kind, and (for `Strings`)
/// its string count. Any number of slots of any kind may be configured at once.
///
/// AI_CODE
pub(crate) struct Instrument {
    pub(crate) slot: usize,
    pub(crate) kind: InstrumentKind,
    pub(crate) strings: u8,
}

/// AI_CODE
#[derive(Clone, Copy, Debug)]
pub enum NoteData {
    Midi(u8),
    Pitch(f32),
}

/// AI_CODE
impl NoteData {
    /// Returns the stored MIDI note, or converts a frequency to its nearest MIDI note.
    ///
    /// The conversion uses A4 as the reference: 440 Hz is MIDI note 69. Each octave
    /// contains 12 semitones, so `log2(frequency / 440)` gives the octave offset from
    /// A4; multiplying by 12 converts that offset to semitones. The result is rounded
    /// to the nearest semitone and clamped to MIDI's 0–127 note range.
    ///
    /// AI_CODE
    pub fn midi_note(self) -> u8 {
        match self {
            Self::Midi(note) => note,
            Self::Pitch(frequency_hz) => (69.0 + 12.0 * (frequency_hz / 440.0).log2())
                .round()
                .clamp(0.0, 127.0) as u8,
        }
    }

    /// Returns the stored frequency in Hz, or converts a MIDI note to its frequency.
    ///
    /// The conversion uses A4 as the reference: MIDI note 69 is 440 Hz. Dividing the
    /// note offset from 69 by 12 converts semitone distance to octaves; raising 2 to
    /// that power scales the reference frequency by the corresponding octave ratio.
    ///
    /// AI_CODE
    pub fn pitch_note(self) -> f32 {
        match self {
            Self::Midi(note) => 440.0 * 2.0_f32.powf((note as f32 - 69.0) / 12.0),
            Self::Pitch(frequency_hz) => frequency_hz,
        }
    }
}

#[test]
fn note_data_converts_pitch_to_nearest_midi_note() {
    assert_eq!(NoteData::Midi(60).midi_note(), 60);
    assert_eq!(NoteData::Pitch(440.0).midi_note(), 69);
    assert_eq!(NoteData::Pitch(466.16).midi_note(), 70);
    assert!((NoteData::Midi(69).pitch_note() - 440.0).abs() < 0.001);
    assert_eq!(NoteData::Pitch(123.45).pitch_note(), 123.45);
}

#[test]
/// Keeps log-pitch binning monotonic and places a 110 Hz sine on the A2 row.
fn log_pitch_binning_is_monotonic_and_finds_a2() {
    let sample_rate = 44_100.0;
    let samples = (0..4096)
        .map(|index| (TAU * 110.0 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();
    let (fft_size, magnitudes) = magnitude_spectrum(&samples, sample_rate);
    let bins = log_pitch_bins(&magnitudes, sample_rate, fft_size);
    assert_eq!(bins.len(), LOG_PITCH_BIN_COUNT);
    assert!(bin_to_hz(1, LOG_PITCH_BIN_COUNT) > bin_to_hz(0, LOG_PITCH_BIN_COUNT));
    assert!(bin_to_hz(LOG_PITCH_BIN_COUNT - 1, LOG_PITCH_BIN_COUNT) > 1399.0);
    let peak_bin = bins
        .iter()
        .enumerate()
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
        .map(|(bin, _)| bin)
        .expect("the sine should produce a spectrum peak");
    assert!(
        (bin_to_hz(peak_bin, LOG_PITCH_BIN_COUNT) - 110.0).abs() < 8.0,
        "peak bin frequency: {}",
        bin_to_hz(peak_bin, LOG_PITCH_BIN_COUNT)
    );
}

#[derive(Clone, Copy, Debug)]
/// Normalized input event sent from an audio or MIDI callback to Bevy.
///
/// AI_CODE
pub struct InstrumentEvent {
    pub instrument: Instrument,
    pub strength: f32,
    pub note: NoteData,
    pub noise_floor: f32,
    pub phase: NotePhase,
    pub duration_secs: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotePhase {
    Start,
    Sustain,
    End,
}

impl NotePhase {
    pub fn is_start(self) -> bool {
        self == Self::Start
    }
    pub fn is_sustain(self) -> bool {
        self == Self::Sustain
    }
    pub fn is_end(self) -> bool {
        self == Self::End
    }
}

/// AI_CODE
pub struct DetectedNote {
    pub(crate) pitch_hz: f32,
    pub(crate) strength: f32,
    pub(crate) noise_floor: f32,
    pub(crate) phase: NotePhase,
    pub(crate) duration_secs: f32,
}

/// Confidence at or above this level (0..1, 1.0 is a perfectly periodic window)
/// is treated as a "confident hit" that can register without a loud attack transient.
pub(crate) const CONFIDENT_PITCH_THRESHOLD: f32 = 0.75;

/// Estimate a fundamental frequency with a normalized YIN-style period search.
///
/// AI_CODE
pub fn estimate_pitch(samples: &[f32], sample_rate: f32) -> Option<f32> {
    estimate_pitch_in_range(samples, sample_rate, 30.0, 1400.0)
}

/// AI_CODE
pub fn estimate_pitch_in_range(
    samples: &[f32],
    sample_rate: f32,
    min_pitch_hz: f32,
    max_pitch_hz: f32,
) -> Option<f32> {
    estimate_pitch_with_confidence(samples, sample_rate, min_pitch_hz, max_pitch_hz)
        .map(|(pitch_hz, _)| pitch_hz)
}

#[test]
/// Keeps the same pitch stable when its amplitude changes.
fn pitch_estimation_is_stable_across_signal_strengths() {
    let sample_rate = 44_100.0;
    let pitches = [0.15, 0.9].map(|amplitude| {
        let samples = (0..4096)
            .map(|index| amplitude * (TAU * 55.0 * index as f32 / sample_rate).sin())
            .collect::<Vec<_>>();
        estimate_pitch(&samples, sample_rate).expect("a clear bass tone should be detected")
    });

    assert!(
        (pitches[0] - 55.0).abs() < 1.0,
        "quiet pitch: {}",
        pitches[0]
    );
    assert!(
        (pitches[1] - 55.0).abs() < 1.0,
        "loud pitch: {}",
        pitches[1]
    );
    assert!(
        (pitches[0] - pitches[1]).abs() < 0.5,
        "pitch drift: {pitches:?}"
    );
}

#[test]
/// Confirms that each bass open string owns a distinct lane.
fn pitch_estimation_detects_five_string_low_b() {
    let sample_rate = 44_100.0;
    let samples = (0..4096)
        .map(|index| (TAU * 30.87 * index as f32 / sample_rate).sin())
        .collect::<Vec<_>>();

    let pitch = estimate_pitch(&samples, sample_rate).expect("low B should be detected");
    assert!((pitch - 30.87).abs() < 0.75, "detected pitch: {pitch}");
}

#[test]
/// Confirms the bass fundamental estimator covers every five-string open note.
fn pitch_estimation_detects_all_five_string_open_notes() {
    let sample_rate = 44_100.0;
    for expected in [30.87, 41.20, 55.00, 73.42, 98.00] {
        let samples = (0..4096)
            .map(|index| (TAU * expected * index as f32 / sample_rate).sin())
            .collect::<Vec<_>>();
        let detected = estimate_pitch(&samples, sample_rate)
            .expect("each five-string open note should be detected");
        assert!(
            (detected - expected).abs() < 1.0,
            "expected={expected}, detected={detected}"
        );
    }
}

/// Estimate a fundamental frequency along with a 0..1 confidence score, where
/// 1.0 means the window was nearly perfectly periodic at the chosen lag.
///
/// AI_CODE
pub(crate) fn estimate_pitch_with_confidence(
    samples: &[f32],
    sample_rate: f32,
    min_pitch_hz: f32,
    max_pitch_hz: f32,
) -> Option<(f32, f32)> {
    // Estimate the fundamental period with a normalized difference function.
    if samples.len() < 256 || sample_rate <= 0.0 {
        return None;
    }

    let mean = samples.iter().sum::<f32>() / samples.len() as f32;
    let centered = samples
        .iter()
        .map(|sample| sample - mean)
        .collect::<Vec<_>>();
    let min_lag = (sample_rate / max_pitch_hz).floor().max(2.0) as usize;
    let max_lag = (sample_rate / min_pitch_hz).ceil() as usize;
    if max_lag >= centered.len() {
        return None;
    }

    // YIN's cumulative difference function finds the first strong period,
    // which avoids mistaking a strong harmonic for the fundamental.
    let mut difference = vec![0.0; max_lag + 1];
    for lag in min_lag..=max_lag {
        difference[lag] = centered[..centered.len() - lag]
            .iter()
            .zip(&centered[lag..])
            .map(|(left, right)| {
                let delta = left - right;
                delta * delta
            })
            .sum();
    }

    // Normalize every lag up front so both the early-exit search and the
    // low-confidence fallback compare on the same (scale-invariant) footing.
    let mut running_sum = 0.0;
    let mut normalized = vec![1.0; max_lag + 1];
    for lag in min_lag..=max_lag {
        running_sum += difference[lag];
        normalized[lag] = difference[lag] * lag as f32 / running_sum.max(f32::EPSILON);
    }

    let mut best_lag = None;
    for lag in min_lag..=max_lag {
        if normalized[lag] < 0.18 && (lag == max_lag || normalized[lag] <= normalized[lag + 1]) {
            best_lag = Some(lag);
            break;
        }
    }
    let lag = best_lag.or_else(|| {
        (min_lag..=max_lag).min_by(|left, right| normalized[*left].total_cmp(&normalized[*right]))
    })?;
    let confidence = (1.0 - normalized[lag]).clamp(0.0, 1.0);

    let refined_lag = if lag > min_lag && lag < max_lag {
        let previous = difference[lag - 1];
        let current = difference[lag];
        let next = difference[lag + 1];
        let denominator = previous - 2.0 * current + next;
        if denominator.abs() > f32::EPSILON {
            lag as f32 + 0.5 * (previous - next) / denominator
        } else {
            lag as f32
        }
    } else {
        lag as f32
    };
    let pitch_hz = sample_rate / refined_lag;
    (min_pitch_hz..=max_pitch_hz)
        .contains(&pitch_hz)
        .then_some((pitch_hz, confidence))
}

/// Convert an instrument pitch into its gameplay lane. `open_frequencies` is the
/// instrument's actual configured tuning (ignored for `Percussion`/`Voice`).
///
/// AI_CODE
pub(crate) fn pitch_to_lane(
    instrument: &Instrument,
    open_frequencies: &[f32],
    pitch_hz: f32,
) -> usize {
    match instrument.kind {
        InstrumentKind::Percussion => 0,
        InstrumentKind::Voice => {
            let (low, high) = (80.0_f32, 1200.0_f32);
            let normalized = ((pitch_hz / low).ln() / (high / low).ln()).clamp(0.0, 0.999);
            (normalized * LANES as f32) as usize
        }
        InstrumentKind::Strings => string_lane(open_frequencies, pitch_hz),
    }
}

/// Map a string-instrument pitch to the nearest lane in its actual configured tuning.
///
/// AI_CODE
pub(crate) fn string_lane(open_frequencies: &[f32], pitch_hz: f32) -> usize {
    open_frequencies
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| {
            (pitch_hz / **left)
                .ln()
                .abs()
                .total_cmp(&(pitch_hz / **right).ln().abs())
        })
        .map_or(0, |(lane, _)| lane.min(LANES - 1))
}

#[test]
/// Confirms four- and five-string open-note lane assignments.
fn bass_open_strings_map_to_their_string_lanes() {
    let five_string_open_notes = [30.87, 41.20, 55.00, 73.42, 98.00];
    for (lane, pitch) in five_string_open_notes.into_iter().enumerate() {
        assert_eq!(string_lane(&five_string_open_notes, pitch), lane);
    }

    let four_string_open_notes = [41.20, 55.00, 73.42, 98.00];
    for (lane, pitch) in four_string_open_notes.into_iter().enumerate() {
        assert_eq!(string_lane(&four_string_open_notes, pitch), lane);
    }
}

#[test]
/// Documents the physical-string lanes used for instrument navigation.
fn instrument_navigation_string_mapping() {
    let five_string_open_notes = [30.87, 41.20, 55.00, 73.42, 98.00];
    assert_eq!(string_lane(&five_string_open_notes, 98.0), 4);
    assert_eq!(string_lane(&five_string_open_notes, 73.42), 3);
    assert_eq!(string_lane(&five_string_open_notes, 55.0), 2);
    assert_eq!(string_lane(&five_string_open_notes, 41.20), 1);
}
