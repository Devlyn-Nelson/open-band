use super::*;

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
pub(super) fn spawn(commands: &mut Commands, highway: &Highway, model: &HighwayModel) {
    let label = format!("{} / P{}", model.track_name, model.slot_index + 1);
    let labels = model
        .lanes
        .iter()
        .map(|lane| lane.label.clone())
        .collect::<Vec<_>>();
    let height = highway.top_y - highway.hit_y;
    commands.spawn((
        Sprite::from_color(
            Color::srgb(0.055, 0.065, 0.075),
            Vec2::new(highway.width, height),
        ),
        Transform::from_xyz(highway.center, highway.hit_y + height / 2.0, -1.0),
        ChartEntity,
    ));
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
        commands.spawn((
            Sprite::from_color(
                model.lanes[lane].color.with_alpha(0.3),
                Vec2::new(2.0, height),
            ),
            Transform::from_xyz(x, highway.hit_y + height / 2.0, 0.0),
            ChartEntity,
        ));
        commands.spawn((
            Sprite::from_color(
                model.lanes[lane].color,
                Vec2::new(highway.lane_width() * 0.8, 12.0),
            ),
            Transform::from_xyz(x, highway.hit_y, 2.0),
            ChartEntity,
        ));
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
