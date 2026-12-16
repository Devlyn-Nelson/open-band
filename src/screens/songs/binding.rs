use super::*;

/// Explicit player choices when automatic runtime binding cannot identify every part. AI_CODE
#[derive(Resource)]
pub(crate) struct PlayerSetup {
    chart: Chart,
    choices: Vec<Option<usize>>,
    selected: usize,
    notice: String,
}

/// Let multi-part songs select their active players, including parts that will not be played. AI_CODE
pub(super) fn request(
    chart: &Chart,
    slots: &[InstrumentSlot],
    commands: &mut Commands,
) -> Result<bool, Vec<String>> {
    let performance = compile_performance_with_tuning_conversion(
        chart,
        PerformanceOptions::default(),
        slots,
        &[],
        TuningConversionOptions::default(),
    )?;
    let Some(report) = performance.binding_report else {
        return Ok(false);
    };
    if report.is_ready() && chart.tracks.len() <= 1 {
        return Ok(false);
    }
    let mut choices = vec![None; chart.tracks.len()];
    for binding in report.bindings {
        choices[binding.track_index] = Some(binding.slot_index);
    }
    commands.insert_resource(PlayerSetup {
        chart: chart.clone(),
        choices,
        selected: 0,
        notice: String::new(),
    });
    Ok(true)
}

/// Spawn a screen-owned player assignment menu. AI_CODE
pub(crate) fn setup_chart_players(mut commands: Commands) {
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(22.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(40.0),
            top: Val::Px(32.0),
            ..default()
        },
        ChartEntity,
    ));
}

/// Cycle kind-compatible inputs; compiler validation still rejects incompatible or shared slots. AI_CODE
pub(crate) fn chart_players_system(
    mut navigation: MessageReader<InletEvent<NavigationMessage>>,
    mut setup: ResMut<PlayerSetup>,
    selection: Res<DeviceSelection>,
    mut commands: Commands,
    time: Res<Time>,
    mut next_state: ResMut<NextState<AppState>>,
    mut text: Query<&mut Text, With<ChartEntity>>,
) {
    for event in navigation.read() {
        let count = setup.chart.tracks.len();
        if count == 0 {
            continue;
        }
        match event.kind {
            NavigationMessage::Back => {
                next_state.set(AppState::Songs);
                return;
            }
            NavigationMessage::Up => setup.selected = (setup.selected + count - 1) % count,
            NavigationMessage::Down => setup.selected = (setup.selected + 1) % count,
            NavigationMessage::Left | NavigationMessage::Right => {
                let selected = setup.selected;
                let mut candidates = vec![None];
                candidates.extend(
                    selection
                        .slots
                        .iter()
                        .enumerate()
                        .filter(|(_, slot)| slot.kind == setup.chart.tracks[selected].kind)
                        .map(|(index, _)| Some(index)),
                );
                if !candidates.is_empty() {
                    let current = candidates
                        .iter()
                        .position(|slot| *slot == setup.choices[selected]);
                    let index = match (current, event.kind == NavigationMessage::Left) {
                        (Some(index), true) => (index + candidates.len() - 1) % candidates.len(),
                        (Some(index), false) => (index + 1) % candidates.len(),
                        _ => 0,
                    };
                    setup.choices[selected] = candidates[index];
                }
            }
            NavigationMessage::Select => {
                if setup.choices.iter().all(Option::is_none) {
                    setup.notice =
                        "Select at least one part and assign its input. Other parts can remain Not playing."
                            .into();
                    continue;
                }
                let overrides = setup
                    .choices
                    .iter()
                    .enumerate()
                    .filter_map(|(track_index, slot)| {
                        slot.map(|slot_index| TrackBindingOverride {
                            track_index,
                            slot_index,
                        })
                    })
                    .collect::<Vec<_>>();
                match prepare_chart(
                    setup.chart.clone(),
                    &selection,
                    &overrides,
                    &mut commands,
                    &mut next_state,
                    &time,
                ) {
                    Ok(()) => return,
                    Err(errors) => setup.notice = errors.join("\n"),
                }
            }
            _ => {}
        }
    }
    if let Ok(mut text) = text.single_mut() {
        let lines = setup
            .chart
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let input = setup.choices[index]
                    .and_then(|slot| {
                        selection
                            .slots
                            .get(slot)
                            .map(|input| format!("P{} {}", slot + 1, input.label()))
                    })
                    .unwrap_or_else(|| "Not playing".into());
                format!(
                    "{} {}  [{}]",
                    if index == setup.selected { ">" } else { " " },
                    track.name,
                    input
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        **text = format!(
            "PLAYERS  //  {}\n\n{lines}\n\n{}",
            setup.chart.title, setup.notice
        );
    }
}
