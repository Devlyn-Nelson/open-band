use bevy::prelude::*;
use cpal::traits::{DeviceTrait, HostTrait};
use midir::MidiInput;
use rustfft::{FftPlanner, num_complex::Complex};
use std::sync::Mutex;
use std::sync::mpsc;

mod app;
mod audio;
mod input;
mod model;
mod notation;
// \/ AI_CODE \/
mod performance;
// /\ AI_CODE /\
mod screens;
mod settings;

// \/ AI_CODE \/
#[cfg(feature = "developer-tools")]
pub mod detector_export;
// /\ AI_CODE /\

use app::*;
use audio::*;
use input::*;
use model::*;
use notation::*;
// \/ AI_CODE \/
#[allow(unused_imports)]
use performance::*;
// /\ AI_CODE /\
use screens::*;
use settings::*;

/// Build and run the Open Band application.
pub fn run() {
    app::run();
}
