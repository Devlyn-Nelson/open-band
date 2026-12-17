use super::*;

pub(super) const CHART_LOOKAHEAD_SECONDS: f32 = 3.0;
pub(super) const CHART_WORLD_X_SCALE: f32 = 0.075;
pub(super) const CHART_WORLD_HIT_Z: f32 = 18.0;
pub(super) const CHART_WORLD_FAR_Z: f32 = -82.0;
pub(super) const CHART_MAX_LAYOUT_WIDTH: f32 = 640.0;
pub(super) const CHART_NOTE_DEPTH: f32 = 0.8;

/// Fit both highway edges at the hit line within the camera's horizontal view. AI_CODE
pub(super) fn framing_fov(layout_width: f32, aspect: f32, depth: f32) -> f32 {
    let half_width = layout_width * CHART_WORLD_X_SCALE * 0.55;
    (2.0 * (half_width / (depth * aspect)).atan()).max(std::f32::consts::FRAC_PI_4)
}

/// Stable, track-owned geometry shared by string and percussion highways. AI_CODE
#[derive(Clone, Debug)]
pub(super) struct Highway {
    pub track_index: usize,
    pub lanes: usize,
    pub center: f32,
    pub width: f32,
    pub hit_y: f32,
    pub top_y: f32,
}

impl Highway {
    /// Center of a lane, with no instrument-specific coordinate assumptions. AI_CODE
    pub fn lane_x(&self, lane: usize) -> f32 {
        self.center - self.width / 2.0 + (lane.min(self.lanes - 1) as f32 + 0.5) * self.lane_width()
    }

    /// Stable cell width used by labels, targets, and receptors. AI_CODE
    pub fn lane_width(&self) -> f32 {
        self.width / self.lanes as f32
    }

    /// Convert stable highway screen-space X coordinates into the 3D runway. AI_CODE
    pub fn world_x(&self, x: f32) -> f32 {
        x * CHART_WORLD_X_SCALE
    }

    /// Convert stable highway screen-space lane width into runway width. AI_CODE
    pub fn world_lane_width(&self) -> f32 {
        self.lane_width() * CHART_WORLD_X_SCALE
    }

    /// Test whether a lane or label remains inside this highway's play area. AI_CODE
    pub fn contains_x(&self, x: f32) -> bool {
        let left = self.center - self.width / 2.0;
        let right = self.center + self.width / 2.0;
        x >= left && x <= right
    }
}

/// Derive a highway head position from the shared song clock. AI_CODE
pub(super) fn target_y(layout: &HighwayNote2d, scheduled_at: f32, elapsed: f32) -> f32 {
    layout.hit_line_y
        + (layout.top_y - layout.hit_line_y)
            * ((scheduled_at - elapsed) / CHART_LOOKAHEAD_SECONDS).clamp(-1.0, 1.0)
}

/// Derive 3D depth from the shared song clock; at the scheduled time it reaches the hit line. AI_CODE
pub(super) fn target_z(scheduled_at: f32, elapsed: f32) -> f32 {
    CHART_WORLD_HIT_Z
        + (CHART_WORLD_FAR_Z - CHART_WORLD_HIT_Z)
            * ((scheduled_at - elapsed) / CHART_LOOKAHEAD_SECONDS)
}

/// Keep the entire note visible until its trailing edge crosses the hit line. AI_CODE
pub(super) fn note_visible(start: f32, duration: f32, elapsed: f32) -> bool {
    let minimum_duration = CHART_NOTE_DEPTH * CHART_LOOKAHEAD_SECONDS
        / (CHART_WORLD_HIT_Z - CHART_WORLD_FAR_Z);
    elapsed >= start - CHART_LOOKAHEAD_SECONDS
        && elapsed <= start + duration.max(minimum_duration)
}

/// Return stable lane identity and screen width independently of the 3D mesh. AI_CODE
pub(super) fn lane_target_geometry(
    highway: &Highway,
    lane: usize,
    lane_span: bool,
) -> (f32, f32) {
    if lane_span {
        (
            highway.center,
            highway.width,
        )
    } else {
        (
            highway.lane_x(lane),
            highway.lane_width() * 0.8,
        )
    }
}

/// Window-safe spacing for a highway tile; timing and lane identity remain unchanged. AI_CODE
pub(super) fn tile_width(viewport_width: f32, tile_count: usize) -> f32 {
    if tile_count == 0 {
        return 0.0;
    }
    let available = viewport_width.max(160.0);
    let tile_count = tile_count as f32;
    ((available - (tile_count - 1.0) * 20.0) / tile_count).max(160.0)
}

/// Build lanes from runtime bindings, not authored defaults or instrument names. AI_CODE
pub(super) fn from_performance(performance: &Performance, width: f32) -> Vec<Highway> {
    build_chart_highways(performance, width)
        .into_iter()
        .map(|model| Highway {
            track_index: model.track_index,
            lanes: model.lane_count,
            center: model.center_x,
            width: model.lane_count as f32 * model.lane_width,
            hit_y: model.hit_line_y,
            top_y: model.top_y,
        })
        .collect()
}

/// Shared lane construction for every non-vocal part, with colored hit receptors. AI_CODE
pub(super) fn spawn(
    commands: &mut Commands,
    mut meshes: Option<&mut Assets<Mesh>>,
    mut materials: Option<&mut Assets<StandardMaterial>>,
    highway: &Highway,
    model: &HighwayModel,
) {
    let label = format!("{} / P{}", model.track_name, model.slot_index + 1);
    let labels = model
        .lanes
        .iter()
        .map(|lane| lane.label.clone())
        .collect::<Vec<_>>();
    let center_x = highway.world_x(highway.center);
    let width = highway.width * CHART_WORLD_X_SCALE;
    let depth = CHART_WORLD_HIT_Z - CHART_WORLD_FAR_Z;
    let center_z = (CHART_WORLD_HIT_Z + CHART_WORLD_FAR_Z) / 2.0;

    if let (Some(meshes), Some(materials)) = (&mut meshes, &mut materials) {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(width, 0.03, depth))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.055, 0.065, 0.075),
                perceptual_roughness: 0.9,
                ..default()
            })),
            Transform::from_xyz(center_x, -0.5, center_z),
            ChartEntity,
        ));
        for side in [-1.0_f32, 1.0] {
            let rail_x = center_x + side * width * 0.5;
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.08, 0.14, depth))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb(0.16, 0.18, 0.22),
                    emissive: Color::srgb(0.02, 0.03, 0.05).into(),
                    perceptual_roughness: 0.7,
                    ..default()
                })),
                Transform::from_xyz(rail_x, -0.38, center_z),
                ChartEntity,
            ));
        }
    }

    commands.spawn((
        Text2d::new(label),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::WHITE),
        Transform::from_xyz(highway.center, highway.top_y + 20.0, 2.0),
        ChartEntity,
    ));
    for lane in 0..highway.lanes {
        let x = model.lane_x(lane);
        let world_x = highway.world_x(x);
        if let (Some(meshes), Some(materials)) = (&mut meshes, &mut materials) {
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.025, 0.035, depth))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: model.lanes[lane].color.with_alpha(0.3),
                    perceptual_roughness: 0.8,
                    ..default()
                })),
                Transform::from_xyz(world_x, -0.46, center_z),
                ChartEntity,
            ));
            commands.spawn((
                Mesh3d(meshes.add(Cuboid::new(
                    highway.world_lane_width() * 0.8,
                    0.12,
                    1.1,
                ))),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: model.lanes[lane].color,
                    emissive: model.lanes[lane].color.into(),
                    perceptual_roughness: 0.55,
                    ..default()
                })),
                Transform::from_xyz(world_x, 0.0, CHART_WORLD_HIT_Z),
                ChartEntity,
            ));
        }
        commands.spawn((
            Text2d::new(
                labels
                    .get(lane)
                    .cloned()
                    .unwrap_or_else(|| (lane + 1).to_string()),
            ),
            TextFont {
                font_size: FontSize::Px(12.0),
                ..default()
            },
            TextColor(Color::WHITE),
            Transform::from_xyz(x, highway.hit_y - 18.0, 2.0),
            ChartEntity,
        ));
    }
    if let (Some(meshes), Some(materials)) = (&mut meshes, &mut materials) {
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(width, 0.14, 0.16))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::WHITE,
                emissive: Color::WHITE.into(),
                perceptual_roughness: 0.45,
                ..default()
            })),
            Transform::from_xyz(center_x, 0.08, CHART_WORLD_HIT_Z),
            ChartEntity,
        ));
    }
}

/// Spawn the presentation-only mesh selected for a compiled runtime target. AI_CODE
pub(super) fn spawn_note_shape(
    target: &mut EntityCommands,
    meshes: Option<&mut Assets<Mesh>>,
    materials: Option<&mut Assets<StandardMaterial>>,
    shape: HighwayNoteShape,
    width: f32,
    color: Color,
    required: bool,
) {
    let (Some(meshes), Some(materials)) = (meshes, materials) else {
        return;
    };
    let alpha = if required { 0.95 } else { 0.45 };
    let mesh = match shape {
        HighwayNoteShape::Block => meshes.add(Cuboid::new(width, 0.12, 0.8)),
        HighwayNoteShape::Cymbal => meshes.add(Sphere::new(width * 0.55)),
        HighwayNoteShape::Bar => meshes.add(Cuboid::new(width, 0.14, 0.8)),
        HighwayNoteShape::Generic => meshes.add(Cuboid::new(width * 0.9, 0.12, 0.8)),
    };
    target.insert((
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: color.with_alpha(alpha),
            emissive: color.into(),
            perceptual_roughness: if shape == HighwayNoteShape::Cymbal {
                0.35
            } else {
                0.55
            },
            ..default()
        })),
    ));
}

/// Tile parts proportionally; use two rows if a lane would be narrower than 36px. AI_CODE
pub(super) fn layout(parts: &[(usize, usize)], available_width: f32) -> Vec<Highway> {
    if parts.is_empty() {
        return Vec::new();
    }
    let available_width = available_width.max(160.0);
    let total_lanes: usize = parts.iter().map(|(_, lanes)| (*lanes).max(1)).sum();
    let rows = if (available_width - parts.len() as f32 * 20.0) / (total_lanes as f32) < 36.0 {
        2
    } else {
        1
    };
    let per_row = parts.len().div_ceil(rows);
    let mut highways = Vec::new();
    for (row, group) in parts.chunks(per_row).enumerate() {
        let lanes: usize = group.iter().map(|(_, count)| (*count).max(1)).sum();
        let usable = available_width - (group.len() - 1) as f32 * 20.0;
        let mut left = -available_width / 2.0;
        for &(track_index, count) in group {
            let count = count.max(1);
            let width = usable * count as f32 / lanes as f32;
            highways.push(Highway {
                track_index,
                lanes: count,
                center: left + width / 2.0,
                width,
                hit_y: if rows == 1 {
                    -250.0
                } else {
                    0.0 - row as f32 * 280.0
                },
                top_y: if rows == 1 {
                    170.0
                } else {
                    170.0 - row as f32 * 280.0
                },
            });
            left += width + 20.0;
        }
    }
    highways
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lane placement and lane-spanning bar width remain stable at hit-line time. AI_CODE
    #[test]
    fn lane_and_bar_geometry_are_stable() {
        let highway = Highway {
            track_index: 0,
            lanes: 4,
            center: 100.0,
            width: 400.0,
            hit_y: -250.0,
            top_y: 170.0,
        };
        let (lane_x, lane_width) = lane_target_geometry(&highway, 2, false);
        assert_eq!(lane_x, 150.0);
        assert_eq!(lane_width, 80.0);
        let (bar_x, bar_width) = lane_target_geometry(&highway, 0, true);
        assert_eq!(bar_x, 100.0);
        assert_eq!(bar_width, 400.0);
        assert_eq!(tile_width(1200.0, 4), 285.0);
    }

    /// Three-second lookahead places heads at far, hit, and past-hit positions. AI_CODE
    #[test]
    fn target_hit_line_timing() {
        let layout = HighwayNote2d {
            hit_line_y: -250.0,
            top_y: 170.0,
        };
        assert_eq!(target_y(&layout, 3.0, 0.0), 170.0);
        assert_eq!(target_y(&layout, 3.0, 3.0), -250.0);
        assert_eq!(target_y(&layout, 3.0, 4.0), -390.0);

        assert_eq!(target_z(3.0, 0.0), CHART_WORLD_FAR_Z);
        assert_eq!(target_z(3.0, 3.0), CHART_WORLD_HIT_Z);
        assert!((target_z(3.0, 4.0) - 51.333332).abs() < 0.001);
        assert!(target_z(3.0, 8.0) > target_z(3.0, 7.0));
    }

    /// Long sustains remain visible until their scheduled tail crosses the hit line. AI_CODE
    #[test]
    fn note_visibility_includes_entire_sustain() {
        assert!(!note_visible(5.0, 4.0, 1.99));
        assert!(note_visible(5.0, 4.0, 2.0));
        assert!(note_visible(5.0, 4.0, 5.0));
        assert!(note_visible(5.0, 4.0, 8.99));
        assert!(note_visible(5.0, 4.0, 9.0));
        assert!(!note_visible(5.0, 4.0, 9.01));
        assert!(note_visible(5.0, 0.0, 5.01));
        assert!(!note_visible(5.0, 0.0, 5.03));
    }

    /// Hit-line edges stay within the camera view across common aspect ratios. AI_CODE
    #[test]
    fn camera_fits_solo_highway_at_hit_line() {
        let camera = Transform::from_xyz(0.0, 48.0, 66.0)
            .looking_at(Vec3::new(0.0, 0.0, -30.0), Vec3::Y);
        let hit = Vec3::new(0.0, 0.0, CHART_WORLD_HIT_Z);
        let depth = camera.forward().dot(hit - camera.translation);
        for aspect in [0.6_f32, 1.0, 16.0 / 9.0, 3.0] {
            let fov = framing_fov(CHART_MAX_LAYOUT_WIDTH, aspect, depth);
            let view_half_width = depth * (fov / 2.0).tan() * aspect;
            let highway_half_width = CHART_MAX_LAYOUT_WIDTH * CHART_WORLD_X_SCALE / 2.0;
            assert!(view_half_width >= highway_half_width * 1.09);
        }
    }

    /// Empty, solo, mixed, and crowded parts retain lane identity and bounds. AI_CODE
    #[test]
    fn dynamic_highway_layout() {
        assert!(layout(&[], 1200.0).is_empty());
        for parts in [vec![(0, 7)], vec![(0, 4), (1, 6), (2, 7), (3, 5)]] {
            let highways = layout(&parts, 1200.0);
            assert_eq!(highways.len(), parts.len());
            for (highway, &(track_index, lanes)) in highways.iter().zip(&parts) {
                assert_eq!(highway.track_index, track_index);
                assert_eq!(highway.lanes, lanes);
                assert!(highway.lane_x(0) >= -600.0);
                assert!(highway.lane_x(lanes - 1) <= 600.0);
                assert!(highway.lane_width() >= 36.0);
                for lane in 0..lanes {
                    assert!(highway.contains_x(highway.lane_x(lane)));
                }
            }
        }
        let crowded = layout(&[(0, 7), (1, 7), (2, 7), (3, 6)], 900.0);
        assert_ne!(crowded[0].hit_y, crowded[3].hit_y);
        for pair in crowded
            .windows(2)
            .filter(|pair| pair[0].hit_y == pair[1].hit_y)
        {
            assert!(pair[0].center + pair[0].width / 2.0 < pair[1].center - pair[1].width / 2.0);
        }
    }
}
