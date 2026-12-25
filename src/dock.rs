// Anchors are relative to a monitor's usable work area,
// so expanding, compact-width changes and DPI changes don't lose the chosen edge.
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Edge {
    #[default]
    Top,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Dock {
    pub edge: Edge,
    pub fraction: u16,
    pub monitor: [i32; 2],
}

impl Default for Dock {
    fn default() -> Self {
        Self {
            edge: Edge::Top,
            fraction: 5000,
            monitor: [0, 0],
        }
    }
}

fn span(lo: i32, hi: i32) -> i32 {
    (hi - lo).max(1)
}

fn fraction(at: i32, lo: i32, hi: i32) -> u16 {
    let range = i64::from(span(lo, hi));
    let offset = i64::from(at.clamp(lo, hi.max(lo)) - lo);
    ((offset * 10_000 + range / 2) / range) as u16
}

fn centered(lo: i32, hi: i32, length: i32, fraction: u16, gap: i32) -> i32 {
    let center = lo + ((i64::from(span(lo, hi)) * i64::from(fraction) + 5000) / 10_000) as i32;
    let minimum = lo + gap;
    (center - length / 2).clamp(minimum, (hi - gap - length).max(minimum))
}

pub const COMPACT_THICKNESS: i32 = 37;
pub const SIDE_DOT_Y: i32 = 16;
pub const SIDE_DEVICE_OFFSET: i32 = 146;
pub const SIDE_DEVICE_INSET: i32 = 4;
const SIDE_IDLE_HEIGHT: i32 = SIDE_DOT_Y
    + crate::personal::IDLE_DOT_DIAMETER
    + crate::personal::IDLE_DOT_GAP
    + SIDE_DEVICE_OFFSET
    - SIDE_DEVICE_INSET;
pub const SIDE_W: i32 = 406;
pub const SIDE_BODY_X: i32 = 6;
pub const SIDE_BODY_Y: i32 = 299;
pub const MAIN_BODY_Y: i32 = 52;
pub const SIDE_BODY_SCALE: f32 = 0.73;
pub const SIDE_H: i32 = 532;
pub const SIDE_TABS_Y: i32 = 51;
pub const SIDE_TAB_STEP: i32 = 34;

pub fn side_body_point(px: i32, py: i32, dpi: f32) -> (i32, i32) {
    let ox = (SIDE_BODY_X as f32 * dpi).round() as i32;
    let oy = (SIDE_BODY_Y as f32 * dpi).round() as i32;
    let scale = dpi * SIDE_BODY_SCALE;
    (
        ((px - ox) as f32 / scale).floor() as i32,
        MAIN_BODY_Y + ((py - oy) as f32 / scale).floor() as i32,
    )
}

pub fn side_grip(edge: Edge, x: i32, y: i32) -> bool {
    let center_top = (SIDE_W / 2 - 45..SIDE_W / 2 + 45).contains(&x) && (0..10).contains(&y);
    center_top
        || ((224..289).contains(&y)
            && match edge {
                Edge::Left => (0..10).contains(&x),
                Edge::Right => (SIDE_W - 10..SIDE_W).contains(&x),
                Edge::Top => false,
            })
}

// In the side reveal the edge-facing parts stay fixed instead of recentering.
pub fn layer_x(edge: Edge, window_width: i32, source_width: i32) -> i32 {
    match edge {
        Edge::Top => (window_width - source_width) / 2,
        Edge::Left => 0,
        Edge::Right => window_width - source_width,
    }
}

pub fn expanded_size(side: bool) -> (i32, i32) {
    if side {
        (SIDE_W, SIDE_H)
    } else {
        (540, 350)
    }
}

pub fn compact_side(
    alert: bool,
    timer: bool,
    stopwatch: bool,
    game: bool,
    content: bool,
) -> (i32, i32) {
    let height = if alert {
        307
    } else if timer && stopwatch {
        331
    } else if timer || stopwatch {
        291
    } else if game {
        268
    } else if content {
        263
    } else {
        SIDE_IDLE_HEIGHT
    };
    (COMPACT_THICKNESS, height)
}

pub fn side_tab_row(x: i32, y: i32) -> Option<usize> {
    if !(18..SIDE_W - 18).contains(&x) || y < SIDE_TABS_Y {
        return None;
    }
    let row = (y - SIDE_TABS_Y) / SIDE_TAB_STEP;
    (row < 7 && (y - SIDE_TABS_Y) % SIDE_TAB_STEP < 30).then_some(row as usize)
}

impl Dock {
    pub fn vertical(self) -> bool {
        self.edge != Edge::Top
    }

    pub fn dropped(
        work: [i32; 4],
        monitor: [i32; 2],
        cursor: [i32; 2],
        window: [i32; 4],
        snap: i32,
    ) -> Self {
        let [l, t, r, b] = work;
        let [x, y] = cursor;
        let left = (x - l).max(0);
        let right = (r - x).max(0);
        let top = (y - t).max(0);
        let near_side = left.min(right);
        let gap = (snap / 10).max(5);
        let approaching_wall =
            near_side <= snap && (near_side <= (snap / 5).max(1) || top > snap || near_side < top);
        let touches_left = window[0] <= l + gap;
        let touches_right = window[2] >= r - gap;
        let edge = if approaching_wall {
            if left <= right {
                Edge::Left
            } else {
                Edge::Right
            }
        } else if top > (snap / 3).max(8) {
            match (touches_left, touches_right) {
                (true, false) => Edge::Left,
                (false, true) => Edge::Right,
                _ => Edge::Top,
            }
        } else {
            Edge::Top
        };
        let fraction = match edge {
            Edge::Top => fraction(x, l, r),
            _ => fraction(window[1] + (window[3] - window[1]) / 2, t, b),
        };
        Self {
            edge,
            fraction,
            monitor,
        }
    }

    pub fn position(self, work: [i32; 4], size: (i32, i32), gap: i32) -> [i32; 2] {
        let [l, t, r, b] = work;
        let (width, height) = size;
        match self.edge {
            Edge::Top => [centered(l, r, width, self.fraction, gap), t + gap],
            Edge::Left => [l + gap, centered(t, b, height, self.fraction, gap)],
            Edge::Right => [
                (r - width - gap).max(l + gap),
                centered(t, b, height, self.fraction, gap),
            ],
        }
    }

    fn decode(s: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(s).ok()?;
        let edge = match v.get("edge")?.as_str()? {
            "top" => Edge::Top,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => return None,
        };
        let fraction = v.get("fraction")?.as_u64()?.try_into().ok()?;
        if fraction > 10_000 {
            return None;
        }
        let xy = v.get("monitor")?.as_array()?;
        let [x, y] = xy.as_slice() else { return None };
        let monitor = [x.as_i64()?.try_into().ok()?, y.as_i64()?.try_into().ok()?];
        Some(Self {
            edge,
            fraction,
            monitor,
        })
    }

    fn encode(self) -> String {
        let edge = match self.edge {
            Edge::Top => "top",
            Edge::Left => "left",
            Edge::Right => "right",
        };
        serde_json::json!({"edge":edge,"fraction":self.fraction,"monitor":self.monitor}).to_string()
    }

    pub fn load() -> Self {
        std::fs::read_to_string(crate::preferences::config_path("island-position.json"))
            .ok()
            .and_then(|s| Self::decode(&s))
            .unwrap_or_default()
    }

    pub fn save(self) {
        let _ = crate::preferences::replace_file(
            &crate::preferences::config_path("island-position.json"),
            &self.encode(),
        );
    }
}

pub fn grip(x: i32, y: i32) -> bool {
    (225..315).contains(&x) && (0..10).contains(&y)
}

pub fn drag_position(
    work: [i32; 4],
    cursor: [i32; 2],
    grab: [i32; 2],
    size: (i32, i32),
    gap: i32,
) -> [i32; 2] {
    let [l, t, r, b] = work;
    let min_x = l + gap;
    let min_y = t + gap;
    [
        (cursor[0] - grab[0]).clamp(min_x, (r - size.0 - gap).max(min_x)),
        (cursor[1] - grab[1]).clamp(min_y, (b - size.1 - gap).max(min_y)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    const W: [i32; 4] = [0, 0, 1920, 1040];

    #[test]
    fn default_is_centered() {
        assert_eq!(Dock::default().position(W, (540, 350), 5), [690, 5]);
    }

    #[test]
    fn top_can_be_shifted_and_bottom_does_not_attach() {
        let top = Dock::dropped(W, [960, 520], [450, 18], [180, 5, 720, 355], 100);
        assert_eq!(top.position(W, (540, 350), 5), [180, 5]);
        let top_right = Dock::dropped(W, [960, 520], [1880, 2], [1375, 5, 1915, 355], 100);
        assert_eq!(top_right.edge, Edge::Top);
        assert_eq!(top_right.position(W, (540, 350), 5), [1375, 5]);
        assert_eq!(
            Dock::dropped(W, [960, 520], [960, 1039], [690, 685, 1230, 1035], 100).edge,
            Edge::Top
        );
    }

    #[test]
    fn sides_keep_their_horizontal_anchor_while_resizing() {
        for (cursor, edge, expanded_x, compact_x) in [
            ([8, 360], Edge::Left, 5, 5),
            ([1916, 360], Edge::Right, 1375, 1585),
        ] {
            let dock = Dock::dropped(W, [960, 520], cursor, [690, 355, 1230, 705], 100);
            assert_eq!(dock.edge, edge);
            assert_eq!(dock.position(W, (540, 350), 5), [expanded_x, 355]);
            assert_eq!(dock.position(W, (330, 37), 5), [compact_x, 512]);
        }
    }

    #[test]
    fn monitor_with_negative_origin_and_taskbar() {
        let w = [-1880, 60, 0, 1080];
        let dock = Dock::dropped(
            w,
            [-960, 540],
            [-1870, 1050],
            [-1874, 638, -1199, 1075],
            125,
        );
        assert_eq!(Dock::decode(&dock.encode()), Some(dock));
        let [x, y] = dock.position(w, (675, 437), 6);
        assert_eq!(x, -1874);
        assert!(y + 437 <= 1074);
        assert_eq!(
            drag_position(w, [-1888, 1090], [270, 8], (675, 437), 6),
            [-1874, 637]
        );
        assert!(Dock::decode(r#"{"edge":"bottom","fraction":100,"monitor":[0,0]}"#).is_none());
    }

    #[test]
    fn corners_and_portrait_layout() {
        for (x, edge) in [(1, Edge::Left), (1919, Edge::Right)] {
            let d = Dock::dropped(W, [960, 520], [x, 1], [690, 5, 1230, 355], 110);
            assert_eq!(d.edge, edge);
            assert!(d.vertical());
            let size = expanded_size(d.vertical());
            assert!(size.1 > size.0);
            let [px, py] = d.position(W, size, 5);
            assert!(px >= 5 && px + size.0 <= 1915 && py >= 5 && py + size.1 <= 1035);
        }
        assert_eq!(
            Dock::dropped(W, [960, 520], [1645, 299], [1375, 290, 1915, 640], 110).edge,
            Edge::Right
        );
        assert_eq!(
            Dock::dropped(W, [960, 520], [275, 299], [5, 290, 545, 640], 110).edge,
            Edge::Left
        );
        assert_eq!(
            Dock::dropped(W, [960, 520], [275, 12], [5, 5, 545, 355], 110).edge,
            Edge::Top
        );
        for flags in 0..32 {
            let (w, h) = compact_side(
                flags & 1 != 0,
                flags & 2 != 0,
                flags & 4 != 0,
                flags & 8 != 0,
                flags & 16 != 0,
            );
            assert_eq!(w, COMPACT_THICKNESS);
            assert!(h > 4 * w);
        }
        for i in 0..7 {
            let y = SIDE_TABS_Y + i * SIDE_TAB_STEP;
            assert_eq!(side_tab_row(60, y), Some(i as usize));
            assert_eq!(side_tab_row(60, y + 29), Some(i as usize));
            assert_eq!(side_tab_row(60, y + 31), None);
        }
        assert_eq!(side_tab_row(60, SIDE_BODY_Y), None);
    }

    #[test]
    fn narrow_rail_body_targets_match_at_monitor_scales() {
        for dpi in [1.0_f32, 1.25, 1.5, 2.0, 3.0] {
            let w = (540. * dpi * SIDE_BODY_SCALE).round();
            let h = (298. * dpi * SIDE_BODY_SCALE).round();
            assert!(w + (SIDE_BODY_X as f32 * dpi).round() < SIDE_W as f32 * dpi);
            assert!(h + (SIDE_BODY_Y as f32 * dpi).round() < SIDE_H as f32 * dpi);
            for (x, y) in [(270, 300), (95, 296), (53, 150), (500, 285)] {
                let px =
                    (SIDE_BODY_X as f32 * dpi).round() + (x as f32 * dpi * SIDE_BODY_SCALE).round();
                let py = (SIDE_BODY_Y as f32 * dpi).round()
                    + ((y - MAIN_BODY_Y) as f32 * dpi * SIDE_BODY_SCALE).round();
                let (ox, oy) = side_body_point(px as i32, py as i32, dpi);
                assert!((ox - x).abs() <= 1 && (oy - y).abs() <= 1);
            }
        }
        assert!(side_grip(Edge::Left, 5, 255));
        assert!(side_grip(Edge::Right, SIDE_W - 5, 255));
        assert!(!side_grip(Edge::Right, 5, 255));
    }

    #[test]
    fn side_layers_do_not_slide_away_from_the_wall() {
        for width in [37, 100, 276, 406] {
            assert_eq!(layer_x(Edge::Left, width, 37), 0);
            assert_eq!(layer_x(Edge::Right, width, 37) + 37, width);
            assert_eq!(layer_x(Edge::Right, width, 406) + 406, width);
        }
        assert_eq!(layer_x(Edge::Top, 406, 206), 100);
    }

    #[test]
    fn compact_strip_shrinks_without_a_title() {
        let (width, idle) = compact_side(false, false, false, false, false);
        let (content_width, content) = compact_side(false, false, false, false, true);
        assert_eq!(width, content_width);
        assert_eq!(idle, 181);
        let first_ring_top = idle - SIDE_DEVICE_OFFSET + SIDE_DEVICE_INSET;
        assert_eq!(
            first_ring_top - (SIDE_DOT_Y + crate::personal::IDLE_DOT_DIAMETER),
            crate::personal::IDLE_DOT_GAP
        );
        assert!(idle < content);
        // Three status rings have clear space before the clock glyphs.
        let last_ring_bottom = first_ring_top + 2 * 29 + 25;
        assert!(last_ring_bottom < idle - 50);
    }

    #[test]
    fn grip_does_not_overlap_tab_buttons() {
        assert!(grip(270, 8));
        assert!(!grip(270, 10));
        assert!(!grip(510, 8));
    }
}
