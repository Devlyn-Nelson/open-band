use std::time::Duration;

use bevy::{
    app::{App, Plugin, Startup, Update},
    ecs::{
        component::Component,
        message::{MessageReader, MessageWriter, Messages},
        query::QueryFilter,
        schedule::IntoScheduleConfigs,
        system::{Commands, Query, Res, ResMut},
    },
    input::{ButtonInput, gamepad::GamepadButton, keyboard::KeyCode, mouse::MouseButton},
    state::state::{EnterSchedules, State, StateTransition, StateTransitionEvent},
    text::TextLayoutInfo,
    time::Time,
    ui::{RelativeCursorPosition, widget::Text},
};
use inlet::{InletEvent, InputBindings, InputManagementPlugin, button::ButtonEventBinding};

use crate::{
    app::AppState,
    audio::pitch_to_lane,
    input::InstrumentStream,
    model::InstrumentKind,
    screens::{DeviceSelection, LatencyCalibration, PersistentSettings},
};

/// AI_CODE
pub(crate) fn system_record_latency_tap(
    latency: &mut Option<ResMut<LatencyCalibration>>,
    time: &Time,
) {
    let Some(latency) = latency.as_mut() else {
        return;
    };
    let beat = (time.elapsed_secs() - latency.started_at) % 0.5;
    let offset = if beat > 0.25 { beat - 0.5 } else { beat };
    let offset_ms = offset * 1000.0;
    latency.best_ms = Some(
        latency
            .best_ms
            .map_or(offset_ms.abs(), |best| best.min(offset_ms.abs())),
    );
    latency.attempts += 1;
}

/// Mouse interaction state for a line-based text menu.
///
/// The owning screen keeps `lines` in sync with its rendered text (each entry maps one
/// rendered text line to the menu option it represents), while [`system_menu_mouse`]
/// fills in the hover and click results every frame. Input systems read `entered` to move
/// their selection with the cursor and `clicked` to activate an option.
///
/// AI_CODE
#[derive(Component, Default)]
pub(crate) struct MenuMouse {
    /// Maps each rendered text line to the selectable option it represents.
    lines: Vec<Option<usize>>,
    /// Option currently under the cursor.
    hovered: Option<usize>,
    /// Option the cursor moved onto this frame.
    pub(crate) entered: Option<usize>,
    /// Option clicked with the left mouse button this frame.
    pub(crate) clicked: Option<usize>,
}

impl MenuMouse {
    /// Mouse-interaction components for a menu text entity whose options occupy `count`
    /// consecutive text lines starting at `first_line`.
    ///
    /// AI_CODE
    pub(crate) fn block_bundle(
        first_line: usize,
        count: usize,
    ) -> (MenuMouse, RelativeCursorPosition) {
        let mut menu = Self::default();
        menu.set_block(first_line, count);
        (menu, RelativeCursorPosition::default())
    }

    /// Mouse-interaction components for a menu whose option map is maintained by its
    /// display system through [`MenuMouse::set_block`] or [`MenuMouse::set_lines`].
    ///
    /// AI_CODE
    pub(crate) fn bundle() -> (MenuMouse, RelativeCursorPosition) {
        (Self::default(), RelativeCursorPosition::default())
    }

    /// Replace the line map with `count` consecutive options starting at `first_line`.
    ///
    /// AI_CODE
    pub(crate) fn set_block(&mut self, first_line: usize, count: usize) {
        self.set_lines(
            (0..first_line + count)
                .map(|line| line.checked_sub(first_line))
                .collect(),
        );
    }

    /// Replace the per-line option map; lines beyond the map are not selectable.
    ///
    /// AI_CODE
    pub(crate) fn set_lines(&mut self, lines: Vec<Option<usize>>) {
        if self.lines != lines {
            self.lines = lines;
        }
    }
}

/// The option under a cursor at `normalized_y` (-0.5 at the top edge of the menu node,
/// 0.5 at the bottom) for a menu rendered as `line_count` equal-height text lines.
///
/// AI_CODE
fn option_under_cursor(
    lines: &[Option<usize>],
    normalized_y: f32,
    line_count: usize,
) -> Option<usize> {
    if line_count == 0 {
        return None;
    }
    let line = ((normalized_y + 0.5) * line_count as f32).floor();
    if line < 0.0 || line >= line_count as f32 {
        return None;
    }
    lines.get(line as usize).copied().flatten()
}

/// The (entered, clicked) option indices of a screen's single mouse-interactive menu.
///
/// AI_CODE
pub(crate) fn menu_mouse_state<F: QueryFilter>(
    query: &Query<&MenuMouse, F>,
) -> (Option<usize>, Option<usize>) {
    query
        .single()
        .map(|menu| (menu.entered, menu.clicked))
        .unwrap_or((None, None))
}

/// Update hover and click state for every mouse-interactive text menu.
///
/// Hit testing assumes equal-height lines, so a menu whose text soft-wraps is skipped by
/// comparing the laid-out line count against the newline count of its source string.
///
/// AI_CODE
pub(crate) fn system_menu_mouse(
    mouse: Res<ButtonInput<MouseButton>>,
    mut menus: Query<(
        &Text,
        &TextLayoutInfo,
        &RelativeCursorPosition,
        &mut MenuMouse,
    )>,
) {
    for (text, layout, cursor, mut menu) in &mut menus {
        let line_count = text.split('\n').count();
        let laid_out_lines = layout
            .glyphs
            .iter()
            .map(|glyph| glyph.line_index as usize + 1)
            .max()
            .unwrap_or(0);
        let hovered = cursor
            .normalized
            .filter(|_| cursor.cursor_over && laid_out_lines == line_count)
            .and_then(|position| option_under_cursor(&menu.lines, position.y, line_count));
        let entered = (hovered != menu.hovered).then_some(hovered).flatten();
        let clicked = hovered.filter(|_| mouse.just_pressed(MouseButton::Left));
        if (menu.hovered, menu.entered, menu.clicked) != (hovered, entered, clicked) {
            menu.hovered = hovered;
            menu.entered = entered;
            menu.clicked = clicked;
        }
    }
}

#[test]
/// Cursor positions resolve to the options mapped at their text line, and only there.
/// AI_CODE
fn menu_mouse_maps_cursor_lines_to_options() {
    let mut menu = MenuMouse::default();
    menu.set_block(2, 3);
    // Header and blank lines (0-1) are not selectable.
    assert_eq!(option_under_cursor(&menu.lines, -0.5, 8), None);
    // Line 2 holds option 0: 2.5 / 8 lines -> normalized -0.5 + 2.5/8.
    assert_eq!(option_under_cursor(&menu.lines, -0.5 + 2.5 / 8.0, 8), Some(0));
    assert_eq!(option_under_cursor(&menu.lines, -0.5 + 4.5 / 8.0, 8), Some(2));
    // Footer lines beyond the map and out-of-node positions are not selectable.
    assert_eq!(option_under_cursor(&menu.lines, -0.5 + 6.5 / 8.0, 8), None);
    assert_eq!(option_under_cursor(&menu.lines, 0.6, 8), None);
    assert_eq!(option_under_cursor(&menu.lines, 0.0, 0), None);
}

#[derive(Hash, PartialEq, Eq, Clone)]
pub enum NavigationMessage {
    Select,
    Back,
    Up,
    Down,
    Right,
    Left,
    Slot(usize),
}

impl NavigationMessage {
    pub fn default_binding() -> InputBindings<NavigationMessage> {
        InputBindings::new()
            .with_action_binding(
                NavigationMessage::Back,
                (
                    vec![KeyCode::Escape.into(), GamepadButton::West.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Select,
                (
                    vec![KeyCode::Enter.into(), GamepadButton::South.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Up,
                (
                    vec![KeyCode::ArrowUp.into(), GamepadButton::DPadUp.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Down,
                (
                    vec![KeyCode::ArrowDown.into(), GamepadButton::DPadDown.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Right,
                (
                    vec![KeyCode::ArrowRight.into(), GamepadButton::DPadRight.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Left,
                (
                    vec![KeyCode::ArrowLeft.into(), GamepadButton::DPadLeft.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(1),
                (
                    vec![KeyCode::Digit1.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(2),
                (
                    vec![KeyCode::Digit2.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(3),
                (
                    vec![KeyCode::Digit3.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(4),
                (
                    vec![KeyCode::Digit4.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(5),
                (
                    vec![KeyCode::Digit5.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(6),
                (
                    vec![KeyCode::Digit6.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(7),
                (
                    vec![KeyCode::Digit7.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(8),
                (
                    vec![KeyCode::Digit8.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
            .with_action_binding(
                NavigationMessage::Slot(9),
                (
                    vec![KeyCode::Digit9.into()],
                    ButtonEventBinding::WhenPressed,
                )
                    .into(),
            )
    }
}

pub struct NavigationPlugin;

impl Plugin for NavigationPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(InputManagementPlugin::<NavigationMessage>::default())
            .add_systems(Startup, system_navigation_setup)
            .add_systems(Update, system_note_to_navigation)
            // \/ AI_CODE \/
            .add_systems(Update, system_menu_mouse)
            // /\ AI_CODE /\
            .add_systems(
                StateTransition,
                system_clear_navigation_on_state_change
                    .after(EnterSchedules::<AppState>::default()),
            );
    }
}

impl Default for NavigationPlugin {
    fn default() -> Self {
        Self
    }
}

pub fn system_navigation_setup(mut cmds: Commands) {
    cmds.spawn(NavigationMessage::default_binding());
}

/// Drop buffered navigation messages whenever the app state changes.
///
/// A screen's input system only runs while its state is active, so its message
/// cursor is stale on entry and would otherwise replay the message that caused
/// the transition.
///
/// AI_CODE
pub fn system_clear_navigation_on_state_change(
    mut transitions: MessageReader<StateTransitionEvent<AppState>>,
    mut nav_messages: ResMut<Messages<InletEvent<NavigationMessage>>>,
) {
    if transitions
        .read()
        .any(|transition| transition.entered != transition.exited)
    {
        nav_messages.clear();
    }
}

pub fn system_note_to_navigation(
    stream: Option<Res<InstrumentStream>>,
    state: Res<State<AppState>>,
    selected_devices: Res<DeviceSelection>,
    settings: Res<PersistentSettings>,
    mut nav_writer: MessageWriter<InletEvent<NavigationMessage>>,
) {
    if !settings.instrument_navigation_enabled {
        return;
    }
    let Some(stream) = stream else {
        return;
    };
    if !matches!(
        state.get(),
        AppState::ChartReview | AppState::DeviceSelection | AppState::Home | AppState::Settings
    ) {
        return;
    }
    // TODO currently this emits navigation messages with a player index tied to the instrument's slot.
    // `try_iter` drains only what is queued; `iter` would block until every sender is dropped.
    let events = match stream.events.lock() {
        Ok(events) => events.try_iter().collect::<Vec<_>>(),
        Err(err) => {
            panic!("Failed to lock events: {err}")
        }
    };
    for event in events.iter() {
        if !instrument_kind_navigates(event.instrument.kind) {
            continue;
        }
        if selected_devices.slots.len() > event.instrument.slot {
            let of = selected_devices.slots[event.instrument.slot].open_frequencies();
            let lane = pitch_to_lane(&event.instrument, &of, event.note.pitch_note());
            let thing = match lane {
                0 => Some(NavigationMessage::Select),
                1 => Some(NavigationMessage::Back),
                2 => Some(NavigationMessage::Up),
                3 => Some(NavigationMessage::Down),
                _ => None,
            };
            if let Some(thing) = thing {
                bevy::log::info!("sending instrument navigation");
                let _ = nav_writer.write(InletEvent {
                    player: event.instrument.slot,
                    kind: thing,
                    data: inlet::TriggerValue::Pressed(true),
                    duration: Duration::from_secs_f32(event.duration_secs),
                });
            }
        } else {
            bevy::log::error!(
                "received event for device {}, but only {} devices are setup.",
                event.instrument.slot,
                selected_devices.slots.len()
            );
        }
    }
}

/// AI_CODE
fn instrument_kind_navigates(kind: InstrumentKind) -> bool {
    matches!(kind, InstrumentKind::Strings | InstrumentKind::Percussion)
}

#[test]
/// Voice notes must not trigger instrument-driven menu navigation.
/// AI_CODE
fn only_strings_and_percussion_navigate_menus() {
    assert!(instrument_kind_navigates(InstrumentKind::Strings));
    assert!(instrument_kind_navigates(InstrumentKind::Percussion));
    assert!(!instrument_kind_navigates(InstrumentKind::Voice));
}
