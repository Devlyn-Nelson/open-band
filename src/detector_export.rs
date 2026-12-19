use crate::{AudioDetector, DetectorProfile, InstrumentKind, InstrumentSlot, NotePhase};
use serde::Serialize;
use std::path::Path;

/// Detector output associated with the source WAV's sample timeline. AI_CODE
#[derive(Debug, Serialize)]
pub struct DetectorReport {
    version: u8,
    source_name: String,
    instrument: String,
    sample_rate: u32,
    sample_count: u64,
    events: Vec<DetectorEvent>,
}

/// A detector event timed at emission, not at the inferred physical attack. AI_CODE
#[derive(Debug, Serialize)]
struct DetectorEvent {
    sample: u64,
    pitch_hz: f32,
    strength: f32,
    phase: &'static str,
}

/// Analyze a WAV with an explicitly selected detector configuration. AI_CODE
pub fn export(path: impl AsRef<Path>, instrument: &str) -> Result<DetectorReport, String> {
    let path = path.as_ref();
    let mut reader = hound::WavReader::open(path).map_err(|error| error.to_string())?;
    let spec = reader.spec();
    if spec.channels == 0 || spec.sample_rate == 0 {
        return Err("WAV must have channels and a nonzero sample rate".into());
    }
    let (kind, profile, frequencies) = match instrument {
        "bass" => (
            InstrumentKind::Strings,
            DetectorProfile::PerString,
            InstrumentSlot::default_for(InstrumentKind::Strings).open_frequencies(),
        ),
        "guitar" => (
            InstrumentKind::Strings,
            DetectorProfile::Polyphonic,
            Vec::new(),
        ),
        "voice" => (
            InstrumentKind::Voice,
            DetectorProfile::PerString,
            Vec::new(),
        ),
        _ => return Err("Instrument must be bass, guitar, or voice".into()),
    };
    let mut detector = AudioDetector::new(kind, &frequencies, profile, spec.sample_rate as f32);
    let mut events = Vec::new();
    let mut sample_count = 0u64;
    let mut channel_sum = 0.0f32;
    let mut channel_count = 0u16;
    let mut feed = |sample: f32| {
        channel_sum += sample;
        channel_count += 1;
        if channel_count == spec.channels {
            sample_count += 1;
            for event in detector.detect(std::iter::once(channel_sum / spec.channels as f32)) {
                events.push(DetectorEvent {
                    sample: sample_count,
                    pitch_hz: event.pitch_hz,
                    strength: event.strength,
                    phase: match event.phase {
                        NotePhase::Start => "start",
                        NotePhase::Sustain => "sustain",
                        NotePhase::End => "end",
                    },
                });
            }
            channel_sum = 0.0;
            channel_count = 0;
        }
    };
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for sample in reader.samples::<f32>() {
                let sample = sample.map_err(|error| error.to_string())?;
                if !sample.is_finite() {
                    return Err("WAV contains a non-finite sample".into());
                }
                feed(sample);
            }
        }
        hound::SampleFormat::Int => {
            let scale = 2.0f32.powi(i32::from(spec.bits_per_sample) - 1);
            for sample in reader.samples::<i32>() {
                feed(sample.map_err(|error| error.to_string())? as f32 / scale);
            }
        }
    }
    if channel_count != 0 {
        return Err("WAV ends in an incomplete sample frame".into());
    }
    Ok(DetectorReport {
        version: 1,
        source_name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        instrument: instrument.into(),
        sample_rate: spec.sample_rate,
        sample_count,
        events,
    })
}

#[test]
/// Silence produces no detector events and retains its exact frame count. AI_CODE
fn silent_stereo_wav_preserves_timeline() {
    let path = std::env::temp_dir().join(format!("open-band-export-{}.wav", std::process::id()));
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..10_000 {
        writer.write_sample(0i16).unwrap();
    }
    writer.finalize().unwrap();
    let report = export(&path, "bass").unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(report.sample_count, 5_000);
    assert_eq!(report.sample_rate, 44_100);
    assert!(report.events.is_empty());
}

#[test]
/// A voiced tone produces a start event after the tone begins. AI_CODE
fn voiced_tone_exports_detector_emission_time() {
    let path = std::env::temp_dir().join(format!("open-band-tone-{}.wav", std::process::id()));
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44_100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for index in 0..22_050 {
        let value = if index < 4_410 {
            0.0
        } else {
            (std::f32::consts::TAU * 220.0 * index as f32 / 44_100.0).sin() * 0.4
        };
        writer
            .write_sample((value * i16::MAX as f32) as i16)
            .unwrap();
    }
    writer.finalize().unwrap();
    let report = export(&path, "voice").unwrap();
    std::fs::remove_file(path).unwrap();
    let start = report
        .events
        .iter()
        .find(|event| event.phase == "start")
        .expect("tone should be detected");
    assert!(start.sample > 4_410 && start.sample <= report.sample_count);
    assert!((start.pitch_hz - 220.0).abs() < 5.0);
}
