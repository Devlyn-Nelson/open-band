use bevy::prelude::*;

#[derive(States, Default, Clone, Eq, PartialEq, Debug, Hash)]
/// Top-level screens in the application flow.
///
/// AI_CODE
pub(crate) enum AppState {
    #[default]
    Home,
    Settings,
    DeviceSelection,
    Calibration,
    LatencyCalibration,
    // \/ AI_CODE \/
    Recorder,
    // /\ AI_CODE /\
    Songs,
    /// Resolve ambiguous chart-part input assignments before tuning. AI_CODE
    ChartPlayerSetup,
    // \/ AI_CODE \/
    ChartTuningSetup,
    /// Verify the bound physical instruments before starting the song clock. AI_CODE
    ChartTuningCheck,
    // /\ AI_CODE /\
    ChartCountdown,
    ChartGameplay,
    ChartReview,
    Gameplay,
    // \/ AI_CODE \/
    Waterfall,
    // /\ AI_CODE /\
    Editor,
}
