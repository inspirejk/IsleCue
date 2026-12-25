pub const MIN_ZOOM: u16 = 75;
pub const MAX_ZOOM: u16 = 150;
pub const NORMAL_ZOOM: u16 = 100;
pub const MENU_ROWS: [(i32, [usize; 2]); 3] = [(137, [13, 14]), (202, [11, 12]), (267, [7, 8])];

pub fn clamp_zoom(value: i32) -> u16 {
    value.clamp(i32::from(MIN_ZOOM), i32::from(MAX_ZOOM)) as u16
}
pub fn fit_scale(dpi: f32, zoom: u16, work: (i32, i32), need: (i32, i32)) -> f32 {
    (dpi * f32::from(zoom) / 100.)
        .min((work.0 as f32 / need.0 as f32).max(0.25))
        .min((work.1 as f32 / need.1 as f32).max(0.25))
}
pub fn drag_zoom(start: f32, delta: (i32, i32), vector: (f32, f32), dpi: f32) -> u16 {
    let (vx, vy) = vector;
    let change = (delta.0 as f32 * vx + delta.1 as f32 * vy) / (vx * vx + vy * vy).max(1.);
    clamp_zoom(((start + change) * 100. / dpi.max(0.25)).round() as i32)
}
pub fn grip_at(left: bool, size: (i32, i32), x: i32, y: i32) -> bool {
    let inward = if left { x } else { size.0 - x };
    (4..26).contains(&inward) && (size.1 - 25..size.1 - 3).contains(&y)
}
pub fn clock(hour: u16, min: u16, twelve: bool) -> (String, Option<&'static str>) {
    if !twelve {
        return (format!("{hour:02}:{min:02}"), None);
    }
    let h = hour % 12;
    (
        format!("{}:{min:02}", if h == 0 { 12 } else { h }),
        Some(if hour < 12 { "AM" } else { "PM" }),
    )
}
pub fn degrees(t: Option<f64>, f: bool) -> String {
    t.filter(|v| v.is_finite())
        .map(|c| {
            let n = (if f { c * 1.8 + 32. } else { c }).round() as i32;
            format!("{n:+}°{}", if f { "F" } else { "C" })
        })
        .unwrap_or_else(|| "—".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_formats() {
        assert_eq!(clock(0, 5, true), ("12:05".into(), Some("AM")));
        assert_eq!(clock(12, 0, true), ("12:00".into(), Some("PM")));
        assert_eq!(clock(13, 8, true), ("1:08".into(), Some("PM")));
        assert_eq!(clock(23, 59, false), ("23:59".into(), None));
    }
    #[test]
    fn weather_units() {
        assert_eq!(degrees(Some(0.), true), "+32°F");
        assert_eq!(degrees(Some(-40.), true), "-40°F");
        assert_eq!(degrees(Some(4.4), true), "+40°F");
        assert_eq!(degrees(Some(4.4), false), "+4°C");
        assert_eq!(degrees(None, true), "—");
    }
    #[test]
    fn scale_fit_and_resize() {
        assert_eq!(fit_scale(1.25, 120, (1920, 1040), (690, 360)), 1.5);
        assert!(fit_scale(2., 150, (800, 700), (418, 544)) <= 700. / 544.);
        assert_eq!(drag_zoom(1., (27, 35), (270., 350.), 1.), 110);
        assert_eq!(drag_zoom(1., (-41, 27), (-406., 266.), 1.), 110);
        assert_eq!(drag_zoom(1., (20000, 20000), (270., 350.), 1.), MAX_ZOOM);
        assert!(grip_at(true, (406, 532), 15, 519));
        assert!(grip_at(false, (540, 350), 525, 334));
        assert!(!grip_at(false, (540, 350), 270, 334));
    }
}

// Preserve the original three-icon rail and remove one slot for each hidden category.
pub fn device_width(devices: [bool; 3]) -> i32 {
    let count = devices.iter().filter(|&&v| v).count() as i32;
    if count == 0 {
        0
    } else {
        5 + 29 * count
    }
}
pub fn side_device_reduction(devices: [bool; 3]) -> i32 {
    29 * devices.iter().filter(|&&v| !v).count() as i32
}
pub fn device_setting_hit(x: i32, y: i32) -> Option<usize> {
    if !(25..515).contains(&x) || !(110..266).contains(&y) {
        return None;
    }
    let row = (y - 110) / 54;
    ((y - 110) % 54 < 48 && row < 3).then_some(row as usize)
}
#[cfg(test)]
#[test]
fn compact_device_layout() {
    for mask in 0..8 {
        let devices = std::array::from_fn(|i| mask & (1 << i) != 0);
        let n = devices.iter().filter(|&&v| v).count() as i32;
        assert_eq!(device_width(devices), if n == 0 { 0 } else { 5 + 29 * n });
        assert_eq!(side_device_reduction(devices), 29 * (3 - n));
        let width = crate::personal::IDLE_WIDTH + device_width(devices);
        let start = crate::personal::peripheral_left(crate::personal::IDLE_WIDTH);
        if n > 0 {
            assert!(start + (n - 1) * 29 + 23 <= width - 80);
        }
        let height = crate::dock::compact_side(false, false, false, false, false).1
            - side_device_reduction(devices);
        assert!(height >= 94);
        if n > 0 {
            let first = height - (crate::dock::SIDE_DEVICE_OFFSET - side_device_reduction(devices))
                + crate::dock::SIDE_DEVICE_INSET;
            assert!(first + (n - 1) * 29 + 25 < height - 50);
        }
    }
    for i in 0..3 {
        assert_eq!(device_setting_hit(450, 120 + i as i32 * 54), Some(i));
    }
    assert_eq!(device_setting_hit(450, 159), None);
}
