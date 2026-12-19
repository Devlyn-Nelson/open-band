use super::*;

/// One physical string awaiting a stable open-string measurement. AI_CODE
#[derive(Debug)]
struct StringCheck {
    slot: usize,
    label: String,
    expected_hz: f32,
    passed: bool,
    stable_since: Option<f32>,
    last_seen: f32,
    cents: Option<f32>,
}

/// Per-song tuning evidence; never reused across songs or physical preset changes. AI_CODE
#[derive(Resource, Default)]
pub(crate) struct TuningCheck {
    strings: Vec<StringCheck>,
}

impl TuningCheck {
    /// Check every string once per bound physical input, in configured string order. AI_CODE
    pub(super) fn from_performance(performance: &Performance, slots: &[InstrumentSlot]) -> Self {
        let mut strings = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for binding in performance
            .binding_report
            .iter()
            .flat_map(|report| &report.bindings)
        {
            let Some(slot) = slots.get(binding.slot_index) else {
                continue;
            };
            if slot.kind != InstrumentKind::Strings
                || slot.device.as_deref() == Some(DEBUG_KEYBOARD_DEVICE)
                || !seen.insert(binding.slot_index)
            {
                continue;
            }
            if let Some(tuning) = &binding.runtime_tuning {
                for (index, expected_hz) in tuning
                    .open_frequencies()
                    .unwrap_or_default()
                    .into_iter()
                    .enumerate()
                {
                    strings.push(StringCheck {
                        slot: binding.slot_index,
                        label: format!(
                            "Input {} / string {}: {}",
                            binding.slot_index + 1,
                            index + 1,
                            tuning.strings[index]
                        ),
                        expected_hz,
                        passed: false,
                        stable_since: None,
                        last_seen: 0.0,
                        cents: None,
                    });
                }
            }
        }
        Self { strings }
    }

    /// Ignore other inputs and reject unstable, stale, octave-wrong, or ended pitches. AI_CODE
    fn observe(&mut self, slot: usize, pitch: f32, phase: NotePhase, now: f32) {
        let Some(check) = self
            .strings
            .iter_mut()
            .find(|check| check.slot == slot && !check.passed)
        else {
            return;
        };
        let cents = cents_error(pitch, check.expected_hz);
        check.cents = cents.is_finite().then_some(cents);
        if phase == NotePhase::End || !cents.is_finite() || cents.abs() > 15.0 {
            check.stable_since = None;
            return;
        }
        if now - check.last_seen > 0.3 {
            check.stable_since = None;
        }
        check.last_seen = now;
        let since = *check.stable_since.get_or_insert(now);
        check.passed = now - since >= 0.6;
    }

    /// Empty checks (drums, vocals, or software keyboard only) proceed immediately. AI_CODE
    pub(super) fn ready(&self) -> bool {
        self.strings.iter().all(|check| check.passed)
    }
}

/// Spawn the physical tuning gate and discard events queued before entry. AI_CODE
pub(crate) fn setup_chart_tuning_check(mut commands: Commands, stream: Res<InstrumentStream>) {
    if let Ok(events) = stream.events.lock() {
        while events.try_recv().is_ok() {}
    }
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(22.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(32.0),
            left: Val::Px(40.0),
            ..default()
        },
        ChartEntity,
    ));
}

/// Advance after verification or explicit override; Back returns to song selection. AI_CODE
pub(crate) fn chart_tuning_check_system(
    mut navigation: MessageReader<InletEvent<NavigationMessage>>,
    stream: Res<InstrumentStream>,
    time: Res<Time>,
    mut check: ResMut<TuningCheck>,
    mut session: ResMut<ChartSession>,
    mut next_state: ResMut<NextState<AppState>>,
    mut text: Query<&mut Text, With<ChartEntity>>,
) {
    // \/ AI_CODE \/
    let actions = navigation
        .read()
        .map(|event| &event.kind)
        .collect::<Vec<_>>();
    if actions
        .iter()
        .any(|action| **action == NavigationMessage::Back)
    {
        next_state.set(AppState::Songs);
        return;
    }
    if actions
        .iter()
        .any(|action| **action == NavigationMessage::Select)
    {
        session.started_at = time.elapsed_secs() + 5.0;
        next_state.set(AppState::ChartCountdown);
        return;
    }
    // /\ AI_CODE /\
    if let Ok(events) = stream.events.lock() {
        for event in events
            .try_iter()
            .filter(|event| event.instrument.kind == InstrumentKind::Strings)
        {
            check.observe(
                event.instrument.slot,
                event.note.pitch_note(),
                event.phase,
                time.elapsed_secs(),
            );
        }
    }
    if check.ready() {
        session.started_at = time.elapsed_secs() + 5.0;
        next_state.set(AppState::ChartCountdown);
    }
    if let Ok(mut text) = text.single_mut() {
        let lines = check
            .strings
            .iter()
            .map(|string| {
                let status = if string.passed {
                    "IN TUNE".into()
                } else {
                    string
                        .cents
                        .map(|cents| format!("{cents:+.0} cents"))
                        .unwrap_or_else(|| "WAITING".into())
                };
                format!("{}  {status}", string.label)
            })
            .collect::<Vec<_>>()
            .join("\n");
        // \/ AI_CODE \/
        **text = format!(
            "TUNING CHECK  //  {}\n\n{lines}\n\nEnter: continue without verification    Esc: songs",
            session.chart.title
        );
        // /\ AI_CODE /\
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A different input, detuning, an octave error, and stale evidence cannot pass. AI_CODE
    #[test]
    fn physical_tuning_requires_stable_correct_pitch() {
        let mut check = TuningCheck {
            strings: vec![StringCheck {
                slot: 2,
                label: "E1".into(),
                expected_hz: 41.2,
                passed: false,
                stable_since: None,
                last_seen: 0.0,
                cents: None,
            }],
        };
        check.observe(0, 41.2, NotePhase::Start, 0.0);
        check.observe(2, 82.4, NotePhase::Start, 0.0);
        assert!(!check.ready());
        check.observe(2, 41.2, NotePhase::Start, 1.0);
        check.observe(2, 41.2, NotePhase::Sustain, 2.0);
        assert!(!check.ready());
        for moment in [2.2, 2.4, 2.7] {
            check.observe(2, 41.2, NotePhase::Sustain, moment);
        }
        assert!(check.ready());
        assert!(TuningCheck::default().ready());
    }

    /// Manual continuation starts a fresh count-in without passing strings; Back takes priority. AI_CODE
    #[test]
    fn tuning_check_can_continue_without_verifying_or_return_to_songs() {
        for cancel in [false, true] {
            let mut app = App::new();
            app.add_plugins(bevy::state::app::StatesPlugin)
                .insert_state(AppState::ChartTuningCheck)
                .add_message::<InletEvent<NavigationMessage>>()
                .add_systems(
                    Update,
                    chart_tuning_check_system.run_if(in_state(AppState::ChartTuningCheck)),
                );
            let chart: Chart = serde_json::from_str(
                r#"{
                "version": 1, "title": "Test", "resolution": 960,
                "tempo_map": [{"start": 0, "bpm": 120.0}],
                "time_signature_map": [{"start": 0, "numerator": 4, "denominator": 4}],
                "tracks": []
            }"#,
            )
            .unwrap();
            app.insert_resource(Time::<()>::default());
            app.insert_resource(InstrumentStream::test_stub());
            app.insert_resource(ChartSession {
                chart,
                started_at: 1.0,
                tuning_choice: TuningSetupChoice::KeepCurrent,
                runtime_performance: Err(vec![]),
            });
            app.insert_resource(TuningCheck {
                strings: vec![StringCheck {
                    slot: 0,
                    label: "E1".into(),
                    expected_hz: 41.2,
                    passed: false,
                    stable_since: None,
                    last_seen: 0.0,
                    cents: None,
                }],
            });
            app.world_mut().spawn((Text::new(""), ChartEntity));
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_secs(8));
            app.update();
            let display = app
                .world_mut()
                .query_filtered::<&Text, With<ChartEntity>>()
                .single(app.world())
                .unwrap();
            assert!(display.0.contains("Enter: continue without verification"));
            app.world_mut().write_message(InletEvent {
                player: 0,
                kind: NavigationMessage::Select,
                data: inlet::TriggerValue::Pressed(true),
                duration: std::time::Duration::ZERO,
            });
            if cancel {
                app.world_mut().write_message(InletEvent {
                    player: 0,
                    kind: NavigationMessage::Back,
                    data: inlet::TriggerValue::Pressed(true),
                    duration: std::time::Duration::ZERO,
                });
            }
            app.update();
            assert!(!app.world().resource::<TuningCheck>().ready());
            assert_eq!(
                app.world().resource::<ChartSession>().started_at,
                if cancel { 1.0 } else { 13.0 }
            );
            app.update();
            assert_eq!(
                *app.world().resource::<State<AppState>>().get(),
                if cancel {
                    AppState::Songs
                } else {
                    AppState::ChartCountdown
                }
            );
        }
    }
}
