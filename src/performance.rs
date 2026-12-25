// Scheduling decisions independent of the platform. Active animations retain
// their existing refresh rate. Idle ticks use a normal message wait.
pub const IDLE_US: u64 = 50_000;
pub const HIDDEN_US: u64 = 100_000;
pub fn precise_wait(interval_us: u64) -> bool {
    interval_us < 33_333
}
pub fn normal_wait_ms(remaining_us: u64) -> u32 {
    remaining_us.div_ceil(1_000).clamp(1, u32::MAX as u64) as u32
}
pub fn audio_interval(active_source: bool, wave: bool) -> std::time::Duration {
    std::time::Duration::from_millis(if !active_source {
        200
    } else if wave {
        16
    } else {
        120
    })
}
pub fn fallback_interval(need: bool, visible: bool) -> std::time::Duration {
    std::time::Duration::from_millis(if need && visible {
        650
    } else if need {
        2000
    } else {
        1000
    })
}
pub fn need_body(pending: bool, expanded: bool, transition_visible: bool) -> bool {
    pending && (expanded || transition_visible)
}
pub fn marquee_needed(measured: Option<f32>, available: f32) -> bool {
    measured.map_or(true, |m| m > available)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn waits() {
        assert!(!precise_wait(IDLE_US));
        assert!(!precise_wait(HIDDEN_US));
        assert!(precise_wait(4167));
        assert!(precise_wait(1852));
        assert_eq!(normal_wait_ms(1852), 2);
        assert_eq!(normal_wait_ms(1), 1);
    }
    #[test]
    fn render_hidden_body() {
        assert!(!need_body(true, false, false));
        assert!(need_body(true, true, false));
        assert!(need_body(true, false, true));
        assert!(!need_body(false, true, true));
    }
    #[test]
    fn audio() {
        assert_eq!(audio_interval(true, true).as_millis(), 16);
        assert_eq!(audio_interval(true, false).as_millis(), 120);
        assert_eq!(audio_interval(false, false).as_millis(), 200);
    }
    #[test]
    fn fallback_still_polls() {
        assert_eq!(fallback_interval(true, true).as_millis(), 650);
        assert_eq!(fallback_interval(true, false).as_millis(), 2000);
        assert_eq!(fallback_interval(false, false).as_millis(), 1000);
    }
    #[test]
    fn marquee() {
        assert!(!marquee_needed(Some(40.), 50.));
        assert!(marquee_needed(Some(51.), 50.));
        assert!(marquee_needed(None, 50.));
        assert!(!marquee_needed(Some(50.), 50.));
    }
}
