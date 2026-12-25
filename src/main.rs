#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod airpods;
#[cfg(target_os = "windows")]
mod audio;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod bluetooth;
#[cfg(target_os = "windows")]
mod desktop_media;
mod device_names;
mod dock;
mod fps;
#[cfg(test)]
#[path = "../vendor/batteryhub/src/drivers/lamzu_identity.rs"]
mod lamzu_identity_tests;
mod layout_settings;
mod locale;
#[cfg(target_os = "windows")]
mod media;
mod metrics;
#[cfg(target_os = "windows")]
mod native;
#[cfg(target_os = "windows")]
mod notifications;
mod offline;
mod performance;
#[cfg(windows)]
mod peripheral;
mod personal;
mod preferences;
mod resample;
mod security;
mod text_view;
mod translator;
#[cfg(windows)]
mod tray;
#[cfg(any(windows, test))]
mod tray_events;
fn cpu_load(old: (u64, u64, u64), new: (u64, u64, u64)) -> Option<u32> {
    let (id, k, u) = (
        new.0.checked_sub(old.0)?,
        new.1.checked_sub(old.1)?,
        new.2.checked_sub(old.2)?,
    );
    let total = k.checked_add(u)?;
    if total == 0 || id > total {
        return None;
    }
    Some(((total - id) as f64 * 100.0 / total as f64).round() as u32)
}
fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn interpolate(a: i32, b: i32, t: f32) -> i32 {
    (a as f32 + (b - a) as f32 * smoothstep(t)).round() as i32
}
#[derive(Clone, Copy)]
struct Motion {
    from: (i32, i32),
    to: (i32, i32),
    start: std::time::Instant,
}
impl Motion {
    fn new(size: (i32, i32), now: std::time::Instant) -> Self {
        Self {
            from: size,
            to: size,
            start: now,
        }
    }
    fn progress(&self, now: std::time::Instant) -> f32 {
        if self.from == self.to {
            1.
        } else {
            (now.saturating_duration_since(self.start).as_secs_f32() / 0.30).clamp(0., 1.)
        }
    }
    fn at(&self, now: std::time::Instant) -> (i32, i32) {
        let t = self.progress(now);
        (
            interpolate(self.from.0, self.to.0, t),
            interpolate(self.from.1, self.to.1, t),
        )
    }
    fn retarget(&mut self, to: (i32, i32), now: std::time::Instant) {
        if self.to != to {
            self.from = self.at(now);
            self.to = to;
            self.start = now;
        }
    }
}
fn frame_opacities(openness: f32) -> (u32, u32) {
    (
        (255. * (1. - smoothstep(openness / 0.55))).round() as u32,
        (255. * smoothstep((openness - 0.08) / 0.65)).round() as u32,
    )
}
fn premul(v: u32, alpha: u32) -> u32 {
    let alpha = alpha.min(255);
    let r = ((v >> 16) & 255) * alpha / 255;
    let g = ((v >> 8) & 255) * alpha / 255;
    let b = (v & 255) * alpha / 255;
    (alpha << 24) | (r << 16) | (g << 8) | b
}
const NAV_WIDTHS: [i32; 7] = [49, 61, 67, 67, 57, 65, 82];
fn nav_rect_order(order: &[usize; 7], slot: usize) -> (i32, i32) {
    (
        14 + order[..slot].iter().map(|i| NAV_WIDTHS[*i]).sum::<i32>(),
        NAV_WIDTHS[order[slot]],
    )
}
fn nav_rect(i: usize) -> (i32, i32) {
    nav_rect_order(&crate::preferences::DEFAULT_ORDER, i)
}
fn nav_hit_order(order: &[usize; 7], x: i32, y: i32) -> Option<usize> {
    if !(10..45).contains(&y) {
        return None;
    }
    for i in 0..7 {
        let (l, w) = nav_rect_order(order, i);
        if (l..l + w).contains(&x) {
            return Some(order[i]);
        }
    }
    if (465..494).contains(&x) {
        Some(8)
    } else if (495..527).contains(&x) {
        Some(9)
    } else {
        None
    }
}
fn nav_hit(x: i32, y: i32) -> Option<usize> {
    nav_hit_order(&crate::preferences::DEFAULT_ORDER, x, y)
}
fn refresh_target(hz: u32) -> u32 {
    if hz <= 1 {
        60
    } else {
        hz.min(540)
    }
}
fn frame_micros(hz: u32) -> u64 {
    (1_000_000u64 + refresh_target(hz) as u64 / 2) / refresh_target(hz) as u64
}
fn settings_hit(tab: usize, x: i32, y: i32) -> Option<usize> {
    if tab == 6 {
        for (top, ids) in crate::layout_settings::MENU_ROWS {
            if (top..top + 40).contains(&y) {
                if (25..264).contains(&x) {
                    return Some(ids[0]);
                }
                if (276..515).contains(&x) {
                    return Some(ids[1]);
                }
            }
        }
        if (313..340).contains(&y) {
            if (25..335).contains(&x) {
                return Some(9);
            }
            if (345..515).contains(&x) {
                return Some(15);
            }
        }
    }
    if tab == 13 && (225..265).contains(&y) {
        if (25..264).contains(&x) {
            return Some(16);
        }
        if (276..515).contains(&x) {
            return Some(17);
        }
    }
    if tab == 4 && (276..515).contains(&x) && (287..326).contains(&y) {
        return Some(17);
    }
    if tab == 17 && (25..116).contains(&x) && (57..94).contains(&y) {
        return Some(13);
    }
    if tab == 18 && (25..116).contains(&x) && (57..94).contains(&y) {
        return Some(17);
    }
    if tab == 16 && (25..116).contains(&x) && (57..94).contains(&y) {
        return Some(13);
    }
    if matches!(tab, 7 | 8 | 11 | 12 | 13 | 14 | 15)
        && (25..116).contains(&x)
        && (57..94).contains(&y)
    {
        return Some(6);
    }
    None
}

const SLIDER_START: i32 = 48;
const SLIDER_END: i32 = 492;
fn slider_value(x: i32) -> u8 {
    (((x - SLIDER_START).clamp(0, SLIDER_END - SLIDER_START) * 100
        + (SLIDER_END - SLIDER_START) / 2)
        / (SLIDER_END - SLIDER_START)) as u8
}
fn slider_x(value: u8) -> i32 {
    SLIDER_START + ((SLIDER_END - SLIDER_START) * value.min(100) as i32 + 50) / 100
}
fn transparency_alpha(value: u8, openness: f32) -> u32 {
    let base = (100 - value.min(100)) as f32 * 2.55;
    let expanded = base.max(102.);
    (base + (expanded - base) * smoothstep(openness)).round() as u32
}
fn alert_duration(text: &str) -> std::time::Duration {
    std::time::Duration::from_secs(if text.starts_with("Перевод: ") {
        5
    } else {
        15
    })
}

fn fullscreen(r: [i32; 4], m: [i32; 4]) -> bool {
    r[0] <= m[0] + 2 && r[1] <= m[1] + 2 && r[2] >= m[2] - 2 && r[3] >= m[3] - 2
}
// Pointer state is independent of the selected tab and foreground app.
#[derive(Default)]
struct Hover {
    dismissed: bool,
    reveal_until: Option<std::time::Instant>,
}
impl Hover {
    fn reveal(&mut self, now: std::time::Instant) {
        self.dismissed = false;
        self.reveal_until = Some(now + std::time::Duration::from_secs(3));
    }
    fn dismiss(&mut self) {
        self.dismissed = true;
        self.reveal_until = None;
    }
    fn expanded(&mut self, inside: bool, now: std::time::Instant) -> bool {
        if self.dismissed {
            if !inside {
                self.dismissed = false;
            }
            return false;
        }
        if inside {
            self.reveal_until = None;
            return true;
        }
        self.reveal_until.is_some_and(|until| now < until)
    }
}
fn inside_rect(p: [i32; 2], r: [i32; 4]) -> bool {
    p[0] >= r[0] && p[0] < r[2] && p[1] >= r[1] && p[1] < r[3]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu() {
        assert_eq!(cpu_load((10, 20, 30), (20, 40, 50)), Some(75));
        assert_eq!(cpu_load((0, 0, 0), (1, 0, 0)), None);
    }
    #[test]
    fn animation() {
        let n = std::time::Instant::now();
        let mut m = Motion::new((204, 37), n);
        m.retarget((540, 350), n);
        assert_eq!(m.at(n), (204, 37));
        let mid = n + std::time::Duration::from_millis(150);
        assert_eq!(m.at(mid), (372, 194));
        let before = m.at(mid);
        m.retarget((204, 37), mid);
        assert_eq!(m.at(mid), before);
        assert_eq!(m.at(mid + std::time::Duration::from_millis(300)), (204, 37));
    }
    #[test]
    fn crossfade() {
        assert_eq!(frame_opacities(0.), (255, 0));
        assert_eq!(frame_opacities(1.), (0, 255));
        for i in 1..100 {
            let p = frame_opacities(i as f32 / 100.);
            let prev = frame_opacities((i - 1) as f32 / 100.);
            assert!(p.0 <= prev.0 && p.1 >= prev.1);
            assert!(p.0 + p.1 > 0);
        }
    }
    #[test]
    fn premultiplied_edges() {
        assert_eq!(premul(0x00ffffff, 0), 0);
        assert_eq!(premul(0x00ffffff, 128), 0x80808080);
        assert_eq!(premul(0x00123456, 255), 0xff123456);
    }
    #[test]
    fn navigation() {
        for i in 0..7 {
            let (x, w) = nav_rect(i);
            assert_eq!(nav_hit(x + w / 2, 20), Some(i));
        }
        assert_eq!(nav_hit(475, 20), Some(8));
        assert_eq!(nav_hit(510, 20), Some(9));
        assert_eq!(nav_hit(480, 60), None);
    }
    #[test]
    fn hover_leaves_and_returns() {
        let mut h = Hover::default();
        let n = std::time::Instant::now();
        assert!(!h.expanded(false, n));
        assert!(h.expanded(true, n));
        assert!(h.expanded(true, n));
        assert!(!h.expanded(false, n));
        assert!(h.expanded(true, n));
        assert!(!h.expanded(false, n));
    }
    #[test]
    fn reveal_without_sticky_pin() {
        let mut h = Hover::default();
        let n = std::time::Instant::now();
        h.reveal(n);
        assert!(h.expanded(false, n));
        assert!(h.expanded(true, n));
        assert!(!h.expanded(false, n));
        h.reveal(n);
        assert!(!h.expanded(false, n + std::time::Duration::from_secs(4)));
    }
    #[test]
    fn dismiss_then_reenter() {
        let mut h = Hover::default();
        let n = std::time::Instant::now();
        h.dismiss();
        assert!(!h.expanded(true, n));
        assert!(!h.expanded(false, n));
        assert!(h.expanded(true, n));
    }
    #[test]
    fn pointer_bounds() {
        assert!(inside_rect([10, 20], [10, 20, 50, 60]));
        assert!(!inside_rect([50, 20], [10, 20, 50, 60]));
        assert!(!inside_rect([10, 60], [10, 20, 50, 60]));
    }
    #[test]
    fn display_pacing() {
        for (hz, micros) in [
            (60, 16667),
            (75, 13333),
            (120, 8333),
            (144, 6944),
            (165, 6061),
            (240, 4167),
            (360, 2778),
            (480, 2083),
            (540, 1852),
        ] {
            assert_eq!(refresh_target(hz), hz);
            assert_eq!(frame_micros(hz), micros);
        }
        assert_eq!(refresh_target(1000), 540);
        assert_eq!(refresh_target(0), 60);
        assert_eq!(refresh_target(1), 60);
    }
    #[test]
    fn settings_routes() {
        for (top, ids) in crate::layout_settings::MENU_ROWS {
            assert_eq!(settings_hit(6, 100, top + 5), Some(ids[0]));
            assert_eq!(settings_hit(6, 330, top + 5), Some(ids[1]));
            assert_eq!(settings_hit(6, 270, top + 5), None);
        }
        assert_eq!(settings_hit(6, 330, 320), Some(9));
        assert_eq!(settings_hit(6, 400, 320), Some(15));
        assert_eq!(settings_hit(14, 60, 75), Some(6));
        assert_eq!(settings_hit(5, 60, 75), None);
        assert_eq!(settings_hit(13, 100, 240), Some(16));
        assert_eq!(settings_hit(16, 60, 75), Some(13));
        assert_eq!(settings_hit(13, 400, 240), Some(17));
        assert_eq!(settings_hit(4, 400, 300), Some(17));
        assert_eq!(settings_hit(18, 60, 75), Some(17));
    }
    #[test]
    fn transparency() {
        for n in 0..=100 {
            assert_eq!(slider_value(slider_x(n)), n);
        }
        assert_eq!(slider_value(-100), 0);
        assert_eq!(slider_value(600), 100);
        assert_eq!(transparency_alpha(0, 0.), 255);
        assert_eq!(transparency_alpha(50, 0.), 128);
        assert_eq!(transparency_alpha(100, 0.), 0);
        assert_eq!(transparency_alpha(100, 1.), 102);
    }
    #[test]
    fn alert_timeout() {
        assert_eq!(alert_duration("Перевод: hello").as_secs(), 5);
        assert_eq!(alert_duration("Таймер завершён").as_secs(), 15);
    }
    #[test]
    fn game() {
        assert!(fullscreen([0, 0, 1920, 1080], [0, 0, 1920, 1080]));
        assert!(!fullscreen([0, 0, 1920, 1040], [0, 0, 1920, 1080]));
        assert!(fullscreen([-1920, 0, 0, 1080], [-1920, 0, 0, 1080]));
    }
}
#[cfg(not(target_os = "windows"))]
fn main() {}
#[cfg(target_os = "windows")]
fn main() {
    if security::restrict_dll_search() {
        unsafe { win::run() }
    }
}
#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use crate::device_names::{DeviceNames, DeviceReading};
    use crate::personal::{
        compact_width, display_duration, duration, hms, stopwatch_parts, unix_now, wheel_column,
        wheel_detents, wheel_number, Editor, Field, Note, TimeWheel, WheelRoll,
    };
    use crate::translator::{ClipResult, ClipboardMode, Job, JobKind, ResultView, Worker};
    use std::{
        cell::RefCell,
        ffi::c_void,
        mem::zeroed,
        ptr::{null, null_mut as nil},
        time::{Duration, Instant},
    };
    type H = *mut c_void;
    type P = unsafe extern "system" fn(H, u32, usize, isize) -> isize;
    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct Pt {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    #[derive(Default, Copy, Clone)]
    struct R {
        l: i32,
        t: i32,
        r: i32,
        b: i32,
    }
    impl R {
        fn a(self) -> [i32; 4] {
            [self.l, self.t, self.r, self.b]
        }
    }
    fn r(l: i32, t: i32, w: i32, h: i32) -> R {
        R {
            l,
            t,
            r: l + w,
            b: t + h,
        }
    }
    #[repr(C)]
    struct C {
        style: u32,
        proc: Option<P>,
        extra: i32,
        extra_win: i32,
        inst: H,
        icon: H,
        cursor: H,
        bg: H,
        menu: *const u16,
        name: *const u16,
    }
    #[repr(C)]
    struct M {
        hwnd: H,
        msg: u32,
        w: usize,
        l: isize,
        time: u32,
        pt: Pt,
        private: u32,
    }
    #[repr(C)]
    struct Paint {
        dc: H,
        erase: i32,
        rect: R,
        restore: i32,
        inc: i32,
        reserved: [u8; 32],
    }
    #[repr(C)]
    struct Mon {
        size: u32,
        rect: R,
        work: R,
        flags: u32,
    }
    #[repr(C)]
    struct MonEx {
        base: Mon,
        device: [u16; 32],
    }
    #[repr(C)]
    struct Time {
        year: u16,
        month: u16,
        dow: u16,
        day: u16,
        hour: u16,
        min: u16,
        sec: u16,
        ms: u16,
    }
    #[repr(C)]
    struct Mem {
        len: u32,
        load: u32,
        total: u64,
        avail: u64,
        page: u64,
        availpage: u64,
        virt: u64,
        availvirt: u64,
        ext: u64,
    }
    #[repr(C)]
    struct Power {
        ac: u8,
        flags: u8,
        pct: u8,
        save: u8,
        life: u32,
        full: u32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SetProcessDpiAwarenessContext(context: isize) -> i32;
        fn SetProcessDPIAware() -> i32;
        fn GetDpiForWindow(w: H) -> u32;
        fn RegisterClassW(c: *const C) -> u16;
        fn CreateWindowExW(
            e: u32,
            c: *const u16,
            n: *const u16,
            s: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            p: H,
            m: H,
            i: H,
            v: H,
        ) -> H;
        fn DefWindowProcW(w: H, m: u32, wp: usize, l: isize) -> isize;
        fn TranslateMessage(m: *const M) -> i32;
        fn DispatchMessageW(m: *const M) -> isize;
        fn PeekMessageW(m: *mut M, w: H, min: u32, max: u32, remove: u32) -> i32;
        fn MsgWaitForMultipleObjectsEx(
            count: u32,
            handles: *const H,
            ms: u32,
            mask: u32,
            flags: u32,
        ) -> u32;
        fn UpdateLayeredWindow(
            w: H,
            dst: H,
            pos: *const Pt,
            size: *const Pt,
            src: H,
            origin: *const Pt,
            key: u32,
            blend: *const u32,
            flags: u32,
        ) -> i32;
        fn ShowWindow(w: H, n: i32) -> i32;
        fn SetWindowPos(w: H, after: H, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn SetCursor(h: H) -> H;
        fn DestroyWindow(w: H) -> i32;
        fn PostQuitMessage(n: i32);
        fn GetCursorPos(p: *mut Pt) -> i32;
        fn GetWindowRect(w: H, r: *mut R) -> i32;
        fn GetForegroundWindow() -> H;
        fn GetClassNameW(w: H, s: *mut u16, n: i32) -> i32;
        fn MonitorFromPoint(p: Pt, flags: u32) -> H;
        fn GetMonitorInfoW(m: H, i: *mut Mon) -> i32;

        fn LoadCursorW(h: H, n: *const u16) -> H;
        fn BeginPaint(w: H, p: *mut Paint) -> H;
        fn EndPaint(w: H, p: *const Paint) -> i32;
        fn FillRect(dc: H, r: *const R, b: H) -> i32;
        fn keybd_event(vk: u8, scan: u8, flags: u32, info: usize);
        fn RegisterHotKey(w: H, id: i32, mods: u32, key: u32) -> i32;
        fn UnregisterHotKey(w: H, id: i32) -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, h: H) -> H;
        fn MessageBoxW(w: H, text: *const u16, title: *const u16, flags: u32) -> i32;
        fn OpenClipboard(w: H) -> i32;
        fn GetClipboardData(format: u32) -> H;
        fn CloseClipboard() -> i32;
        fn GetWindowThreadProcessId(w: H, p: *mut u32) -> u32;
        fn EnumWindows(cb: unsafe extern "system" fn(H, isize) -> i32, p: isize) -> i32;
        fn SetCapture(w: H) -> H;
        fn ReleaseCapture() -> i32;
        fn GetKeyState(key: i32) -> i16;
        fn AddClipboardFormatListener(w: H) -> i32;
        fn RemoveClipboardFormatListener(w: H) -> i32;
        fn GetClipboardSequenceNumber() -> u32;
        fn RegisterClipboardFormatW(name: *const u16) -> u32;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn IsWindow(w: H) -> i32;
        fn SetFocus(w: H) -> H;
        fn IsWindowVisible(w: H) -> i32;
        fn SetForegroundWindow(w: H) -> i32;
        fn IsIconic(w: H) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn CreateWaitableTimerExW(a: H, n: *const u16, flags: u32, access: u32) -> H;
        fn SetWaitableTimer(
            h: H,
            due: *const i64,
            period: i32,
            callback: H,
            arg: H,
            resume: i32,
        ) -> i32;
        fn GetUserDefaultUILanguage() -> u16;
        fn CreateMutexW(security: H, owner: i32, name: *const u16) -> H;
        fn GetLastError() -> u32;
        fn CloseHandle(h: H) -> i32;
        fn GetModuleHandleW(s: *const u16) -> H;
        fn GlobalAlloc(flags: u32, size: usize) -> H;
        fn GlobalFree(h: H) -> H;
        fn GlobalLock(h: H) -> H;
        fn GlobalUnlock(h: H) -> i32;
        fn GlobalSize(h: H) -> usize;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
        fn QueryFullProcessImageNameW(p: H, flags: u32, s: *mut u16, n: *mut u32) -> i32;
        fn GetSystemTimes(i: *mut u64, k: *mut u64, u: *mut u64) -> i32;
        fn GlobalMemoryStatusEx(m: *mut Mem) -> i32;
        fn GetLocalTime(t: *mut Time);
        fn GetSystemPowerStatus(p: *mut Power) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteW(
            w: H,
            op: *const u16,
            file: *const u16,
            args: *const u16,
            dir: *const u16,
            n: i32,
        ) -> H;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn CreateDIBSection(
            dc: H,
            info: *const u32,
            usage: u32,
            bits: *mut H,
            section: H,
            offset: u32,
        ) -> H;
        fn GdiFlush() -> i32;
        fn BitBlt(
            dst: H,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            src: H,
            sx: i32,
            sy: i32,
            rop: u32,
        ) -> i32;
        fn CreateSolidBrush(c: u32) -> H;
        fn DeleteObject(o: H) -> i32;
        fn SelectObject(dc: H, o: H) -> H;
        fn CreateCompatibleDC(dc: H) -> H;
        fn DeleteDC(dc: H) -> i32;
        fn StretchDIBits(
            dc: H,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            raw: *const u8,
            info: *const u32,
            usage: u32,
            rop: u32,
        ) -> i32;

        fn SetStretchBltMode(dc: H, mode: i32) -> i32;
        fn SetBrushOrgEx(dc: H, x: i32, y: i32, old: *mut Pt) -> i32;

    }
    #[link(name = "msimg32")]
    extern "system" {
        fn AlphaBlend(
            dst: H,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            src: H,
            sx: i32,
            sy: i32,
            sw: i32,
            sh: i32,
            blend: u32,
        ) -> i32;
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    const fn color(r: u32, g: u32, b: u32) -> u32 {
        r | (g << 8) | (b << 16)
    }
    const BLACK: u32 = color(21, 21, 23);
    const CARD: u32 = color(38, 38, 41);
    const WHITE: u32 = color(244, 244, 247);
    const MUTED: u32 = color(165, 165, 174);
    #[derive(Clone, PartialEq, Eq)]
    struct CompactSnapshot {
        clock: String,
        period: Option<&'static str>,
        phase: crate::metrics::DayPhase,
        devices: [crate::metrics::Indicator; 3],
        body: CompactBody,
    }
    #[derive(Clone, PartialEq, Eq)]
    enum CompactBody {
        Idle,
        Alert(String),
        Chrono,
        Game(Option<u32>, Option<u32>, Option<u32>, String),
        Media(String, String, String, bool, usize),
        Notification(String, String),
    }
    struct State {
        device_names: DeviceNames,
        device_list: Vec<DeviceReading>,
        device_scroll: usize,
        device_edit: Option<DeviceReading>,
        device_input: Editor,
        device_back: usize,
        compact_devices: [bool; 3],
        compact_snapshot: Option<CompactSnapshot>,
        zoom: u16,
        clock12: bool,
        fahrenheit: bool,
        clock_period: Option<&'static str>,
        resize: Option<ResizeDrag>,
        dock: crate::dock::Dock,
        drag: Option<DockDrag>,
        order: [usize; 7],
        language: String,
        custom_games: Vec<String>,
        game_config: String,
        game_hwnd: H,
        game_pid: u32,
        active_game: String,
        game_checked: Instant,
        game_input: Editor,
        game_scroll: usize,
        fps_monitor: crate::fps::Monitor,
        saved_preferences: crate::preferences::UiPrefs,
        prefs_last: Instant,
        size: (i32, i32),
        motion: Motion,
        refresh_hz: u32,
        animation_start: Option<Instant>,
        animation_frames: u32,
        last_present_rate: Option<u32>,
        dirty: bool,
        exp: bool,
        visible: bool,
        last: Instant,
        old: Option<(u64, u64, u64)>,
        cpu: Option<u32>,
        ram_used: Option<f64>,
        battery: Option<u8>,
        clock: String,
        day: String,
        phase: crate::metrics::DayPhase,
        music_revision: u64,
        wave: [f32; 5],
        marquee_title: String,
        marquee_phase: f32,
        volume_drag: bool,
        audio_scroll: usize,
        charge_scroll: usize,
        seek_drag: Option<(String, String, u32)>,
        visual_phase: f32,
        visual_last: Instant,
        scale: f32,
        mon: R,
        stats: std::sync::Arc<std::sync::Mutex<crate::native::Stats>>,
        show_in_games: bool,
        tab: usize,
        hover: Hover,
        manual_hide: bool,
        in_game: bool,
        deadline: Option<Instant>,
        paused: Option<u32>,
        stopwatch: Option<Instant>,
        stopwatch_elapsed: Duration,
        stopwatch_redraw: Instant,
        last_timer_value: u32,
        timer_ready: bool,
        wheel: Option<TimeWheel>,
        wheel_drag: Option<(usize, i32, bool)>,
        wheel_motion: Option<[WheelRoll; 3]>,
        wheel_rolling: bool,
        wheel_delta: [i32; 3],
        dnd: bool,
        notes: Vec<Note>,
        notes_scroll: usize,
        timer_input: Editor,
        note_input: Editor,
        delay_input: Editor,
        editor: Option<Field>,
        text_drag: Option<Field>,
        transparency: u8,
        opacity_drag: bool,
        previous_focus: H,
        pending_high: Option<u16>,
        input_status: String,
        alerts: std::collections::VecDeque<String>,
        alert: Option<(String, Instant)>,
        trans: std::sync::Arc<std::sync::Mutex<ResultView>>,
        worker: Worker,
        trans_revision: u64,
        manual_due: Option<Instant>,
        clip_mode: ClipboardMode,
        clip_due: Option<Instant>,
        clip_retries: u8,
        clip_seq: u32,
        clip_preview: Option<ClipResult>,
        translate_input: Editor,
        source_lang: String,
        target_lang: String,
        output_scroll: usize,
        input_scroll: Option<usize>,
        translation_wheel: [i32; 2],
        translation_scroll_drag: Option<bool>,
        hotkeys: usize,
    }
    thread_local! {static S:RefCell<Option<State>>=const{RefCell::new(None)};}
    #[derive(Clone, Copy)]
    struct DockDrag {
        start: Pt,
        grab: [i32; 2],
        position: [i32; 2],
        moved: bool,
        pending: bool,
    }
    #[derive(Clone, Copy)]
    struct ResizeDrag {
        start: Pt,
        scale: f32,
        dpi: f32,
        vector: (f32, f32),
        pending: bool,
    }
    unsafe fn monitor(h: H) -> Option<Mon> {
        let mut m: Mon = zeroed();
        m.size = std::mem::size_of::<Mon>() as u32;
        (!h.is_null() && GetMonitorInfoW(h, &mut m) != 0).then_some(m)
    }
    unsafe fn dock_monitor(dock: crate::dock::Dock) -> H {
        MonitorFromPoint(
            Pt {
                x: dock.monitor[0],
                y: dock.monitor[1],
            },
            2,
        )
    }
    unsafe fn current_refresh(h: H) -> u32 {
        use windows::{
            core::PCWSTR,
            Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS},
        };
        let mut m: MonEx = zeroed();
        m.base.size = std::mem::size_of::<MonEx>() as u32;
        if h.is_null() || GetMonitorInfoW(h, (&mut m as *mut MonEx).cast()) == 0 {
            return 0;
        }
        let mut mode: DEVMODEW = zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(PCWSTR(m.device.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode)
            .as_bool()
        {
            mode.dmDisplayFrequency
        } else {
            0
        }
    }
    unsafe fn update(s: &mut State) {
        let h = dock_monitor(s.dock);
        s.refresh_hz = current_refresh(h);
        if let Some(m) = monitor(h) {
            s.mon = m.work;
        }
        let (mut i, mut k, mut u) = (0, 0, 0);
        if GetSystemTimes(&mut i, &mut k, &mut u) != 0 {
            let n = (i, k, u);
            if let Some(o) = s.old {
                s.cpu = cpu_load(o, n)
            }
            s.old = Some(n)
        }
        let mut mem: Mem = zeroed();
        mem.len = std::mem::size_of::<Mem>() as u32;
        if GlobalMemoryStatusEx(&mut mem) != 0 {
            s.ram_used = crate::metrics::used_ram_gib(mem.total, mem.avail);
        }
        let mut p: Power = zeroed();
        s.battery = if GetSystemPowerStatus(&mut p) != 0 && p.flags & 128 == 0 && p.pct <= 100 {
            Some(p.pct)
        } else {
            None
        };
        refresh_clock(s);
        s.last = Instant::now();
    }
    unsafe fn refresh_clock(s: &mut State) {
        let mut t: Time = zeroed();
        GetLocalTime(&mut t);
        s.phase = crate::metrics::day_phase(t.hour);
        (s.clock, s.clock_period) = crate::layout_settings::clock(t.hour, t.min, s.clock12);
        s.day = format!("{:02}.{:02}.{}", t.day, t.month, t.year);
    }
    unsafe fn game(w: H, s: &mut State) -> bool {
        let h = GetForegroundWindow();
        if h.is_null() || h == w {
            s.game_hwnd = nil();
            s.active_game.clear();
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        if h != s.game_hwnd
            || pid != s.game_pid
            || s.game_checked.elapsed() > Duration::from_secs(2)
        {
            s.game_hwnd = h;
            s.game_pid = pid;
            s.game_checked = Instant::now();
            s.active_game = crate::desktop_media::process_name(pid)
                .unwrap_or_default()
                .to_lowercase();
        }
        crate::preferences::is_game(&s.active_game, &s.game_config, &s.custom_games)
    }

    #[repr(C)]
    struct GpStartup {
        version: u32,
        debug: H,
        background: i32,
        external: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct FPoint {
        x: f32,
        y: f32,
    }
    #[repr(C)]
    struct FloatRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    }
    #[link(name = "gdiplus")]
    extern "system" {
        fn GdiplusStartup(token: *mut usize, input: *const GpStartup, output: H) -> i32;
        fn GdiplusShutdown(token: usize);
        fn GdipCreateFromHDC(dc: H, g: *mut H) -> i32;
        fn GdipDeleteGraphics(g: H) -> i32;
        fn GdipSetPageUnit(g: H, unit: i32) -> i32;
        fn GdipSetSmoothingMode(g: H, mode: i32) -> i32;
        fn GdipSetTextRenderingHint(g: H, hint: i32) -> i32;
        fn GdipSetClipRect(g: H, x: f32, y: f32, w: f32, h: f32, mode: i32) -> i32;
        fn GdipCreateSolidFill(argb: u32, b: *mut H) -> i32;
        fn GdipCreateLineBrush(
            a: *const FPoint,
            b: *const FPoint,
            c1: u32,
            c2: u32,
            wrap: i32,
            brush: *mut H,
        ) -> i32;
        fn GdipDeleteBrush(b: H) -> i32;
        fn GdipCreatePath(mode: i32, p: *mut H) -> i32;
        fn GdipAddPathArc(p: H, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
        fn GdipAddPathBezier(
            p: H,
            x1: f32,
            y1: f32,
            x2: f32,
            y2: f32,
            x3: f32,
            y3: f32,
            x4: f32,
            y4: f32,
        ) -> i32;
        fn GdipClosePathFigure(p: H) -> i32;
        fn GdipFillPath(g: H, b: H, p: H) -> i32;
        fn GdipDeletePath(p: H) -> i32;
        fn GdipFillRectangle(g: H, b: H, x: f32, y: f32, w: f32, h: f32) -> i32;
        fn GdipCreateFontFamilyFromName(n: *const u16, collection: H, f: *mut H) -> i32;
        fn GdipDeleteFontFamily(f: H) -> i32;
        fn GdipCreateFont(f: H, size: f32, style: i32, unit: i32, font: *mut H) -> i32;
        fn GdipDeleteFont(f: H) -> i32;
        fn GdipStringFormatGetGenericTypographic(s: *mut H) -> i32;
        fn GdipSetStringFormatFlags(s: H, flags: i32) -> i32;
        fn GdipMeasureString(
            g: H,
            text: *const u16,
            len: i32,
            font: H,
            rect: *const FloatRect,
            format: H,
            bounds: *mut FloatRect,
            fitted: *mut i32,
            lines: *mut i32,
        ) -> i32;
        fn GdipCreateStringFormat(flags: i32, lang: u16, s: *mut H) -> i32;
        fn GdipSetStringFormatAlign(s: H, align: i32) -> i32;
        fn GdipSetStringFormatLineAlign(s: H, align: i32) -> i32;
        fn GdipSetStringFormatTrimming(s: H, trim: i32) -> i32;
        fn GdipDeleteStringFormat(s: H) -> i32;
        fn GdipDrawString(
            g: H,
            text: *const u16,
            len: i32,
            font: H,
            rect: *const FloatRect,
            format: H,
            brush: H,
        ) -> i32;
        fn GdipFillEllipse(g: H, b: H, x: f32, y: f32, w: f32, h: f32) -> i32;
        fn GdipDrawLine(g: H, p: H, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
        fn GdipFillPolygon(g: H, b: H, points: *const FPoint, count: i32, mode: i32) -> i32;
        fn GdipCreatePen1(argb: u32, width: f32, unit: i32, p: *mut H) -> i32;
        fn GdipSetPenStartCap(p: H, cap: i32) -> i32;
        fn GdipSetPenEndCap(p: H, cap: i32) -> i32;
        fn GdipDeletePen(p: H) -> i32;
        fn GdipDrawEllipse(g: H, p: H, x: f32, y: f32, w: f32, h: f32) -> i32;
        fn GdipDrawArc(g: H, p: H, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    }
    fn argb(c: u32) -> u32 {
        0xff000000 | ((c & 255) << 16) | (c & 0xff00) | ((c >> 16) & 255)
    }
    thread_local! {static SIDE_PAINT:std::cell::Cell<(f32,bool)>=const{std::cell::Cell::new((0.,false))};}
    fn side_label_style(h: i32, c: u32) -> (i32, u32) {
        let (scale, _) = SIDE_PAINT.with(|p| p.get());
        if scale <= 0. {
            return (h, c);
        }
        (
            crate::resample::side_label(h, scale),
            if c == MUTED { color(187, 187, 196) } else { c },
        )
    }
    unsafe fn graphics(dc: H) -> H {
        let mut g = nil();
        if GdipCreateFromHDC(dc, &mut g) != 0 {
            return nil();
        }
        GdipSetPageUnit(g, 2);
        GdipSetSmoothingMode(g, 4);
        GdipSetTextRenderingHint(g, if SIDE_PAINT.with(|p| p.get().1) { 4 } else { 3 });
        g
    }
    unsafe fn boxc(dc: H, z: R, c: u32, rad: i32) {
        let g = graphics(dc);
        if g.is_null() {
            return;
        }
        let mut b = nil();
        if GdipCreateSolidFill(argb(c), &mut b) == 0 {
            let (x, y, w, h) = (
                z.l as f32,
                z.t as f32,
                (z.r - z.l) as f32,
                (z.b - z.t) as f32,
            );
            let d = (rad as f32).min(w).min(h);
            let mut path = nil();
            if d >= 2. && GdipCreatePath(0, &mut path) == 0 {
                GdipAddPathArc(path, x, y, d, d, 180., 90.);
                GdipAddPathArc(path, x + w - d, y, d, d, 270., 90.);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0., 90.);
                GdipAddPathArc(path, x, y + h - d, d, d, 90., 90.);
                GdipClosePathFigure(path);
                GdipFillPath(g, b, path);
                GdipDeletePath(path);
            } else if w > 0. && h > 0. {
                GdipFillRectangle(g, b, x, y, w, h);
            }
            GdipDeleteBrush(b);
        }
        GdipDeleteGraphics(g);
    }
    unsafe fn draw_text(
        dc: H,
        s: &str,
        z: R,
        h: i32,
        bold: bool,
        c: u32,
        center: bool,
        multi: bool,
    ) {
        draw_text_clipped(dc, s, z, h, bold, c, center, multi, None)
    }
    unsafe fn draw_text_clipped(
        dc: H,
        s: &str,
        z: R,
        h: i32,
        bold: bool,
        c: u32,
        center: bool,
        multi: bool,
        clip: Option<R>,
    ) {
        draw_text_font(dc, s, z, h, bold, c, center, multi, clip, "Segoe UI")
    }
    unsafe fn draw_text_font(
        dc: H,
        s: &str,
        z: R,
        h: i32,
        bold: bool,
        c: u32,
        center: bool,
        multi: bool,
        clip: Option<R>,
        font_name: &str,
    ) {
        if s.is_empty() || z.r <= z.l || z.b <= z.t {
            return;
        }
        let g = graphics(dc);
        if g.is_null() {
            return;
        }
        if let Some(q) = clip {
            GdipSetClipRect(
                g,
                q.l as f32,
                q.t as f32,
                (q.r - q.l) as f32,
                (q.b - q.t) as f32,
                0,
            );
        }
        let mut family = nil();
        let mut font = nil();
        let mut format = nil();
        let mut brush = nil();
        if GdipCreateFontFamilyFromName(wide(font_name).as_ptr(), nil(), &mut family) == 0
            && GdipCreateFont(
                family,
                h.max(1) as f32,
                if bold { 1 } else { 0 },
                2,
                &mut font,
            ) == 0
            && GdipCreateStringFormat(if multi { 0 } else { 0x1000 }, 0, &mut format) == 0
            && GdipCreateSolidFill(argb(c), &mut brush) == 0
        {
            GdipSetStringFormatAlign(format, if center { 1 } else { 0 });
            GdipSetStringFormatLineAlign(format, if multi { 0 } else { 1 });
            GdipSetStringFormatTrimming(format, 3);
            let v: Vec<u16> = s.encode_utf16().collect();
            let layout = FloatRect {
                x: z.l as f32 - 1.,
                y: z.t as f32,
                w: (z.r - z.l) as f32 + 2.,
                h: (z.b - z.t) as f32,
            };
            GdipDrawString(g, v.as_ptr(), v.len() as i32, font, &layout, format, brush);
        }
        if !brush.is_null() {
            GdipDeleteBrush(brush);
        }
        if !format.is_null() {
            GdipDeleteStringFormat(format);
        }
        if !font.is_null() {
            GdipDeleteFont(font);
        }
        if !family.is_null() {
            GdipDeleteFontFamily(family);
        }
        GdipDeleteGraphics(g);
    }
    unsafe fn rawtxt(dc: H, s: &str, z: R, h: i32, b: bool, c: u32, center: bool) {
        let (h, c) = side_label_style(h, c);
        draw_text(dc, s, z, h, b, c, center, false)
    }
    unsafe fn txt(dc: H, s: &str, z: R, h: i32, b: bool, c: u32, center: bool) {
        let (h, c) = side_label_style(h, c);
        draw_text(dc, &crate::locale::tr(s), z, h, b, c, center, false)
    }
    fn pc(v: Option<u32>) -> String {
        v.map(|v| format!("{v}%")).unwrap_or("…".into())
    }
    const TABS: [&str; 7] = [
        "Дом",
        "Таймер",
        "Система",
        "Заметки",
        "Заряд",
        "Перевод",
        "Настройки",
    ];
    const GREEN: u32 = color(108, 220, 164);
    unsafe fn ring(dc: H, z: R, pct: u32, col: u32, stroke: i32) {
        let g = graphics(dc);
        if g.is_null() {
            return;
        }
        let mut pen = nil();
        let (x, y, w, h) = (
            z.l as f32,
            z.t as f32,
            (z.r - z.l) as f32,
            (z.b - z.t) as f32,
        );
        if GdipCreatePen1(argb(color(57, 57, 62)), stroke.max(1) as f32, 2, &mut pen) == 0 {
            GdipDrawEllipse(g, pen, x, y, w, h);
            GdipDeletePen(pen);
        }
        if pct > 0 && GdipCreatePen1(argb(col), stroke.max(1) as f32, 2, &mut pen) == 0 {
            GdipDrawArc(g, pen, x, y, w, h, -90., pct.min(100) as f32 * 3.6);
            GdipDeletePen(pen);
        }
        GdipDeleteGraphics(g);
    }
    // Resolution-independent weather and time-of-day pictograms, no emoji font dependencies.
    struct Icon {
        g: H,
        x: f32,
        y: f32,
        u: f32,
    }
    impl Icon {
        unsafe fn new(dc: H, z: R) -> Option<Self> {
            let g = graphics(dc);
            if g.is_null() {
                return None;
            }
            Some(Self {
                g,
                x: z.l as f32,
                y: z.t as f32,
                u: ((z.r - z.l).min(z.b - z.t)) as f32 / 32.,
            })
        }
        unsafe fn dot(&self, x: f32, y: f32, d: f32, c: u32) {
            let mut b = nil();
            if GdipCreateSolidFill(argb(c), &mut b) == 0 {
                GdipFillEllipse(
                    self.g,
                    b,
                    self.x + x * self.u,
                    self.y + y * self.u,
                    d * self.u,
                    d * self.u,
                );
                GdipDeleteBrush(b);
            }
        }
        unsafe fn rect(&self, x: f32, y: f32, w: f32, h: f32, c: u32) {
            let mut b = nil();
            if GdipCreateSolidFill(argb(c), &mut b) == 0 {
                GdipFillRectangle(
                    self.g,
                    b,
                    self.x + x * self.u,
                    self.y + y * self.u,
                    w * self.u,
                    h * self.u,
                );
                GdipDeleteBrush(b);
            }
        }
        unsafe fn line(&self, x: f32, y: f32, x2: f32, y2: f32, w: f32, c: u32) {
            let mut p = nil();
            if GdipCreatePen1(argb(c), (w * self.u).max(1.), 2, &mut p) == 0 {
                GdipDrawLine(
                    self.g,
                    p,
                    self.x + x * self.u,
                    self.y + y * self.u,
                    self.x + x2 * self.u,
                    self.y + y2 * self.u,
                );
                GdipDeletePen(p);
            }
        }
        unsafe fn polygon(&self, p: &[(f32, f32)], c: u32) {
            let pts: Vec<FPoint> = p
                .iter()
                .map(|&(x, y)| FPoint {
                    x: self.x + x * self.u,
                    y: self.y + y * self.u,
                })
                .collect();
            let mut b = nil();
            if GdipCreateSolidFill(argb(c), &mut b) == 0 {
                GdipFillPolygon(self.g, b, pts.as_ptr(), pts.len() as i32, 0);
                GdipDeleteBrush(b);
            }
        }
        unsafe fn star(&self, x: f32, y: f32, d: f32, c: u32) {
            self.polygon(
                &[
                    (x, y - d),
                    (x + d * 0.28, y - d * 0.28),
                    (x + d, y),
                    (x + d * 0.28, y + d * 0.28),
                    (x, y + d),
                    (x - d * 0.28, y + d * 0.28),
                    (x - d, y),
                    (x - d * 0.28, y - d * 0.28),
                ],
                c,
            );
        }
        // Continuous Bezier silhouettes and resolution-independent gradients.
        unsafe fn gradient(&self, x: f32, y: f32, h: f32, top: u32, bottom: u32) -> H {
            let a = FPoint {
                x: self.x + x * self.u,
                y: self.y + y * self.u,
            };
            let b = FPoint {
                x: a.x,
                y: a.y + h.max(0.5) * self.u,
            };
            let mut brush = nil();
            if GdipCreateLineBrush(&a, &b, argb(top), argb(bottom), 0, &mut brush) != 0 {
                GdipCreateSolidFill(argb(top), &mut brush);
            }
            brush
        }
        unsafe fn grad_dot(&self, x: f32, y: f32, d: f32, top: u32, bottom: u32) {
            let b = self.gradient(x, y, d, top, bottom);
            if !b.is_null() {
                GdipFillEllipse(
                    self.g,
                    b,
                    self.x + x * self.u,
                    self.y + y * self.u,
                    d * self.u,
                    d * self.u,
                );
                GdipDeleteBrush(b);
            }
        }
        unsafe fn soft_line(&self, x: f32, y: f32, x2: f32, y2: f32, w: f32, c: u32) {
            let mut p = nil();
            if GdipCreatePen1(argb(c), (w * self.u).max(0.75), 2, &mut p) == 0 {
                GdipSetPenStartCap(p, 2);
                GdipSetPenEndCap(p, 2);
                GdipDrawLine(
                    self.g,
                    p,
                    self.x + x * self.u,
                    self.y + y * self.u,
                    self.x + x2 * self.u,
                    self.y + y2 * self.u,
                );
                GdipDeletePen(p);
            }
        }
        unsafe fn shape(
            &self,
            ox: f32,
            oy: f32,
            k: f32,
            start: (f32, f32),
            segments: &[[f32; 6]],
            height: f32,
            top: u32,
            bottom: u32,
        ) {
            let mut path = nil();
            if GdipCreatePath(0, &mut path) != 0 {
                return;
            }
            let x = |v: f32| self.x + (ox + v * k) * self.u;
            let y = |v: f32| self.y + (oy + v * k) * self.u;
            let (mut px, mut py) = start;
            for a in segments {
                GdipAddPathBezier(
                    path,
                    x(px),
                    y(py),
                    x(a[0]),
                    y(a[1]),
                    x(a[2]),
                    y(a[3]),
                    x(a[4]),
                    y(a[5]),
                );
                px = a[4];
                py = a[5];
            }
            GdipClosePathFigure(path);
            let b = self.gradient(ox, oy, height * k, top, bottom);
            if !b.is_null() {
                GdipFillPath(self.g, b, path);
                GdipDeleteBrush(b);
            }
            GdipDeletePath(path);
        }
        unsafe fn grad_polygon(&self, p: &[(f32, f32)], y: f32, h: f32, top: u32, bottom: u32) {
            let pts: Vec<FPoint> = p
                .iter()
                .map(|&(x, y)| FPoint {
                    x: self.x + x * self.u,
                    y: self.y + y * self.u,
                })
                .collect();
            let b = self.gradient(0., y, h, top, bottom);
            if !b.is_null() {
                GdipFillPolygon(self.g, b, pts.as_ptr(), pts.len() as i32, 0);
                GdipDeleteBrush(b);
            }
        }
        unsafe fn sun(&self, x: f32, y: f32, rad: f32) {
            let c = color(255, 195, 82);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sn, cs) = a.sin_cos();
                self.soft_line(
                    x + cs * (rad + 2.4),
                    y + sn * (rad + 2.4),
                    x + cs * (rad + 5.6),
                    y + sn * (rad + 5.6),
                    1.8,
                    c,
                );
            }
            self.grad_dot(
                x - rad,
                y - rad,
                rad * 2.,
                color(255, 240, 152),
                color(255, 158, 52),
            );
        }
        unsafe fn moon(&self, x: f32, y: f32, r: f32) {
            self.shape(
                x - r,
                y - r,
                r,
                (1.54, 0.02),
                &[
                    [0.72, -0.09, 0.00, 0.43, 0.00, 1.08],
                    [0.00, 1.71, 0.48, 2.0, 1.02, 2.0],
                    [1.50, 2.0, 1.89, 1.74, 1.98, 1.40],
                    [1.48, 1.55, 0.89, 1.27, 0.89, 0.77],
                    [0.89, 0.41, 1.13, 0.13, 1.54, 0.02],
                ],
                2.0,
                color(240, 247, 255),
                color(155, 185, 234),
            );
        }
        unsafe fn cloud(&self, x: f32, y: f32, k: f32, top: u32, bottom: u32) {
            self.shape(
                x,
                y,
                k,
                (6.6, 18.),
                &[
                    [2.7, 18., 0.4, 15.1, 0.4, 11.6],
                    [0.4, 7.9, 3.3, 5.0, 7.4, 5.0],
                    [8.6, 1.5, 11.7, 0., 15.0, 0.],
                    [19.0, 0., 21.9, 3., 22.1, 6.5],
                    [26.3, 6.5, 28.8, 9.3, 28.8, 12.2],
                    [28.8, 15.5, 26.0, 18., 22.5, 18.],
                    [17.2, 18., 11.9, 18., 6.6, 18.],
                ],
                18.,
                top,
                bottom,
            );
        }
        unsafe fn rain_drop(&self, x: f32, y: f32, icy: bool) {
            let (a, b) = if icy {
                (color(229, 250, 255), color(115, 191, 240))
            } else {
                (color(140, 223, 255), color(35, 132, 238))
            };
            self.shape(
                x - 3.1,
                y,
                1.,
                (5.4, 0.),
                &[
                    [5.9, 2.4, 5.9, 4.4, 4.7, 6.1],
                    [3.5, 7.8, 0.7, 7.5, 0.2, 5.9],
                    [-0.4, 4.2, 1.6, 2.1, 5.4, 0.],
                ],
                7.5,
                a,
                b,
            );
        }
        unsafe fn flake(&self, x: f32, y: f32) {
            let c = color(219, 240, 255);
            for i in 0..3 {
                let a = i as f32 * std::f32::consts::PI / 3.;
                let (sn, cs) = a.sin_cos();
                self.soft_line(
                    x + cs * 3.1,
                    y + sn * 3.1,
                    x - cs * 3.1,
                    y - sn * 3.1,
                    1.1,
                    c,
                );
            }
        }
    }
    impl Drop for Icon {
        fn drop(&mut self) {
            unsafe {
                GdipDeleteGraphics(self.g);
            }
        }
    }
    unsafe fn time_icon(dc: H, z: R, phase: crate::metrics::DayPhase) {
        use crate::metrics::DayPhase::*;
        let Some(i) = Icon::new(dc, z) else { return };
        match phase {
            Day => i.sun(16., 16., 8.),
            Night => {
                i.moon(14., 17., 10.);
                i.star(25., 6., 3., color(226, 235, 255));
                i.star(27., 16., 2., color(226, 235, 255));
            }
            Dawn | Dusk => {
                i.sun(10., 20., 5.);
                i.moon(22., 10., 8.);
                i.star(29., 24., 2.7, color(226, 235, 255));
                i.star(4., 5., 1.8, color(226, 235, 255));
            }
        }
    }
    unsafe fn weather_icon(dc: H, z: R, kind: crate::metrics::WeatherKind, day: bool) {
        use crate::metrics::WeatherKind::*;
        let Some(i) = Icon::new(dc, z) else { return };
        let top = color(234, 243, 255);
        let bottom = color(145, 169, 198);
        let ice = color(218, 239, 255);
        match kind {
            Unknown => {}
            Clear => {
                if day {
                    i.sun(16., 16., 8.)
                } else {
                    i.moon(14., 17., 10.);
                    i.star(26., 7., 3., ice)
                }
            }
            PartlyCloudy => {
                if day {
                    i.sun(12., 11., 6.)
                } else {
                    i.moon(12., 11., 8.);
                    i.star(23., 4., 2.4, ice);
                }
                i.cloud(5., 14., 0.89, top, bottom);
            }
            Cloudy => {
                i.cloud(1., 4., 0.86, color(154, 183, 211), color(91, 115, 149));
                i.cloud(3., 10., 0.97, top, bottom);
            }
            Fog => {
                i.cloud(2., 1., 0.97, top, bottom);
                for (y, c) in [
                    (23., color(178, 204, 226)),
                    (27., color(138, 170, 200)),
                    (31., color(100, 131, 162)),
                ] {
                    i.soft_line(5., y, 27., y, 1.7, c);
                }
            }
            Rain | FreezingRain | Snow | Thunder => {
                i.cloud(1.5, 1.2, 1.0, top, bottom);
                match kind {
                    Rain | FreezingRain => {
                        for (x, y) in [(8., 22.), (17., 24.), (26., 22.)] {
                            i.rain_drop(x, y, kind == FreezingRain);
                        }
                    }
                    Snow => {
                        for (x, y) in [(8., 25.), (17., 27.), (26., 25.)] {
                            i.flake(x, y);
                        }
                    }
                    Thunder => i.grad_polygon(
                        &[
                            (16., 17.),
                            (11., 25.),
                            (17., 25.),
                            (14., 32.),
                            (24., 21.),
                            (18., 21.),
                            (21., 17.),
                        ],
                        17.,
                        15.,
                        color(255, 238, 124),
                        color(255, 157, 45),
                    ),
                    _ => (),
                }
            }
        }
    }

    unsafe fn peripheral_glyph(dc: H, z: R, kind: usize, c: u32) {
        let Some(i) = Icon::new(dc, z) else { return };
        match kind {
            0 => {
                i.shape(
                    0.,
                    0.,
                    1.,
                    (16., 3.),
                    &[
                        [9., 3., 7., 9., 7., 15.],
                        [7., 23., 10., 29., 16., 29.],
                        [22., 29., 25., 23., 25., 15.],
                        [25., 9., 23., 3., 16., 3.],
                    ],
                    29.,
                    c,
                    c,
                );
                i.soft_line(16., 4., 16., 13., 1.8, BLACK);
                i.soft_line(8., 15., 24., 15., 1.5, BLACK);
            }
            1 => {
                let mut p = nil();
                if GdipCreatePen1(argb(c), (3.2 * i.u).max(1.), 2, &mut p) == 0 {
                    GdipDrawArc(
                        i.g,
                        p,
                        i.x + 5. * i.u,
                        i.y + 4. * i.u,
                        22. * i.u,
                        23. * i.u,
                        180.,
                        180.,
                    );
                    GdipDeletePen(p);
                }
                i.shape(
                    0.,
                    0.,
                    1.,
                    (5., 15.),
                    &[
                        [1., 15., 1., 26., 5., 27.],
                        [10., 28., 12., 24., 12., 21.],
                        [12., 16., 10., 14., 5., 15.],
                    ],
                    29.,
                    c,
                    c,
                );
                i.shape(
                    0.,
                    0.,
                    1.,
                    (27., 15.),
                    &[
                        [31., 15., 31., 26., 27., 27.],
                        [22., 28., 20., 24., 20., 21.],
                        [20., 16., 22., 14., 27., 15.],
                    ],
                    29.,
                    c,
                    c,
                );
            }
            _ => {
                i.shape(
                    0.,
                    0.,
                    1.,
                    (10., 8.),
                    &[
                        [4., 8., 3., 14., 2., 21.],
                        [1., 28., 6., 30., 10., 24.],
                        [12., 21., 20., 21., 22., 24.],
                        [26., 30., 31., 28., 30., 21.],
                        [29., 14., 28., 8., 22., 8.],
                        [19., 8., 13., 8., 10., 8.],
                    ],
                    30.,
                    c,
                    c,
                );
                i.soft_line(9., 13., 9., 20., 2.2, BLACK);
                i.soft_line(5.5, 16.5, 12.5, 16.5, 2.2, BLACK);
                for (x, y) in [(23., 13.), (26., 16.), (23., 19.), (20., 16.)] {
                    i.dot(x - 1.1, y - 1.1, 2.2, BLACK);
                }
            }
        }
    }
    unsafe fn compact_peripherals(dc: H, s: &State, width: i32, stats: &crate::native::Stats) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let a = device_indicators(stats);
        let start = crate::personal::peripheral_left(
            width - crate::layout_settings::device_width(s.compact_devices),
        );
        for (slot, (j, p)) in a
            .iter()
            .enumerate()
            .filter(|(j, _)| s.compact_devices[*j])
            .enumerate()
        {
            let x = start + slot as i32 * 29;
            let c = if p.connected {
                GREEN
            } else if p.known {
                color(234, 103, 110)
            } else {
                MUTED
            };
            let ring_color = match p.percent {
                Some(0..=20) => color(240, 111, 106),
                Some(21..=45) => color(230, 190, 101),
                _ => GREEN,
            };
            if let Some(pct) = p.percent {
                ring(dc, r(f(x), f(7), f(23), f(23)), pct, ring_color, f(2));
            } else {
                ring(dc, r(f(x), f(7), f(23), f(23)), 0, c, f(1));
            }
            peripheral_glyph(dc, r(f(x + 4), f(11), f(15), f(15)), j, c);
        }
    }
    unsafe fn compact_clock(dc: H, s: &State, left: i32, width: i32) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let size = if width < 75 { 14 } else { 18 };
        time_icon(
            dc,
            r(f(left + 3), f((37 - size) / 2), f(size), f(size)),
            s.phase,
        );
        let x = left + size + 6;
        let w = (width - size - 7).max(1);
        if let Some(period) = s.clock_period {
            txt(
                dc,
                &s.clock,
                r(f(x), f(3), f(w), f(19)),
                f(13),
                true,
                WHITE,
                true,
            );
            txt(
                dc,
                period,
                r(f(x), f(21), f(w), f(12)),
                f(8),
                true,
                MUTED,
                true,
            );
        } else {
            txt(
                dc,
                &s.clock,
                r(f(x), 0, f(w), f(37)),
                f(if width < 75 { 12 } else { 14 }),
                true,
                WHITE,
                true,
            );
        }
    }
    unsafe fn compact_wave(dc: H, s: &State, width: i32) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let x = width / 2 - 23;
        let br = CreateSolidBrush(BLACK);
        FillRect(dc, &r(f(x), f(6), f(35), f(25)), br);
        DeleteObject(br);
        for (j, v) in s.wave.iter().enumerate() {
            let h = (3. + v.clamp(0., 1.) * 17.).round() as i32;
            boxc(
                dc,
                r(f(x + 3 + j as i32 * 6), f((37 - h) / 2), f(3), f(h)),
                WHITE,
                f(3),
            );
        }
    }
    fn compact_media_visible(s: &State, stats: &crate::native::Stats) -> bool {
        !stats.title.is_empty()
            && s.alert.is_none()
            && !timer_active(s)
            && !stopwatch_active(s)
            && !(s.show_in_games && s.in_game)
    }
    fn wave_visible(s: &State, stats: &crate::native::Stats) -> bool {
        stats.playing && compact_media_visible(s, stats)
    }
    thread_local! {static MARQUEE_METRIC:RefCell<(String,f32,f32)>=RefCell::new((String::new(),0.,0.));}
    unsafe fn title_width(dc: H, title: &str, scale: f32) -> f32 {
        MARQUEE_METRIC.with(|cache| {
            let mut c = cache.borrow_mut();
            if c.0 == title && c.1 == scale {
                return c.2;
            }
            let mut width = title.chars().count() as f32 * 7. * scale;
            let g = graphics(dc);
            if !g.is_null() {
                let mut family = nil();
                let mut font = nil();
                let mut format = nil();
                if GdipCreateFontFamilyFromName(wide("Segoe UI").as_ptr(), nil(), &mut family) == 0
                    && GdipCreateFont(family, (13. * scale).round(), 1, 2, &mut font) == 0
                    && GdipCreateStringFormat(0x1000 | 0x800, 0, &mut format) == 0
                {
                    let v: Vec<u16> = title.encode_utf16().collect();
                    let layout = FloatRect {
                        x: 0.,
                        y: 0.,
                        w: 20000.,
                        h: 80. * scale,
                    };
                    let mut bounds = FloatRect {
                        x: 0.,
                        y: 0.,
                        w: 0.,
                        h: 0.,
                    };
                    if GdipMeasureString(
                        g,
                        v.as_ptr(),
                        v.len() as i32,
                        font,
                        &layout,
                        format,
                        &mut bounds,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    ) == 0
                        && bounds.w > 0.
                    {
                        width = bounds.w;
                    }
                }
                if !format.is_null() {
                    GdipDeleteStringFormat(format);
                }
                if !font.is_null() {
                    GdipDeleteFont(font);
                }
                if !family.is_null() {
                    GdipDeleteFontFamily(family);
                }
                GdipDeleteGraphics(g);
            }
            *c = (title.into(), scale, width);
            width
        })
    }
    fn compact_marquee_needed(
        s: &State,
        compact: (i32, i32),
        stats: &crate::native::Stats,
    ) -> bool {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let available = if s.dock.vertical() {
            f(compact.0 - 12)
        } else {
            let base = compact.0 - crate::layout_settings::device_width(s.compact_devices);
            let left = if stats.cover.is_some() { 43 } else { 29 };
            f((base / 2 - 28 - left).max(1))
        };
        let measured = MARQUEE_METRIC.with(|cell| {
            let c = cell.borrow();
            (c.0 == stats.title && c.1 == s.scale).then_some(c.2)
        });
        crate::performance::marquee_needed(measured, available as f32)
    }
    unsafe fn compact_title(dc: H, s: &State, width: i32, stats: &crate::native::Stats) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let left = if stats.cover.is_some() { 43 } else { 29 };
        let right = width / 2 - 28;
        let area = r(f(left), 0, f((right - left).max(1)), f(37));
        let br = CreateSolidBrush(BLACK);
        FillRect(dc, &area, br);
        DeleteObject(br);
        let size = f(13);
        let measured = title_width(dc, &stats.title, s.scale);
        if measured <= ((area.r - area.l) as f32) {
            rawtxt(dc, &stats.title, area, size, true, WHITE, false);
            return;
        }
        let step = measured + f(20) as f32;
        let offset = ((s.marquee_phase - 0.65).max(0.) * 34. * s.scale) % step;
        let x = area.l as f32 - offset;
        for dx in [0., step] {
            draw_text_clipped(
                dc,
                &stats.title,
                r(
                    (x + dx).round() as i32,
                    0,
                    (measured + f(12) as f32).ceil() as i32,
                    f(37),
                ),
                size,
                true,
                WHITE,
                false,
                false,
                Some(area),
            );
        }
    }
    const VOLUME_START: i32 = 54;
    const VOLUME_END: i32 = 145;
    fn volume_at(x: i32) -> f32 {
        ((x - VOLUME_START) as f32 / (VOLUME_END - VOLUME_START) as f32).clamp(0., 1.)
    }
    unsafe fn draw_volume(dc: H, s: &State, stats: &crate::native::Stats) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        if let Some(i) = Icon::new(dc, zp(27, 286, 20, 20)) {
            let c = if stats.app_volume.is_some() {
                WHITE
            } else {
                MUTED
            };
            i.polygon(
                &[
                    (5., 12.),
                    (10., 12.),
                    (17., 6.),
                    (17., 26.),
                    (10., 20.),
                    (5., 20.),
                ],
                c,
            );
            i.line(21., 11., 25., 16., 1.5, c);
            i.line(25., 16., 21., 21., 1.5, c);
        }
        boxc(
            dc,
            zp(VOLUME_START, 295, VOLUME_END - VOLUME_START, 4),
            CARD,
            f(4),
        );
        if let Some(v) = stats.app_volume {
            let x = VOLUME_START
                + ((VOLUME_END - VOLUME_START) as f32 * v.clamp(0., 1.)).round() as i32;
            if x > VOLUME_START {
                boxc(dc, zp(VOLUME_START, 295, x - VOLUME_START, 4), WHITE, f(4));
            }
            boxc(dc, zp(x - 4, 293, 8, 8), WHITE, f(8));
            txt(
                dc,
                &format!("{}%", (v * 100.).round() as u32),
                zp(VOLUME_START, 304, VOLUME_END - VOLUME_START, 18),
                f(10),
                false,
                MUTED,
                true,
            );
        } else {
            txt(
                dc,
                "Выбрать",
                zp(VOLUME_START, 304, VOLUME_END - VOLUME_START, 18),
                f(10),
                false,
                MUTED,
                true,
            );
        }
    }
    fn save_preferences(s: &mut State) {
        let timer = if timer_active(s) {
            s.saved_preferences.timer.clone()
        } else if s.timer_input.text.is_empty() || duration(&s.timer_input.text).is_some() {
            s.timer_input.text.clone()
        } else {
            s.saved_preferences.timer.clone()
        };
        let p = crate::preferences::UiPrefs {
            tab: if s.tab <= 6 {
                s.tab
            } else if s.tab == 10 {
                0
            } else {
                6
            },
            dnd: s.dnd,
            source: s.source_lang.clone(),
            timer,
            language: s.language.clone(),
            order: s.order,
            games: s.custom_games.clone(),
            zoom: s.zoom,
            clock12: s.clock12,
            fahrenheit: s.fahrenheit,
            compact_devices: s.compact_devices,
        };
        if p != s.saved_preferences && crate::preferences::save_ui(&p) {
            s.saved_preferences = p;
        }
        s.prefs_last = Instant::now();
    }
    fn commit_app_volume(s: &State) {
        if let Ok(a) = s.stats.lock() {
            if let Some(v) = a.app_volume {
                crate::audio::remember_volume(
                    &a.source,
                    &a.audio_target,
                    (v.clamp(0., 1.) * 100.).round() as u8,
                );
            }
        }
    }
    fn set_app_volume(s: &mut State, x: i32) {
        let v = volume_at(x);
        if let Ok(mut a) = s.stats.lock() {
            if a.app_volume.is_some() && !a.source.is_empty() {
                crate::audio::set_volume(&a.source, &a.audio_target, v);
                a.app_volume = Some(v);
                a.media_revision = a.media_revision.wrapping_add(1);
                s.dirty = true;
            }
        }
    }

    fn write_media_diagnostics(s: &mut State) {
        if let Ok(a) = s.stats.lock() {
            let source = a.source.rsplit(['\\', '/']).next().unwrap_or("");
            let choices = a
                .audio_candidates
                .iter()
                .map(|c| format!("{} active={}", c.exe, c.active))
                .collect::<Vec<_>>()
                .join("\n");
            let data=format!("IsleCue 0.1.1\nSource: {source}\nAudio target: {}\nAudio errors: {}\n{}\n{}\nNative duration={} seek={}\nAudio candidates:\n{choices}\n",a.audio_target,a.audio_debug,a.timeline_debug,a.desktop_debug,a.duration,a.seek);
            let path = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|p| p.join("media-diagnostics.txt")))
                .unwrap_or_else(|| "media-diagnostics.txt".into());
            s.input_status = if std::fs::write(path, data).is_ok() {
                "Файл media-diagnostics.txt сохранён рядом с EXE".into()
            } else {
                "Не удалось сохранить диагностику".into()
            };
            s.dirty = true;
        }
    }
    unsafe fn draw_media_progress(dc: H, s: &State, stats: &crate::native::Stats) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let br = CreateSolidBrush(color(27, 27, 30));
        FillRect(dc, &zp(24, 240, 492, 33), br);
        DeleteObject(br);
        let shown = s
            .seek_drag
            .as_ref()
            .filter(|(source, title, _)| *source == stats.source && *title == stats.title)
            .map(|(_, _, p)| *p)
            .unwrap_or(stats.pos);
        let bar = 370;
        boxc(dc, zp(74, 255, bar, 4), CARD, f(4));
        if stats.duration > 0 {
            let len = (shown.min(stats.duration) as f64 / stats.duration as f64 * bar as f64)
                .round() as i32;
            if len > 0 {
                boxc(
                    dc,
                    zp(74, 255, len, 4),
                    if stats.seek { GREEN } else { WHITE },
                    f(4),
                );
                if stats.seek {
                    boxc(dc, zp(74 + len - 4, 252, 9, 9), WHITE, f(9));
                }
            }
        } else if stats.playing {
            let t = (s.visual_phase * 0.46).fract();
            let u = if t < 0.5 { t * 2. } else { (1. - t) * 2. };
            let left = 74 + ((bar - 52) as f32 * u).round() as i32;
            boxc(dc, zp(left, 255, 52, 4), color(145, 160, 155), f(4));
        }
        let pos = if stats.position_estimated && !stats.title.is_empty() {
            format!("~{}", time_fmt(stats.pos))
        } else if stats.title.is_empty() {
            "—:—".into()
        } else {
            time_fmt(shown)
        };
        let end = if stats.duration == 0 {
            "—:—".into()
        } else {
            time_fmt(stats.duration)
        };
        txt(dc, &pos, zp(24, 244, 49, 28), f(11), false, MUTED, true);
        txt(dc, &end, zp(451, 244, 60, 28), f(11), false, MUTED, true);
    }
    unsafe fn media_icon(dc: H, z: R, j: usize, playing: bool) {
        let Some(i) = Icon::new(dc, z) else { return };
        let c = if j == 2 { BLACK } else { WHITE };
        match j {
            0 => i.line(8., 16., 24., 16., 2.6, c),
            1 => {
                i.rect(5., 8., 2.8, 16., c);
                i.polygon(&[(26., 7.), (9., 16.), (26., 25.)], c);
            }
            2 => {
                if playing {
                    i.rect(9., 7., 5., 18., c);
                    i.rect(18., 7., 5., 18., c);
                } else {
                    i.polygon(&[(10., 6.), (25., 16.), (10., 26.)], c);
                }
            }
            3 => {
                i.polygon(&[(6., 7.), (23., 16.), (6., 25.)], c);
                i.rect(24., 8., 2.8, 16., c);
            }
            4 => {
                i.line(8., 16., 24., 16., 2.6, c);
                i.line(16., 8., 16., 24., 2.6, c);
            }
            _ => {
                let c = MUTED;
                i.dot(6., 6., 20., c);
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::FRAC_PI_4;
                    let (sn, cs) = a.sin_cos();
                    i.line(
                        16. + cs * 9.,
                        16. + sn * 9.,
                        16. + cs * 13.,
                        16. + sn * 13.,
                        3.,
                        c,
                    );
                }
                i.dot(11., 11., 10., color(27, 27, 30));
            }
        }
    }
    unsafe fn artwork(dc: H, z: R, stats: &crate::native::Stats) -> bool {
        let Some(p) = stats.cover.as_ref() else {
            return false;
        };
        let n = if p.len() == 512 * 512 * 4 {
            512
        } else if p.len() == 256 * 256 * 4 {
            256
        } else {
            return false;
        };
        let info: [u32; 10] = [
            40,
            n as u32,
            (-n) as u32,
            (32 << 16) | 1,
            0,
            (n * n * 4) as u32,
            0,
            0,
            0,
            0,
        ];
        SetStretchBltMode(dc, 4);
        SetBrushOrgEx(dc, 0, 0, nil());
        StretchDIBits(
            dc,
            z.l,
            z.t,
            z.r - z.l,
            z.b - z.t,
            0,
            0,
            n,
            n,
            p.as_ptr(),
            info.as_ptr(),
            0,
            0x00cc0020,
        ) != 0
    }
    fn time_fmt(n: u32) -> String {
        format!("{:02}:{:02}", n / 60, n % 60)
    }
    fn remain(s: &State) -> u32 {
        s.deadline
            .map(|x| {
                x.saturating_duration_since(Instant::now())
                    .as_millis()
                    .div_ceil(1000)
                    .min(u32::MAX as u128) as u32
            })
            .or(s.paused)
            .unwrap_or(0)
    }
    fn timer_active(s: &State) -> bool {
        s.deadline.is_some() || s.paused.is_some()
    }
    fn stopwatch_active(s: &State) -> bool {
        s.stopwatch.is_some() || !s.stopwatch_elapsed.is_zero()
    }
    fn stopwatch(s: &State) -> Duration {
        s.stopwatch_elapsed
            .saturating_add(s.stopwatch.map(|x| x.elapsed()).unwrap_or_default())
    }
    fn timer_value(s: &State) -> u32 {
        if s.deadline.is_some() || s.paused.is_some() {
            remain(s)
        } else if s.timer_ready {
            duration(&s.timer_input.text).unwrap_or(0)
        } else {
            0
        }
    }
    fn open_wheel(s: &mut State) {
        let v = if s.deadline.is_some() || s.paused.is_some() {
            remain(s)
        } else {
            duration(&s.timer_input.text).unwrap_or(0)
        };
        let wheel = TimeWheel::from_secs(v);
        let now = Instant::now();
        s.wheel_motion = Some(wheel.values.map(|n| WheelRoll::new(n, now)));
        s.wheel = Some(wheel);
        s.wheel_rolling = false;
        s.wheel_delta = [0; 3];
        s.editor = None;
        s.wheel_drag = None;
        s.input_status.clear();
    }
    fn wheel_step(s: &mut State, col: usize, delta: i32) {
        if delta == 0 {
            return;
        }
        if let Some(w) = s.wheel.as_mut() {
            w.adjust(col, delta);
            if let Some(rolls) = s.wheel_motion.as_mut() {
                rolls[col].advance(delta, Instant::now());
            }
            s.wheel_rolling = true;
            s.dirty = true;
        }
    }
    fn apply_wheel(s: &mut State) -> bool {
        let Some(secs) = s.wheel.as_ref().and_then(TimeWheel::seconds) else {
            s.input_status = "Выбери время от 1 секунды до 7 суток.".into();
            return false;
        };
        s.timer_input.set(&hms(secs as u64));
        s.timer_ready = true;
        s.deadline = None;
        s.paused = None;
        s.wheel = None;
        s.wheel_drag = None;
        s.wheel_motion = None;
        s.input_status.clear();
        true
    }

    fn notes_path() -> std::path::PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.join("notes.tsv")))
            .unwrap_or_else(|| "notes.tsv".into())
    }
    fn transparency_path() -> std::path::PathBuf {
        notes_path().with_file_name("transparency.ini")
    }
    fn load_transparency() -> u8 {
        std::fs::read_to_string(transparency_path())
            .ok()
            .and_then(|t| t.trim().parse::<u8>().ok())
            .unwrap_or(0)
            .min(100)
    }
    fn save_transparency(s: &State) {
        let _ = std::fs::write(transparency_path(), s.transparency.to_string());
    }
    fn slider_hit(s: &State, x: i32, y: i32) -> bool {
        s.tab == 13 && s.exp && fully_open(s) && (33..508).contains(&x) && (278..320).contains(&y)
    }
    fn slide(s: &mut State, x: i32) {
        let v = slider_value(x);
        if v != s.transparency {
            s.transparency = v;
            s.dirty = true;
        }
    }
    fn load_notes() -> Vec<Note> {
        std::fs::read_to_string(notes_path())
            .map(|t| personal::decode_notes(&t))
            .unwrap_or_default()
    }
    fn save_notes(s: &mut State) -> bool {
        let path = notes_path();
        let tmp = path.with_extension("tsv.tmp");
        match std::fs::write(&tmp, personal::encode_notes(&s.notes))
            .and_then(|_| std::fs::rename(&tmp, &path))
        {
            Ok(()) => true,
            Err(_) => {
                s.input_status = "Не удалось сохранить заметки на диск.".into();
                false
            }
        }
    }
    fn note_first(s: &State) -> usize {
        s.notes.len().saturating_sub(4 + s.notes_scroll)
    }
    fn editor_mut(s: &mut State, f: Field) -> &mut Editor {
        match f {
            Field::Timer => &mut s.timer_input,
            Field::Note => &mut s.note_input,
            Field::Delay => &mut s.delay_input,
            Field::TranslateText => &mut s.translate_input,
            Field::GameExe => &mut s.game_input,
            Field::DeviceName => &mut s.device_input,
        }
    }
    fn reset_timer(s: &mut State) {
        s.deadline = None;
        s.paused = None;
        s.timer_ready = false;
        s.timer_input.set("");
        s.wheel = None;
        s.wheel_motion = None;
        s.wheel_drag = None;
        s.wheel_rolling = false;
        s.wheel_delta = [0; 3];
        s.input_status.clear();
        s.dirty = true;
    }
    fn start_custom(s: &mut State) -> bool {
        let v = duration(&s.timer_input.text);
        if let Some(secs) = v {
            s.deadline = Some(Instant::now() + Duration::from_secs(secs as u64));
            s.paused = None;
            s.timer_ready = false;
            s.wheel = None;
            s.wheel_motion = None;
            s.input_status.clear();
            true
        } else {
            open_wheel(s);
            false
        }
    }
    fn add_game(s: &mut State) -> bool {
        let Some(name) = crate::preferences::game_exe(&s.game_input.text) else {
            s.input_status = "Укажи имя файла игры, например game.exe".into();
            return false;
        };
        if s.custom_games.len() >= 32 {
            s.input_status = "Лимит списка игр".into();
            return false;
        }
        if !s.custom_games.contains(&name) {
            s.custom_games.push(name);
        }
        s.game_input.set("");
        s.input_status = "Игра добавлена".into();
        s.dirty = true;
        save_preferences(s);
        true
    }
    fn add_note(s: &mut State) -> bool {
        let text = personal::clean_text(&s.note_input.text);
        if text.trim().is_empty() {
            s.input_status = "Введите текст заметки.".into();
            return false;
        }
        if s.notes.len() >= personal::MAX_NOTES {
            s.input_status = "Достигнут лимит заметок.".into();
            return false;
        }
        let due = if s.delay_input.text.trim().is_empty() {
            None
        } else {
            let Some(secs) = duration(&s.delay_input.text) else {
                s.input_status = "Укажи время в мин или ММ:СС.".into();
                return false;
            };
            Some(unix_now() + u64::from(secs))
        };
        s.notes.push(Note {
            done: false,
            text,
            due,
        });
        if !save_notes(s) {
            s.notes.pop();
            return false;
        }
        s.notes_scroll = 0;
        s.note_input.set("");
        s.delay_input.set("");
        s.input_status.clear();
        true
    }
    fn enqueue_alert(s: &mut State, text: String) {
        if !s.dnd {
            if s.alert.is_none() {
                let until = Instant::now() + alert_duration(&text);
                s.alert = Some((text, until));
            } else {
                s.alerts.push_back(text);
            }
            s.dirty = true;
        }
    }
    fn refresh_alerts(s: &mut State) {
        if s.dnd {
            if s.alert.take().is_some() {
                s.dirty = true;
            }
            s.alerts.clear();
            return;
        }
        if s.alert
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            s.alert = None;
            s.dirty = true;
        }
        if s.alert.is_none() {
            if let Some(text) = s.alerts.pop_front() {
                let until = Instant::now() + alert_duration(&text);
                s.alert = Some((text, until));
                s.dirty = true;
            }
        }
    }
    fn input_hit(s: &State, x: i32, y: i32) -> Option<Field> {
        match s.tab {
            3 if (25..515).contains(&x) && (99..137).contains(&y) => Some(Field::Note),
            3 if (25..250).contains(&x) && (143..177).contains(&y) => Some(Field::Delay),
            5 if (25..494).contains(&x) && (141..205).contains(&y) => Some(Field::TranslateText),
            12 if (25..375).contains(&x) && (245..279).contains(&y) => Some(Field::GameExe),
            18 if (25..515).contains(&x) && (171..213).contains(&y) => Some(Field::DeviceName),
            _ => None,
        }
    }
    fn swap_languages(s: &mut State) {
        translator::swap(&mut s.source_lang, &mut s.target_lang);
        s.input_status.clear();
        schedule_translation(s, false);
    }
    unsafe fn para(dc: H, s: &str, z: R, h: i32, c: u32) {
        draw_text(dc, s, z, h, false, c, false, true)
    }
    unsafe fn draw_wheel_panel(dc: H, s: &State) {
        let Some(wheel) = s.wheel.as_ref() else {
            return;
        };
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let now = Instant::now();
        let bg = CreateSolidBrush(BLACK);
        FillRect(dc, &zp(25, 101, 234, 94), bg);
        DeleteObject(bg);
        boxc(dc, zp(25, 101, 234, 94), CARD, f(15));
        for (i, label) in ["Часы", "Минуты", "Секунды"].iter().enumerate() {
            let left = 25 + i as i32 * 78;
            txt(dc, label, zp(left, 102, 78, 18), f(10), false, MUTED, true);
            boxc(dc, zp(left + 4, 139, 70, 27), color(61, 61, 66), f(9));
            let pos = s
                .wheel_motion
                .as_ref()
                .map(|rolls| rolls[i].position(now))
                .unwrap_or(wheel.values[i] as f64);
            let index = pos.floor() as i64;
            let clip = zp(left + 1, 120, 76, 70);
            for j in index - 2..=index + 3 {
                let d = (j as f64 - pos).abs();
                if d > 1.85 {
                    continue;
                }
                let cy = 152. + (j as f64 - pos) * 23.;
                let prominence = (1. - d.min(1.)) as f32;
                let size = (13. + 9. * prominence).round() as i32;
                let tone = (165. + 79. * prominence).round() as u32;
                let val = format!("{:02}", wheel_number(i, j));
                let rect = zp(left, (cy - 14.).round() as i32, 78, 28);
                draw_text_clipped(
                    dc,
                    &val,
                    rect,
                    f(size),
                    d < 0.53,
                    color(tone, tone, tone.min(247)),
                    true,
                    false,
                    Some(clip),
                );
            }
        }
    }
    unsafe fn draw_stopwatch_card(dc: H, s: &State) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let bg = CreateSolidBrush(BLACK);
        FillRect(dc, &zp(281, 101, 234, 94), bg);
        DeleteObject(bg);
        boxc(dc, zp(281, 101, 234, 94), CARD, f(15));
        let (main, fraction) = stopwatch_parts(stopwatch(s));
        txt(dc, &main, zp(281, 105, 234, 55), f(34), true, WHITE, true);
        txt(
            dc,
            &format!("{} мкс", fraction.trim_start_matches('.')),
            zp(281, 160, 234, 30),
            f(17),
            true,
            GREEN,
            true,
        );
    }
    unsafe fn draw_compact_timing(dc: H, s: &State, width: i32) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let timer = timer_active(s);
        let sw = stopwatch_active(s);
        let clock_x = width - crate::layout_settings::device_width(s.compact_devices) - 80;
        if timer {
            let value = hms(remain(s) as u64);
            boxc(dc, zp(12, 14, 8, 8), GREEN, f(8));
            txt(dc, "Таймер", zp(28, 0, 65, 37), f(13), true, MUTED, false);
            txt(dc, &value, zp(96, 0, 112, 37), f(16), true, WHITE, false);
        }
        if sw {
            let (main, fraction) = stopwatch_parts(stopwatch(s));
            let value = format!("{main}{fraction}");
            let l = if timer { 211 } else { 12 };
            boxc(dc, zp(l, 14, 8, 8), color(118, 175, 230), f(8));
            let label = if timer {
                "Сек."
            } else {
                "Секундомер"
            };
            let lw = if timer { 42 } else { 91 };
            txt(dc, label, zp(l + 16, 0, lw, 37), f(12), true, MUTED, false);
            let start = l + 18 + lw;
            txt(
                dc,
                &value,
                zp(start, 0, (clock_x - start - 3).max(1), 37),
                f(14),
                true,
                WHITE,
                false,
            );
        }
        compact_clock(dc, s, width - 80, 76);
    }
    fn field_geom(f: Field) -> (i32, i32, i32, i32, bool) {
        match f {
            Field::Timer => (25, 242, 234, 35, false),
            Field::Note => (25, 99, 490, 38, false),
            Field::Delay => (25, 143, 225, 34, false),
            Field::TranslateText => (25, 141, 490, 64, true),
            Field::GameExe => (25, 245, 350, 34, false),
            Field::DeviceName => (25, 171, 490, 42, false),
        }
    }
    fn editor_ref(s: &State, f: Field) -> &Editor {
        match f {
            Field::Timer => &s.timer_input,
            Field::Note => &s.note_input,
            Field::Delay => &s.delay_input,
            Field::TranslateText => &s.translate_input,
            Field::GameExe => &s.game_input,
            Field::DeviceName => &s.device_input,
        }
    }
    thread_local! {static EDITOR_METRIC:RefCell<(f32,f32)>=const{RefCell::new((0.,0.))};}
    unsafe fn editor_font(g: H, scale: f32) -> Option<(H, H, H)> {
        let mut family = nil();
        let mut font = nil();
        let mut format = nil();
        if GdipCreateFontFamilyFromName(wide("Consolas").as_ptr(), nil(), &mut family) == 0
            && GdipCreateFont(family, (14. * scale).round(), 0, 2, &mut font) == 0
            && GdipStringFormatGetGenericTypographic(&mut format) == 0
        {
            GdipSetStringFormatFlags(format, 0x4000 | 0x1000 | 0x0800); // NoClip, NoWrap, MeasureTrailingSpaces
            GdipSetStringFormatAlign(format, 0);
            GdipSetStringFormatLineAlign(format, 1);
            GdipSetStringFormatTrimming(format, 0);
            return Some((family, font, format));
        }
        if !format.is_null() {
            GdipDeleteStringFormat(format);
        }
        if !font.is_null() {
            GdipDeleteFont(font);
        }
        if !family.is_null() {
            GdipDeleteFontFamily(family);
        }
        let _ = g;
        None
    }
    unsafe fn free_editor_font(f: (H, H, H)) {
        GdipDeleteStringFormat(f.2);
        GdipDeleteFont(f.1);
        GdipDeleteFontFamily(f.0);
    }
    fn cell_width(scale: f32) -> f32 {
        EDITOR_METRIC.with(|c| {
            let mut c = c.borrow_mut();
            if c.0 == scale {
                return c.1;
            }
            let mut width = (14. * scale).round() * 0.55;
            unsafe {
                let dc = CreateCompatibleDC(nil());
                if !dc.is_null() {
                    let g = graphics(dc);
                    if !g.is_null() {
                        if let Some(font) = editor_font(g, scale) {
                            let sample = wide("MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMMM");
                            let rect = FloatRect {
                                x: 0.,
                                y: 0.,
                                w: 4096.,
                                h: 100.,
                            };
                            let mut bounds = FloatRect {
                                x: 0.,
                                y: 0.,
                                w: 0.,
                                h: 0.,
                            };
                            if GdipMeasureString(
                                g,
                                sample.as_ptr(),
                                32,
                                font.1,
                                &rect,
                                font.2,
                                &mut bounds,
                                std::ptr::null_mut(),
                                std::ptr::null_mut(),
                            ) == 0
                                && bounds.w > 0.
                            {
                                width = bounds.w / 32.;
                            }
                            free_editor_font(font);
                        }
                        GdipDeleteGraphics(g);
                    }
                    DeleteDC(dc);
                }
            }
            *c = (scale, width / scale);
            c.1
        })
    }
    unsafe fn draw_editor_line(dc: H, text: &str, x: f32, y: f32, scale: f32, clip: R, cell: f32) {
        let g = graphics(dc);
        if g.is_null() {
            return;
        }
        GdipSetClipRect(
            g,
            clip.l as f32,
            clip.t as f32,
            (clip.r - clip.l) as f32,
            (clip.b - clip.t) as f32,
            0,
        );
        if let Some(font) = editor_font(g, scale) {
            let mut brush = nil();
            if GdipCreateSolidFill(argb(WHITE), &mut brush) == 0 {
                // Cells use the exact same advance as caret and selection, including spaces.
                for (i, ch) in text.chars().enumerate() {
                    if ch == ' ' {
                        continue;
                    }
                    let mut buf = [0u16; 2];
                    let v = ch.encode_utf16(&mut buf);
                    let rect = FloatRect {
                        x: x + i as f32 * cell,
                        y,
                        w: cell * 2.,
                        h: 18. * scale,
                    };
                    GdipDrawString(g, v.as_ptr(), v.len() as i32, font.1, &rect, font.2, brush);
                }
                GdipDeleteBrush(brush);
            }
            free_editor_font(font);
        }
        GdipDeleteGraphics(g);
    }
    const OUTPUT_GEOM: (i32, i32, i32, i32) = (25, 212, 490, 65);
    struct EditorGrid {
        cols: usize,
        rows: usize,
        tx: i32,
        ty: i32,
        step: i32,
        cell: f32,
        font_scale: f32,
    }
    fn text_grid(x: i32, y: i32, w: i32, h: i32, scale: f32, zoom: u16) -> EditorGrid {
        let ratio = crate::text_view::text_ratio(zoom);
        let font_scale = scale * ratio;
        let cell = cell_width(font_scale) * ratio;
        let step = (18. * ratio).round().max(1.) as i32;
        let (cols, rows) = crate::text_view::grid(w - 32, h - 10, cell, step);
        EditorGrid {
            cols,
            rows,
            tx: x + 10,
            ty: y + 5,
            step,
            cell,
            font_scale,
        }
    }
    fn editor_grid(f: Field, scale: f32, zoom: u16) -> EditorGrid {
        let (x, y, w, h, multi) = field_geom(f);
        if multi {
            return text_grid(x, y, w, h, scale, zoom);
        }
        let cell = cell_width(scale);
        EditorGrid {
            cols: ((w - 20) as f32 / cell).floor().max(1.) as usize,
            rows: 1,
            tx: x + 10,
            ty: y + (h - 18) / 2,
            step: 18,
            cell,
            font_scale: scale,
        }
    }
    fn body_scale(s: &State) -> f32 {
        if s.dock.vertical() {
            s.scale * crate::dock::SIDE_BODY_SCALE
        } else {
            s.scale
        }
    }
    fn input_first(s: &State, g: &EditorGrid) -> usize {
        let e = &s.translate_input;
        let ls = e.all_lines(g.cols);
        let first = s.input_scroll.unwrap_or_else(|| {
            if s.editor == Some(Field::TranslateText) {
                ls.iter()
                    .rposition(|l| l.start <= e.cursor())
                    .unwrap_or(0)
                    .saturating_sub(g.rows.saturating_sub(1))
            } else {
                0
            }
        });
        crate::text_view::clamp_first(first, ls.len(), g.rows)
    }
    fn editor_lines(s: &State, f: Field, g: &EditorGrid) -> Vec<personal::VisualLine> {
        let e = editor_ref(s, f);
        if f == Field::TranslateText {
            return e
                .all_lines(g.cols)
                .into_iter()
                .skip(input_first(s, g))
                .take(g.rows)
                .collect();
        }
        e.visible_lines(g.cols, g.rows, false, s.editor == Some(f))
    }
    fn input_index(s: &State, f: Field, x: i32, y: i32) -> usize {
        let g = editor_grid(f, body_scale(s), s.zoom);
        let e = editor_ref(s, f);
        let l = editor_lines(s, f, &g);
        let row = ((y - g.ty).max(0) / g.step) as usize;
        let col = (((x - g.tx).max(0) as f32 / g.cell) + 0.5).floor() as usize;
        e.hit(&l, row, col)
    }
    unsafe fn draw_text_scroll(
        dc: H,
        scale: f32,
        y: i32,
        h: i32,
        total: usize,
        rows: usize,
        first: usize,
    ) {
        if let Some((start, length)) = crate::text_view::scrollbar(total, rows, first, h - 12) {
            let f = |v: i32| (v as f32 * scale).round() as i32;
            boxc(
                dc,
                r(f(503), f(y + 6), f(4).max(1), f(h - 12)),
                color(53, 55, 58),
                f(3),
            );
            boxc(
                dc,
                r(f(503), f(y + 6 + start), f(4).max(1), f(length).max(1)),
                MUTED,
                f(3),
            );
        }
    }
    fn translation_view(s: &State, output: bool) -> (usize, usize, usize, i32, i32) {
        let scale = body_scale(s);
        if output {
            let (x, y, w, h) = OUTPUT_GEOM;
            let g = text_grid(x, y, w, h, scale, s.zoom);
            let count = s
                .trans
                .lock()
                .map(|r| crate::text_view::wrapped_lines(&r.output, g.cols).len())
                .unwrap_or(0);
            (
                count,
                g.rows,
                crate::text_view::clamp_first(s.output_scroll, count, g.rows),
                y,
                h,
            )
        } else {
            let g = editor_grid(Field::TranslateText, scale, s.zoom);
            let count = s.translate_input.all_lines(g.cols).len();
            let (_, y, _, h, _) = field_geom(Field::TranslateText);
            (count, g.rows, input_first(s, &g), y, h)
        }
    }
    fn set_translation_scroll(s: &mut State, output: bool, first: usize) {
        if output {
            s.output_scroll = first;
        } else {
            s.input_scroll = Some(first);
        }
        s.dirty = true;
    }
    fn drag_translation_scroll(s: &mut State, output: bool, y: i32) {
        let (total, rows, _, top, h) = translation_view(s, output);
        if total > rows {
            let first = crate::text_view::scroll_at(total, rows, h - 12, y - top - 6);
            set_translation_scroll(s, output, first);
        }
    }
    unsafe fn draw_editor(dc: H, s: &State, field: Field, hint: &str) {
        let (x, y, w, h, multi) = field_geom(field);
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let active = s.editor == Some(field);
        let e = editor_ref(s, field);
        let g = editor_grid(field, s.scale, s.zoom);
        let (tx, ty, cell) = (g.tx, g.ty, g.cell);
        boxc(dc, zp(x, y, w, h), if active { GREEN } else { CARD }, f(14));
        if active {
            boxc(dc, zp(x + 1, y + 1, w - 2, h - 2), color(28, 35, 32), f(13));
        }
        let lines = editor_lines(s, field, &g);
        let selected = if active { e.selected() } else { None };
        let clip = zp(x + 8, y + 4, w - if multi { 25 } else { 16 }, h - 8);
        if e.text.is_empty() && !active {
            txt(dc, hint, zp(tx, y, w - 20, h), f(14), false, MUTED, false);
            return;
        }
        for (row, line) in lines.iter().enumerate() {
            let ly = ty + g.step * row as i32;
            if let Some((a, b)) = selected {
                let start = a.max(line.start).min(line.end);
                let end = b.max(line.start).min(line.end);
                if start < end {
                    let c = e.text[line.start..start].chars().count() as i32;
                    let n = e.text[start..end].chars().count() as i32;
                    boxc(
                        dc,
                        zp(
                            tx + (cell * c as f32).round() as i32,
                            ly,
                            (cell * n as f32).round() as i32,
                            g.step,
                        ),
                        color(55, 101, 82),
                        f(3),
                    );
                }
            }
            draw_editor_line(
                dc,
                &e.text[line.start..line.end],
                tx as f32 * s.scale,
                ly as f32 * s.scale,
                g.font_scale,
                clip,
                cell * s.scale,
            );
            if active
                && selected.is_none()
                && e.cursor() >= line.start
                && e.cursor() <= line.end
                && (row + 1 == lines.len() || lines[row + 1].start > e.cursor())
            {
                let col = e.text[line.start..e.cursor()].chars().count() as i32;
                boxc(
                    dc,
                    zp(
                        tx + (cell * col as f32).round() as i32,
                        ly + 2,
                        1,
                        (g.step - 4).max(1),
                    ),
                    GREEN,
                    f(1),
                );
            }
        }
        if multi {
            draw_text_scroll(
                dc,
                s.scale,
                y,
                h,
                e.all_lines(g.cols).len(),
                g.rows,
                input_first(s, &g),
            );
        }
    }
    fn compact_snapshot(s: &State, a: &crate::native::Stats) -> CompactSnapshot {
        let body = if let Some((t, _)) = &s.alert {
            CompactBody::Alert(t.clone())
        } else if timer_active(s) || stopwatch_active(s) {
            CompactBody::Chrono
        } else if s.show_in_games && s.in_game {
            CompactBody::Game(game_fps(s, a), s.cpu, a.gpu, ram_gib(s, false))
        } else if compact_media_visible(s, a) {
            CompactBody::Media(
                a.source.clone(),
                a.title.clone(),
                a.artist.clone(),
                a.playing,
                a.cover
                    .as_ref()
                    .map_or(0, |c| std::sync::Arc::as_ptr(c) as usize),
            )
        } else if let Some((name, text)) = a.notifications.first().filter(|_| !s.dnd) {
            CompactBody::Notification(name.clone(), text.clone())
        } else {
            CompactBody::Idle
        };
        CompactSnapshot {
            clock: s.clock.clone(),
            period: s.clock_period,
            phase: s.phase,
            devices: device_indicators(a),
            body,
        }
    }
    fn device_indicators(stats: &crate::native::Stats) -> [crate::metrics::Indicator; 3] {
        let mut a = crate::metrics::indicators(
            &stats.connected_devices,
            &stats.bluetooth,
            stats.presence_known,
        );
        if !stats.airpods_connected.is_empty() {
            a[1].connected = true;
            a[1].known = true;
            if let Some(p) = stats
                .airpods
                .iter()
                .filter_map(|(_, _, p, matched)| if *matched { *p } else { None })
                .min()
            {
                a[1].percent = Some(a[1].percent.map_or(p, |v| v.min(p)));
            }
        }
        a
    }
    fn device_records(stats: &crate::native::Stats) -> Vec<DeviceReading> {
        let mut rows = stats
            .named_peripherals
            .iter()
            .filter(|r| {
                !r.key.starts_with("bh:airpods:")
                    || stats
                        .airpods_connected
                        .iter()
                        .any(|n| n.eq_ignore_ascii_case(&r.name))
            })
            .cloned()
            .collect::<Vec<_>>();
        // A battery provider and Windows may both describe the same Bluetooth product.
        // Prefer the keyed vendor reading; never merge two identical vendor keys by label.
        for b in &stats.bluetooth_named {
            if rows
                .iter()
                .any(|r| r.key.starts_with("bh:") && r.name.eq_ignore_ascii_case(&b.name))
                || (!stats.gamepads.is_empty() && crate::metrics::gamepad_name(&b.name))
            {
                continue;
            }
            rows.push(b.clone());
        }
        // Keep harmless existing name-only fallback strings if Windows lacked an ID.
        for (n, v) in &stats.bluetooth {
            if !rows.iter().any(|r| r.name.eq_ignore_ascii_case(n))
                && (stats.gamepads.is_empty() || !crate::metrics::gamepad_name(n))
            {
                rows.push(DeviceReading {
                    key: String::new(),
                    name: n.clone(),
                    value: v.clone(),
                    via: String::new(),
                    connected: true,
                });
            }
        }
        for n in &stats.airpods_connected {
            if !rows.iter().any(|r| r.name.eq_ignore_ascii_case(n)) {
                rows.push(DeviceReading {
                    key: String::new(),
                    name: n.clone(),
                    value: "—".into(),
                    via: String::new(),
                    connected: true,
                });
            }
        }
        for (n, v, _, matched) in &stats.airpods {
            if *matched {
                if let Some(row) = rows.iter_mut().find(|r| r.name.eq_ignore_ascii_case(n)) {
                    row.value = v.clone();
                }
            }
        }
        rows
    }
    fn gamepad_record(g: &crate::metrics::GamepadStatus) -> DeviceReading {
        DeviceReading {
            key: format!("bh:{}", g.key),
            name: g.name.clone(),
            value: g.value.clone(),
            via: g.via.clone(),
            connected: true,
        }
    }
    fn device_rows(stats: &crate::native::Stats, names: &DeviceNames) -> Vec<(String, String)> {
        device_records(stats)
            .into_iter()
            .map(|r| (names.display_ui(&r).into_owned(), r.value))
            .collect()
    }
    fn charge_rows(
        stats: &crate::native::Stats,
        names: &DeviceNames,
    ) -> Vec<(String, String, String)> {
        let mut rows = stats
            .gamepads
            .iter()
            .map(gamepad_record)
            .map(|r| (names.display_ui(&r).into_owned(), r.value, r.via))
            .collect::<Vec<_>>();
        rows.extend(
            device_rows(stats, names)
                .into_iter()
                .map(|(n, v)| (n, v, String::new())),
        );
        rows.extend(
            stats
                .airpods
                .iter()
                .filter(|(_, _, _, matched)| !*matched)
                .map(|(n, v, _, _)| (n.clone(), v.clone(), "Nearby".into())),
        );
        rows
    }
    fn refresh_device_list(s: &mut State) {
        let list = s
            .stats
            .lock()
            .map(|stats| {
                let mut rows = stats
                    .gamepads
                    .iter()
                    .map(gamepad_record)
                    .collect::<Vec<_>>();
                rows.extend(device_records(&stats));
                rows.retain(|r| !r.key.is_empty() && (r.connected || r.has_value()));
                rows.sort_by(|a, b| {
                    a.name
                        .to_lowercase()
                        .cmp(&b.name.to_lowercase())
                        .then(a.key.cmp(&b.key))
                });
                rows.dedup_by(|a, b| a.key == b.key);
                rows
            })
            .unwrap_or_default();
        s.device_list = list;
        s.device_scroll = s.device_scroll.min(s.device_list.len().saturating_sub(4));
        s.dirty = true;
    }
    fn save_device_name(s: &mut State, reset: bool) -> bool {
        let Some(row) = s.device_edit.as_ref() else {
            return false;
        };
        let key = row.key.clone();
        let mut new = s.device_names.clone();
        if reset || s.device_input.text.trim().is_empty() {
            new.reset(&key);
        } else if !new.set(&key, &s.device_input.text) {
            s.input_status = "Имя: до 60 символов".into();
            s.dirty = true;
            return false;
        }
        if new != s.device_names && !new.save() {
            s.input_status = "Не удалось сохранить имя".into();
            s.dirty = true;
            return false;
        }
        s.device_names = new;
        s.device_edit = None;
        s.device_input.set("");
        s.tab = 17;
        refresh_device_list(s);
        s.input_status = if reset {
            "Восстановлено исходное имя".into()
        } else {
            "Имя сохранено".into()
        };
        s.dirty = true;
        true
    }
    fn game_fps(s: &State, stats: &crate::native::Stats) -> Option<u32> {
        (s.in_game
            && s.fps_monitor.pid != 0
            && s.fps_monitor.pid == stats.fps_pid
            && stats
                .fps_at
                .is_some_and(|t| t.elapsed() <= Duration::from_millis(2150)))
        .then_some(stats.fps)
        .flatten()
    }
    fn ram_gib(s: &State, unit: bool) -> String {
        s.ram_used
            .map(|v| {
                format!(
                    "{v:.1}{}",
                    if !unit {
                        ""
                    } else if s.language == "en" {
                        " GB"
                    } else {
                        " ГБ"
                    }
                )
            })
            .unwrap_or("—".into())
    }
    unsafe fn draw_layout(dc: H, s: &State, logical: (i32, i32), full: bool) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let (x, y) = (f(logical.0), f(logical.1));
        let br = CreateSolidBrush(BLACK);
        FillRect(dc, &r(0, 0, x, y), br);
        DeleteObject(br);
        let zp = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let actual = logical.0;
        let base = actual - crate::layout_settings::device_width(s.compact_devices);
        let stats = s.stats.lock().map(|a| a.clone()).unwrap_or_default();
        let button = |dc: H, x: i32, y: i32, w: i32, h: i32, t: &str, on: bool| {
            boxc(dc, zp(x, y, w, h), if on { WHITE } else { CARD }, f(16));
            txt(
                dc,
                t,
                zp(x + 3, y, w - 6, h),
                f(12),
                true,
                if on { BLACK } else { WHITE },
                true,
            );
        };

        if !full {
            if s.alert.is_none() && (timer_active(s) || stopwatch_active(s)) {
                draw_compact_timing(dc, s, actual);
            } else if s.show_in_games && s.in_game && s.alert.is_none() {
                let cells = [
                    (
                        format!(
                            "{} FPS",
                            game_fps(s, &stats)
                                .map(|v| v.to_string())
                                .unwrap_or("—".into())
                        ),
                        GREEN,
                    ),
                    (format!("CPU {}", pc(s.cpu)), WHITE),
                    (format!("GPU {}", pc(stats.gpu)), WHITE),
                    (format!("RAM {}", ram_gib(s, true)), WHITE),
                ];
                let mut x = 5;
                for (i, ((v, col), width)) in
                    cells.iter().zip(crate::personal::HUD_COLUMNS).enumerate()
                {
                    txt(dc, v, zp(x, 0, width, 37), f(12), true, *col, true);
                    x += width;
                    if i + 1 < cells.len() {
                        boxc(dc, zp(x, 13, 1, 11), color(55, 55, 61), f(1));
                    }
                }
                compact_clock(dc, s, actual - 80, 76);
            } else {
                let notification = if !s.dnd {
                    stats.notifications.first()
                } else {
                    None
                };
                let show_media = compact_media_visible(s, &stats);
                if s.alert.is_some() || notification.is_some() || show_media {
                    let has_cover = show_media && artwork(dc, zp(10, 6, 25, 25), &stats);
                    if !has_cover {
                        boxc(
                            dc,
                            zp(13, 14, 8, 8),
                            if s.alert.is_some() {
                                color(240, 192, 112)
                            } else {
                                GREEN
                            },
                            f(8),
                        );
                    }
                    if show_media {
                        compact_title(dc, s, base, &stats);
                        if wave_visible(s, &stats) {
                            compact_wave(dc, s, base);
                        }
                    } else {
                        let head = if let Some((caption, _)) = &s.alert {
                            alert_caption(caption)
                        } else {
                            notification
                                .map(|n| format!("{} · уведомление", n.0))
                                .unwrap_or_default()
                        };
                        txt(
                            dc,
                            &head,
                            zp(29, 0, (base - 113).max(1), 37),
                            f(13),
                            true,
                            WHITE,
                            false,
                        );
                    }
                } else {
                    use crate::personal::{IDLE_DOT_DIAMETER, IDLE_DOT_X};
                    boxc(
                        dc,
                        zp(IDLE_DOT_X, 14, IDLE_DOT_DIAMETER, IDLE_DOT_DIAMETER),
                        GREEN,
                        f(IDLE_DOT_DIAMETER),
                    );
                }
                compact_clock(dc, s, actual - 80, 76);
            }
            compact_peripherals(dc, s, actual, &stats);
        } else {
            boxc(
                dc,
                zp(250, 5, 40, 3),
                if s.drag.is_some() {
                    WHITE
                } else {
                    color(107, 107, 116)
                },
                f(3),
            );
            for (slot, &i) in s.order.iter().enumerate() {
                let label = TABS[i];
                let (left, width) = nav_rect_order(&s.order, slot);
                let selected = s.tab.min(6) == i;
                if selected {
                    boxc(dc, zp(left, 13, width - 2, 29), WHITE, f(29));
                }
                txt(
                    dc,
                    label,
                    zp(left, 13, width - 2, 29),
                    f(13),
                    selected,
                    if selected { BLACK } else { MUTED },
                    true,
                );
            }
            txt(dc, "−", zp(465, 10, 29, 35), f(21), true, MUTED, true);
            txt(dc, "×", zp(495, 10, 32, 35), f(21), true, MUTED, true);
            boxc(dc, zp(25, 49, 490, 1), color(45, 45, 48), f(1));
            match s.tab {
                0 => {
                    txt(dc, &s.clock, zp(25, 53, 137, 55), f(42), true, WHITE, true);
                    time_icon(dc, zp(153, 67, 32, 32), s.phase);
                    if let Some(period) = s.clock_period {
                        txt(dc, period, zp(153, 102, 32, 20), f(10), true, MUTED, true);
                    }
                    txt(dc, &s.day, zp(25, 106, 137, 23), f(15), false, MUTED, true);
                    weather_icon(
                        dc,
                        zp(331, 56, 48, 48),
                        stats.weather_kind,
                        stats.weather_day,
                    );
                    let (_, cond) = stats.weather.split_once(" · ").unwrap_or(("—", ""));
                    let temp = crate::layout_settings::degrees(stats.weather_c, s.fahrenheit);
                    txt(dc, &temp, zp(381, 56, 103, 45), f(24), true, WHITE, true);
                    let condition = if cond == "ясно" {
                        if stats.weather_day {
                            "Солнце".into()
                        } else {
                            "Ясно".into()
                        }
                    } else if cond == "перем. облачность" {
                        "Перем. облачно".into()
                    } else {
                        let mut c = cond.chars();
                        c.next()
                            .map(|v| v.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    };
                    let location = if condition.is_empty() {
                        stats.city.clone()
                    } else {
                        format!("{condition}, {}", stats.city)
                    };
                    txt(
                        dc,
                        &location,
                        zp(265, 103, 250, 24),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                    let existing = device_rows(&stats, &s.device_names);
                    let reserve = stats.gamepads.len().min(2);
                    let mut devices = existing
                        .into_iter()
                        .take(if reserve > 0 { 4 - reserve } else { 3 })
                        .collect::<Vec<_>>();
                    devices.extend(stats.gamepads.iter().take(4 - devices.len()).map(|g| {
                        let row = gamepad_record(g);
                        (
                            s.device_names.display_ui(&row).into_owned(),
                            g.value.clone(),
                        )
                    }));
                    if let Some(b) = s.battery {
                        if devices.len() < 4 {
                            devices.push((
                                crate::locale::device_label("Ноутбук").into_owned(),
                                format!("{b}%"),
                            ));
                        }
                    }
                    if devices.is_empty() {
                        txt(
                            dc,
                            "Периферия: заряд не получен",
                            zp(25, 136, 490, 23),
                            f(12),
                            false,
                            MUTED,
                            false,
                        );
                    } else {
                        for (i, (name, value)) in devices.iter().enumerate() {
                            let l = 25 + i as i32 * 123;
                            let pct = value
                                .chars()
                                .filter(|c| c.is_ascii_digit())
                                .collect::<String>()
                                .parse::<u32>()
                                .ok()
                                .filter(|v| *v <= 100);
                            let col = match pct {
                                Some(0..=20) => color(240, 111, 106),
                                Some(21..=45) => color(230, 190, 101),
                                Some(_) => GREEN,
                                None => MUTED,
                            };
                            ring(dc, zp(l + 2, 132, 26, 26), pct.unwrap_or(0), col, f(2));
                            txt(dc, value, zp(l + 35, 128, 82, 18), f(13), true, col, false);
                            let short = name.strip_prefix("LAMZU ").unwrap_or(name);
                            rawtxt(
                                dc,
                                short,
                                zp(l + 35, 146, 88, 15),
                                f(if short.len() > 13 { 9 } else { 10 }),
                                false,
                                MUTED,
                                false,
                            );
                        }
                    }
                    boxc(dc, zp(18, 167, 504, 164), color(27, 27, 30), f(25));
                    if !artwork(dc, zp(79, 175, 60, 60), &stats) {
                        boxc(dc, zp(79, 175, 60, 60), color(55, 55, 61), f(15));
                        txt(dc, "♫", zp(79, 175, 60, 60), f(30), true, WHITE, true);
                    }
                    if stats.title.is_empty() {
                        txt(
                            dc,
                            "Управление музыкой",
                            zp(152, 174, 310, 32),
                            f(18),
                            true,
                            WHITE,
                            true,
                        );
                    } else {
                        rawtxt(
                            dc,
                            &stats.title,
                            zp(152, 174, 310, 32),
                            f(18),
                            true,
                            WHITE,
                            true,
                        );
                    }
                    let subtitle = if !stats.media_status.is_empty() {
                        stats.media_status.clone()
                    } else if stats.source.is_empty() {
                        "Нет активной медиасессии".into()
                    } else {
                        let name =
                            crate::locale::tr(crate::metrics::media_source_label(&stats.source));
                        if stats.artist.is_empty() {
                            name.into_owned()
                        } else {
                            format!("{} · {}", stats.artist, name)
                        }
                    };
                    rawtxt(
                        dc,
                        &crate::locale::tr(&subtitle),
                        zp(152, 205, 310, 25),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                    draw_media_progress(dc, s, &stats);
                    draw_volume(dc, s, &stats);
                    for (j, cx) in [(1, 188), (2, 270), (3, 352), (5, 493)] {
                        if j == 2 {
                            boxc(dc, zp(cx - 20, 280, 40, 40), WHITE, f(40));
                        }
                        media_icon(dc, zp(cx - 10, 290, 20, 20), j, stats.playing);
                    }
                    txt(
                        dc,
                        "ISLECUE  ·  0.1.1",
                        zp(25, 332, 490, 15),
                        f(10),
                        false,
                        MUTED,
                        true,
                    );
                }
                1 => {
                    txt(dc, "Таймер", zp(25, 62, 234, 33), f(20), true, WHITE, true);
                    txt(
                        dc,
                        "Секундомер",
                        zp(281, 62, 234, 33),
                        f(20),
                        true,
                        WHITE,
                        true,
                    );
                    boxc(dc, zp(25, 101, 234, 94), CARD, f(15));
                    if s.wheel.is_some() {
                        draw_wheel_panel(dc, s);
                        button(dc, 25, 204, 114, 32, "Готово", true);
                        button(dc, 145, 204, 114, 32, "Отмена", false);
                    } else {
                        txt(
                            dc,
                            &hms(timer_value(s) as u64),
                            zp(25, 107, 234, 58),
                            f(34),
                            true,
                            WHITE,
                            true,
                        );
                        txt(
                            dc,
                            "Нажми для настройки",
                            zp(25, 167, 234, 20),
                            f(11),
                            false,
                            MUTED,
                            true,
                        );
                    }
                    draw_stopwatch_card(dc, s);
                    let timer_y = if s.wheel.is_some() { 255 } else { 207 };
                    button(
                        dc,
                        25,
                        timer_y,
                        114,
                        42,
                        if s.wheel.is_some() {
                            "Старт"
                        } else if s.deadline.is_some() {
                            "Пауза"
                        } else if s.paused.is_some() {
                            "Продолжить"
                        } else {
                            "Старт"
                        },
                        true,
                    );
                    button(dc, 145, timer_y, 114, 42, "Сброс", false);
                    button(
                        dc,
                        281,
                        207,
                        114,
                        42,
                        if s.stopwatch.is_some() {
                            "Пауза"
                        } else {
                            "Старт"
                        },
                        true,
                    );
                    button(dc, 401, 207, 114, 42, "Сброс", false);
                    button(
                        dc,
                        281,
                        255,
                        234,
                        42,
                        if s.dnd {
                            "Тишина: вкл."
                        } else {
                            "Тишина: выкл."
                        },
                        false,
                    );
                    txt(
                        dc,
                        if s.input_status.is_empty() {
                            if s.wheel.is_some() {
                                "Прокручивай колесом или перетаскивай цифры"
                            } else {
                                ""
                            }
                        } else {
                            &s.input_status
                        },
                        zp(25, 322, 490, 23),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                }
                2 => {
                    txt(
                        dc,
                        "Мониторинг системы",
                        zp(25, 57, 490, 35),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let data = [
                        ("ЦП", pc(s.cpu)),
                        ("ГП", pc(stats.gpu)),
                        ("ОЗУ", ram_gib(s, true)),
                        (
                            "FPS",
                            game_fps(s, &stats)
                                .map(|v| v.to_string())
                                .unwrap_or("—".into()),
                        ),
                    ];
                    for (j, (k, v)) in data.iter().enumerate() {
                        let l = 25 + (j % 2) as i32 * 248;
                        let t = 103 + (j / 2) as i32 * 87;
                        boxc(dc, zp(l, t, 242, 76), CARD, f(16));
                        txt(
                            dc,
                            k,
                            zp(l + 12, t + 7, 218, 20),
                            f(13),
                            false,
                            MUTED,
                            false,
                        );
                        txt(
                            dc,
                            v,
                            zp(l + 12, t + 29, 218, 33),
                            f(26),
                            true,
                            GREEN,
                            false,
                        );
                    }
                    let fps_note = if game_fps(s, &stats).is_some() {
                        s.active_game.as_str()
                    } else if stats.fps_status.is_empty() {
                        "Открой игру для замера FPS"
                    } else {
                        stats.fps_status
                    };
                    txt(
                        dc,
                        fps_note,
                        zp(25, 279, 490, 32),
                        f(12),
                        false,
                        MUTED,
                        false,
                    );
                }
                3 => {
                    txt(
                        dc,
                        "Заметки",
                        zp(25, 60, 320, 35),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    txt(
                        dc,
                        &format!("{} / {}", s.notes.len(), personal::MAX_NOTES),
                        zp(375, 60, 140, 35),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                    draw_editor(dc, s, Field::Note, "Напиши заметку здесь…");
                    draw_editor(dc, s, Field::Delay, "Напомнить через (мин)");
                    button(dc, 258, 143, 125, 34, "Из буфера", false);
                    button(dc, 391, 143, 124, 34, "Добавить", true);
                    let first = note_first(s);
                    for (j, n) in s.notes.iter().skip(first).take(4).enumerate() {
                        let y = 184 + j as i32 * 34;
                        boxc(dc, zp(25, y, 490, 31), CARD, f(10));
                        txt(
                            dc,
                            if n.done { "●" } else { "○" },
                            zp(30, y, 28, 31),
                            f(19),
                            false,
                            if n.done { GREEN } else { MUTED },
                            true,
                        );
                        rawtxt(
                            dc,
                            &n.text,
                            zp(62, y, if n.due.is_some() { 340 } else { 446 }, 31),
                            f(13),
                            false,
                            if n.done { MUTED } else { WHITE },
                            false,
                        );
                        if let Some(due) = n.due {
                            let left = due.saturating_sub(unix_now()).min(u32::MAX as u64) as u32;
                            txt(
                                dc,
                                &display_duration(left),
                                zp(409, y, 98, 31),
                                f(12),
                                true,
                                GREEN,
                                true,
                            );
                        }
                    }
                    if s.notes.is_empty() {
                        txt(
                            dc,
                            "Добавь заметку и при желании время напоминания.",
                            zp(25, 200, 490, 32),
                            f(14),
                            false,
                            MUTED,
                            true,
                        );
                    }
                    txt(
                        dc,
                        if s.input_status.is_empty() {
                            "Пустое время = без напоминания · колесо для списка"
                        } else {
                            &s.input_status
                        },
                        zp(25, 322, 490, 24),
                        f(11),
                        false,
                        MUTED,
                        true,
                    );
                }
                4 => {
                    txt(
                        dc,
                        "Подключённые устройства",
                        zp(25, 55, 490, 35),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let rows = charge_rows(&stats, &s.device_names);
                    let first = s.charge_scroll.min(rows.len().saturating_sub(5));
                    let subtitle = format!(
                        "Геймпады: {} · устройства: {}{}",
                        stats.gamepads.len(),
                        rows.len(),
                        if rows.len() > 5 {
                            " · колесо для списка"
                        } else {
                            ""
                        }
                    );
                    txt(
                        dc,
                        &subtitle,
                        zp(25, 90, 490, 19),
                        f(12),
                        false,
                        MUTED,
                        false,
                    );
                    for (i, (name, value, via)) in rows.iter().skip(first).take(5).enumerate() {
                        let y = 111 + i as i32 * 32;
                        boxc(dc, zp(25, y, 490, 29), CARD, f(10));
                        let label = if via.is_empty() {
                            name.clone()
                        } else {
                            format!("{name} · {via}")
                        };
                        let air = name.to_lowercase().contains("airpods")
                            || (value.contains("L ") && value.contains("R "));
                        rawtxt(
                            dc,
                            &label,
                            zp(36, y, if air { 260 } else { 330 }, 29),
                            f(13),
                            false,
                            WHITE,
                            false,
                        );
                        txt(
                            dc,
                            value,
                            zp(
                                if air { 296 } else { 366 },
                                y,
                                if air { 209 } else { 139 },
                                29,
                            ),
                            f(if air { 11 } else { 13 }),
                            true,
                            if value.contains("Нет данных") || value.starts_with('~') {
                                MUTED
                            } else {
                                GREEN
                            },
                            true,
                        );
                    }
                    if rows.is_empty() {
                        txt(
                            dc,
                            if stats.battery_status.is_empty() {
                                "Нет доступных сведений о заряде."
                            } else {
                                &stats.battery_status
                            },
                            zp(25, 125, 490, 34),
                            f(15),
                            false,
                            MUTED,
                            false,
                        );
                    }
                    let footer = if !stats.battery_status.is_empty() {
                        stats.battery_status.as_str()
                    } else if !stats.airpods_connected.is_empty() {
                        "AirPods: ~ оценка BLE; Nearby — устройство рядом"
                    } else if stats
                        .gamepads
                        .iter()
                        .any(|g| g.value.contains("Нет данных"))
                    {
                        "Bluetooth: заряд зависит от режима геймпада и данных Windows."
                    } else {
                        "~ последнее известное или приблизительное значение"
                    };
                    txt(dc, footer, zp(25, 271, 490, 14), f(10), false, MUTED, true);
                    button(dc, 25, 287, 239, 39, "Настройки Bluetooth", false);
                    button(dc, 276, 287, 239, 39, "Названия устройств ›", false);
                }

                5 => {
                    txt(
                        dc,
                        "Переводчик",
                        zp(25, 55, 330, 37),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    txt(
                        dc,
                        "Офлайн · RU ↔ EN",
                        zp(340, 55, 175, 37),
                        f(13),
                        true,
                        GREEN,
                        true,
                    );
                    button(
                        dc,
                        25,
                        98,
                        211,
                        34,
                        translator::language_name(&s.source_lang),
                        false,
                    );
                    button(dc, 242, 98, 56, 34, "⇄", false);
                    button(
                        dc,
                        304,
                        98,
                        211,
                        34,
                        translator::language_name(&s.target_lang),
                        false,
                    );
                    draw_editor(
                        dc,
                        s,
                        Field::TranslateText,
                        "Введи текст или вставь из буфера.",
                    );

                    let result = s.trans.lock().map(|t| t.clone()).unwrap_or_default();
                    let (x, y, w, h) = OUTPUT_GEOM;
                    let g = text_grid(x, y, w, h, s.scale, s.zoom);
                    boxc(dc, zp(x, y, w, h), CARD, f(13));
                    if result.output.is_empty() || result.busy {
                        let status = if result.status.is_empty() {
                            if result.busy {
                                "Перевожу…"
                            } else {
                                "Здесь появится перевод"
                            }
                        } else {
                            &result.status
                        };
                        para(
                            dc,
                            &crate::locale::tr(status),
                            zp(x + 10, y + 5, w - 22, h - 10),
                            f(14),
                            MUTED,
                        );
                    } else {
                        let lines = crate::text_view::wrapped_lines(&result.output, g.cols);
                        let first =
                            crate::text_view::clamp_first(s.output_scroll, lines.len(), g.rows);
                        let clip = zp(x + 8, y + 4, w - 25, h - 8);
                        for (row, line) in lines.iter().skip(first).take(g.rows).enumerate() {
                            draw_editor_line(
                                dc,
                                &result.output[line.start..line.end],
                                g.tx as f32 * s.scale,
                                (g.ty + g.step * row as i32) as f32 * s.scale,
                                g.font_scale,
                                clip,
                                g.cell * s.scale,
                            );
                        }
                        draw_text_scroll(dc, s.scale, y, h, lines.len(), g.rows, first);
                    }
                    button(dc, 25, 283, 126, 38, "Из буфера", false);
                    button(dc, 158, 283, 211, 38, "Очистить", false);
                    button(dc, 376, 283, 139, 38, "Копировать", false);
                    let status = if !s.input_status.is_empty() {
                        s.input_status.as_str()
                    } else {
                        "Автоперевод при вводе · только локально"
                    };
                    txt(dc, status, zp(25, 325, 490, 23), f(11), false, MUTED, true);
                }
                6 => {
                    txt(
                        dc,
                        "Настройки",
                        zp(25, 57, 490, 32),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let hz = if s.refresh_hz > 1 {
                        format!("{} Гц", s.refresh_hz)
                    } else {
                        "не определена".into()
                    };
                    txt(
                        dc,
                        &format!("Экран: {hz}  ·  Цель: {} FPS", refresh_target(s.refresh_hz)),
                        zp(25, 91, 490, 19),
                        f(12),
                        false,
                        MUTED,
                        false,
                    );
                    let zoom = format!("{}%", s.zoom);
                    let formats = if s.clock12 {
                        if s.fahrenheit {
                            "12h · °F"
                        } else {
                            "12h · °C"
                        }
                    } else if s.fahrenheit {
                        "24h · °F"
                    } else {
                        "24h · °C"
                    };
                    let groups = [
                        (
                            "Внешний вид",
                            [
                                ("Размер и внешний вид", zoom.as_str()),
                                ("Язык и форматы", formats),
                            ],
                        ),
                        (
                            "Островок и игры",
                            [
                                ("Порядок вкладок", "Меняй порядок меню"),
                                ("Игровой режим", "Список игр и FPS"),
                            ],
                        ),
                        (
                            "Управление и связь",
                            [
                                ("Горячие клавиши", "Комбинации клавиш"),
                                ("Связь и уведомления", "Telegram и Discord"),
                            ],
                        ),
                    ];
                    for ((y, _), (section, entries)) in
                        crate::layout_settings::MENU_ROWS.into_iter().zip(groups)
                    {
                        txt(
                            dc,
                            section,
                            zp(25, y - 21, 490, 18),
                            f(11),
                            true,
                            MUTED,
                            false,
                        );
                        for (j, (title, detail)) in entries.into_iter().enumerate() {
                            let x = 25 + j as i32 * 251;
                            boxc(dc, zp(x, y, 239, 40), CARD, f(12));
                            txt(
                                dc,
                                title,
                                zp(x + 11, y + 4, 203, 18),
                                f(13),
                                true,
                                WHITE,
                                false,
                            );
                            txt(
                                dc,
                                detail,
                                zp(x + 11, y + 22, 203, 15),
                                f(11),
                                false,
                                MUTED,
                                false,
                            );
                            txt(
                                dc,
                                "›",
                                zp(x + 214, y + 3, 17, 33),
                                f(17),
                                true,
                                MUTED,
                                true,
                            );
                        }
                    }
                    button(
                        dc,
                        25,
                        313,
                        310,
                        27,
                        &format!("Перевод из буфера: {}", s.clip_mode.label()),
                        false,
                    );
                    button(dc, 345, 313, 170, 27, "Автозапуск ›", false);
                }
                16 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Значки устройств",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    for (i, label) in ["Мышь", "Наушники", "Геймпад"].iter().enumerate()
                    {
                        let y = 110 + i as i32 * 54;
                        let on = s.compact_devices[i];
                        boxc(dc, zp(25, y, 490, 48), CARD, f(12));
                        peripheral_glyph(
                            dc,
                            zp(40, y + 10, 28, 28),
                            i,
                            if on { GREEN } else { MUTED },
                        );
                        txt(dc, label, zp(82, y, 310, 48), f(16), true, WHITE, false);
                        boxc(
                            dc,
                            zp(449, y + 11, 49, 26),
                            if on { GREEN } else { color(72, 72, 79) },
                            f(26),
                        );
                        boxc(
                            dc,
                            zp(if on { 474 } else { 451 }, y + 13, 22, 22),
                            WHITE,
                            f(22),
                        );
                    }
                    txt(
                        dc,
                        "Только свернутый островок",
                        zp(25, 285, 490, 22),
                        f(13),
                        true,
                        MUTED,
                        true,
                    );
                    txt(
                        dc,
                        "Мониторинг и вкладка заряда остаются включёнными",
                        zp(25, 308, 490, 22),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                }
                17 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Названия устройств",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let count = s.device_list.len();
                    let first = s.device_scroll.min(count.saturating_sub(4));
                    txt(
                        dc,
                        if count > 4 {
                            "Выбери устройство · колесо для списка"
                        } else {
                            "Выбери устройство для переименования"
                        },
                        zp(25, 94, 490, 15),
                        f(11),
                        false,
                        MUTED,
                        true,
                    );
                    for (i, row) in s.device_list.iter().skip(first).take(4).enumerate() {
                        let y = 112 + i as i32 * 41;
                        boxc(dc, zp(25, y, 490, 37), CARD, f(10));
                        let custom = s.device_names.custom(&row.key);
                        if let Some(n) = custom {
                            rawtxt(dc, n, zp(38, y + 1, 310, 19), f(13), true, WHITE, false);
                            rawtxt(
                                dc,
                                &crate::locale::device_label(&row.name),
                                zp(38, y + 19, 310, 16),
                                f(10),
                                false,
                                MUTED,
                                false,
                            );
                        } else {
                            rawtxt(
                                dc,
                                &crate::locale::device_label(&row.name),
                                zp(38, y, 310, 37),
                                f(13),
                                true,
                                WHITE,
                                false,
                            );
                        }
                        txt(
                            dc,
                            &row.value,
                            zp(350, y, 72, 37),
                            f(12),
                            true,
                            if row.value.starts_with('~') {
                                MUTED
                            } else {
                                GREEN
                            },
                            true,
                        );
                        txt(dc, "›", zp(464, y + 2, 40, 33), f(19), true, MUTED, true);
                    }
                    if count == 0 {
                        txt(
                            dc,
                            "Подключи устройство и обнови список",
                            zp(25, 150, 490, 44),
                            f(14),
                            false,
                            MUTED,
                            true,
                        );
                    }
                    button(dc, 25, 284, 490, 37, "Обновить список", false);
                    txt(
                        dc,
                        if s.input_status.is_empty() {
                            "Имена меняются только в IsleCue"
                        } else {
                            &s.input_status
                        },
                        zp(25, 323, 490, 20),
                        f(11),
                        false,
                        MUTED,
                        true,
                    );
                }
                18 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Переименование",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    if let Some(row) = &s.device_edit {
                        txt(
                            dc,
                            "Обнаруженное имя",
                            zp(25, 107, 490, 24),
                            f(12),
                            false,
                            MUTED,
                            false,
                        );
                        rawtxt(
                            dc,
                            &row.name,
                            zp(25, 129, 490, 28),
                            f(17),
                            true,
                            WHITE,
                            false,
                        );
                        draw_editor(dc, s, Field::DeviceName, "Своё название");
                        button(dc, 25, 233, 239, 40, "Сохранить имя", true);
                        button(dc, 276, 233, 239, 40, "Вернуть исходное", false);
                        txt(
                            dc,
                            "Заряд и тип устройства не меняются",
                            zp(25, 289, 490, 25),
                            f(13),
                            false,
                            MUTED,
                            true,
                        );
                        txt(
                            dc,
                            &s.input_status,
                            zp(25, 320, 490, 24),
                            f(12),
                            false,
                            MUTED,
                            true,
                        );
                    }
                }
                15 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Автозапуск",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let status = crate::autostart::status();
                    boxc(dc, zp(25, 110, 490, 117), CARD, f(16));
                    txt(
                        dc,
                        "Запуск вместе с Windows",
                        zp(40, 116, 460, 31),
                        f(17),
                        true,
                        WHITE,
                        false,
                    );
                    let label = match status {
                        1 => "Выключен",
                        2 => "Включён",
                        3 => "Проверка…",
                        4 => "Ошибка планировщика",
                        5 => "Путь изменился",
                        _ => "Не проверен",
                    };
                    txt(
                        dc,
                        label,
                        zp(40, 151, 460, 24),
                        f(14),
                        false,
                        if status == 2 { GREEN } else { MUTED },
                        false,
                    );
                    button(dc, 40, 181, 218, 35, "Включить", status == 2);
                    button(dc, 280, 181, 220, 35, "Выключить", status == 1);
                    txt(
                        dc,
                        "Только для текущей учётной записи",
                        zp(25, 242, 490, 24),
                        f(13),
                        false,
                        MUTED,
                        true,
                    );
                    txt(
                        dc,
                        "При входе: с правами администратора",
                        zp(25, 266, 490, 24),
                        f(13),
                        false,
                        MUTED,
                        true,
                    );
                    button(dc, 25, 300, 490, 35, "Проверить состояние", false);
                }
                13 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Размер и внешний вид",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    boxc(dc, zp(25, 104, 490, 108), CARD, f(16));
                    txt(
                        dc,
                        "Размер островка",
                        zp(40, 111, 465, 25),
                        f(15),
                        true,
                        WHITE,
                        false,
                    );
                    button(dc, 40, 148, 58, 39, "−", false);
                    txt(
                        dc,
                        &format!("{}%", s.zoom),
                        zp(104, 148, 118, 39),
                        f(23),
                        true,
                        WHITE,
                        true,
                    );
                    button(dc, 226, 148, 58, 39, "+", false);
                    button(dc, 333, 148, 165, 39, "Сбросить размер", false);
                    button(dc, 25, 225, 239, 40, "Значки устройств ›", false);
                    button(dc, 276, 225, 239, 40, "Названия устройств ›", false);
                    txt(
                        dc,
                        "Можно потянуть за нижний угол",
                        zp(26, 265, 488, 13),
                        f(10),
                        false,
                        MUTED,
                        true,
                    );
                    boxc(dc, zp(25, 278, 490, 45), CARD, f(12));
                    txt(
                        dc,
                        "Прозрачность",
                        zp(40, 278, 320, 16),
                        f(12),
                        true,
                        WHITE,
                        false,
                    );
                    txt(
                        dc,
                        &format!("{}%", s.transparency),
                        zp(421, 278, 80, 16),
                        f(12),
                        true,
                        GREEN,
                        true,
                    );
                    boxc(
                        dc,
                        zp(SLIDER_START, 299, SLIDER_END - SLIDER_START, 4),
                        color(72, 72, 79),
                        f(4),
                    );
                    let knob = slider_x(s.transparency);
                    if knob > SLIDER_START {
                        boxc(
                            dc,
                            zp(SLIDER_START, 299, knob - SLIDER_START, 4),
                            GREEN,
                            f(4),
                        );
                    }
                    boxc(dc, zp(knob - 7, 294, 14, 14), WHITE, f(14));
                    txt(dc, "0%", zp(39, 309, 50, 12), f(9), false, MUTED, false);
                    txt(dc, "100%", zp(462, 309, 45, 12), f(9), false, MUTED, true);
                }
                14 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Язык и форматы",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    for (i, (label, left, right, left_on)) in [
                        (
                            "Язык интерфейса",
                            "Русский",
                            "Английский",
                            s.language == "ru",
                        ),
                        ("Формат времени", "24 часа", "12 часов", !s.clock12),
                        (
                            "Температура",
                            "°C  ·  Цельсий",
                            "°F  ·  Фаренгейт",
                            !s.fahrenheit,
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let y = 104 + i as i32 * 76;
                        boxc(dc, zp(25, y, 490, 69), CARD, f(12));
                        txt(dc, label, zp(40, y + 2, 460, 23), f(13), true, WHITE, false);
                        button(dc, 37, y + 27, 223, 34, left, left_on);
                        button(dc, 280, y + 27, 223, 34, right, !left_on);
                    }
                    txt(
                        dc,
                        "Форматы применяются сразу",
                        zp(25, 332, 490, 15),
                        f(10),
                        false,
                        MUTED,
                        true,
                    );
                }

                7 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Горячие клавиши",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    for (i, (name, keys)) in [
                        ("Показать островок", "Ctrl + Alt + I"),
                        ("Показать / скрыть", "Ctrl + Alt + H"),
                        ("Перевести буфер", "Ctrl + Alt + L"),
                        ("Таймер 25 минут", "Ctrl + Alt + T"),
                        ("Выход", "Ctrl + Alt + Q"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let y = 105 + i as i32 * 34;
                        txt(dc, name, zp(25, y, 284, 29), f(14), false, WHITE, false);
                        button(dc, 310, y, 205, 29, keys, false);
                    }
                    txt(
                        dc,
                        &format!("Зарегистрировано {}/5 сочетаний", s.hotkeys),
                        zp(25, 286, 490, 33),
                        f(12),
                        false,
                        MUTED,
                        false,
                    );
                }
                10 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Громкость приложения",
                        zp(130, 58, 385, 36),
                        f(21),
                        true,
                        WHITE,
                        false,
                    );
                    let source = if stats.source.is_empty() {
                        "Запусти музыку".into()
                    } else {
                        format!(
                            "Источник: {}",
                            crate::metrics::media_source_label(&stats.source)
                        )
                    };
                    txt(dc, &source, zp(25, 98, 490, 22), f(13), true, MUTED, false);
                    let first = s
                        .audio_scroll
                        .min(stats.audio_candidates.len().saturating_sub(5));
                    for (i, c) in stats
                        .audio_candidates
                        .iter()
                        .skip(first)
                        .take(5)
                        .enumerate()
                    {
                        let y = 123 + i as i32 * 32;
                        let selected = c.exe == stats.audio_target;
                        boxc(
                            dc,
                            zp(25, y, 490, 29),
                            if selected { color(44, 70, 57) } else { CARD },
                            f(10),
                        );
                        txt(dc, &c.name, zp(36, y, 240, 29), f(13), true, WHITE, false);
                        txt(dc, &c.exe, zp(277, y, 170, 29), f(11), false, MUTED, false);
                        txt(
                            dc,
                            if selected {
                                "✓"
                            } else if c.active {
                                "●"
                            } else {
                                "○"
                            },
                            zp(468, y, 35, 29),
                            f(13),
                            true,
                            if selected || c.active { GREEN } else { MUTED },
                            true,
                        );
                    }
                    if stats.audio_candidates.is_empty() {
                        txt(
                            dc,
                            "Windows не вернула аудиосессии",
                            zp(25, 150, 490, 40),
                            f(14),
                            false,
                            MUTED,
                            true,
                        );
                    }
                    button(dc, 25, 286, 200, 34, "Автовыбор", false);
                    button(dc, 236, 286, 279, 34, "Сохранить диагностику", false);
                    txt(
                        dc,
                        if s.input_status.is_empty() {
                            "Выбери процесс проигрывателя · колесо для списка"
                        } else {
                            &s.input_status
                        },
                        zp(25, 321, 490, 23),
                        f(11),
                        false,
                        MUTED,
                        true,
                    );
                }

                11 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Порядок вкладок",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    for (i, &id) in s.order.iter().enumerate() {
                        let y = 101 + i as i32 * 29;
                        boxc(dc, zp(25, y, 490, 27), CARD, f(10));
                        txt(dc, TABS[id], zp(38, y, 320, 27), f(14), true, WHITE, false);
                        if i > 0 {
                            button(dc, 397, y, 50, 27, "↑", false);
                        }
                        if i < 6 {
                            button(dc, 455, y, 50, 27, "↓", false);
                        }
                    }
                    button(dc, 25, 310, 490, 30, "Сбросить порядок", false);
                }
                12 => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Игровой режим",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    txt(
                        dc,
                        "Только активное окно известной игры",
                        zp(25, 96, 490, 18),
                        f(13),
                        true,
                        GREEN,
                        false,
                    );
                    txt(
                        dc,
                        "Dota 2, Apex, Fortnite, CS2 и другие игры",
                        zp(25, 114, 490, 18),
                        f(11),
                        false,
                        MUTED,
                        false,
                    );
                    let first = s.game_scroll.min(s.custom_games.len().saturating_sub(3));
                    for (i, name) in s.custom_games.iter().skip(first).take(3).enumerate() {
                        let y = 137 + i as i32 * 31;
                        boxc(dc, zp(25, y, 490, 29), CARD, f(10));
                        txt(dc, name, zp(37, y, 360, 29), f(13), true, WHITE, false);
                        button(dc, 448, y, 57, 29, "×", false);
                    }
                    if s.custom_games.is_empty() {
                        txt(
                            dc,
                            "Другие игры можно добавить по имени EXE.",
                            zp(25, 150, 490, 32),
                            f(13),
                            false,
                            MUTED,
                            true,
                        );
                    }
                    draw_editor(dc, s, Field::GameExe, "Имя игры, например game.exe");
                    button(dc, 383, 245, 132, 34, "Добавить", true);
                    txt(
                        dc,
                        if s.input_status.is_empty() {
                            "Браузеры, лаунчеры и Alt+Tab не активируют режим."
                        } else {
                            &s.input_status
                        },
                        zp(25, 284, 490, 40),
                        f(12),
                        false,
                        MUTED,
                        true,
                    );
                }

                _ => {
                    button(dc, 25, 59, 90, 33, "‹ Назад", false);
                    txt(
                        dc,
                        "Telegram и Discord",
                        zp(130, 58, 385, 36),
                        f(22),
                        true,
                        WHITE,
                        false,
                    );
                    let status = if stats.notify_status.is_empty() {
                        "Доступ к уведомлениям выключен"
                    } else {
                        &stats.notify_status
                    };
                    txt(dc, status, zp(25, 100, 490, 30), f(13), false, MUTED, false);
                    for (i, (name, body)) in stats.notifications.iter().take(3).enumerate() {
                        let y = 138 + i as i32 * 43;
                        boxc(dc, zp(25, y, 490, 40), CARD, f(12));
                        txt(dc, name, zp(35, y, 88, 40), f(12), true, GREEN, false);
                        rawtxt(dc, body, zp(126, y, 377, 40), f(12), false, WHITE, false);
                    }
                    button(
                        dc,
                        25,
                        282,
                        230,
                        44,
                        if crate::notifications::enabled() {
                            "Отключить доступ"
                        } else {
                            "Разрешить уведомления"
                        },
                        true,
                    );
                    button(dc, 265, 282, 250, 44, "Ответить на звонок Discord", false);
                }
            }
            if let Some((text, _)) = &s.alert {
                boxc(dc, zp(15, 325, 510, 24), color(65, 52, 31), f(14));
                txt(
                    dc,
                    &format!("{}   ×", alert_caption(text)),
                    zp(21, 325, 498, 24),
                    f(12),
                    true,
                    color(255, 222, 156),
                    false,
                );
            }
        }
    }

    unsafe fn side_chrono(dc: H, s: &State, (width, _): (i32, i32)) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let z = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let timer = timer_active(s);
        let sw = stopwatch_active(s);
        let br = CreateSolidBrush(BLACK);
        FillRect(
            dc,
            &z(7, 15, width - 14, if timer && sw { 155 } else { 105 }),
            br,
        );
        DeleteObject(br);
        let mut y = 28;
        if timer {
            txt(
                dc,
                "Таймер",
                z(1, y, width - 2, 16),
                f(9),
                true,
                GREEN,
                true,
            );
            let value = hms(remain(s) as u64);
            let (hm, sec) = value.rsplit_once(':').unwrap_or((&value, ""));
            txt(
                dc,
                hm,
                z(2, y + 20, width - 4, 19),
                f(11),
                true,
                WHITE,
                true,
            );
            txt(
                dc,
                &format!(":{sec}"),
                z(2, y + 38, width - 4, 16),
                f(11),
                true,
                WHITE,
                true,
            );
            y += 64;
        }
        if sw {
            txt(dc, "Сек.", z(2, y, width - 4, 15), f(9), true, MUTED, true);
            let (main, fraction) = stopwatch_parts(stopwatch(s));
            let (hm, sec) = main.rsplit_once(':').unwrap_or((&main, ""));
            txt(
                dc,
                hm,
                z(2, y + 17, width - 4, 17),
                f(11),
                true,
                WHITE,
                true,
            );
            txt(
                dc,
                &format!(":{sec}"),
                z(2, y + 33, width - 4, 15),
                f(11),
                true,
                WHITE,
                true,
            );
            txt(
                dc,
                &fraction,
                z(1, y + 51, width - 2, 15),
                f(9),
                true,
                GREEN,
                true,
            );
        }
    }
    unsafe fn side_music(
        dc: H,
        s: &State,
        width: i32,
        stats: &crate::native::Stats,
        draw_title: bool,
    ) {
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let z = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let area = z(6, 62, width - 12, 19);
        let br = CreateSolidBrush(BLACK);
        if draw_title {
            FillRect(dc, &area, br);
        }
        FillRect(dc, &z(3, 84, width - 6, 25), br);
        DeleteObject(br);
        if draw_title {
            let size = f(13);
            let measured = title_width(dc, &stats.title, s.scale);
            if measured <= (area.r - area.l) as f32 {
                rawtxt(dc, &stats.title, area, size, true, WHITE, true);
            } else {
                let step = measured + f(18) as f32;
                let offset = ((s.marquee_phase - 0.65).max(0.) * 30. * s.scale) % step;
                for dx in [0., step] {
                    draw_text_clipped(
                        dc,
                        &stats.title,
                        r(
                            (area.l as f32 - offset + dx).round() as i32,
                            area.t,
                            measured.ceil() as i32 + f(12),
                            area.b - area.t,
                        ),
                        size,
                        true,
                        WHITE,
                        false,
                        false,
                        Some(area),
                    );
                }
            }
        }
        if stats.playing {
            for (j, v) in s.wave.iter().enumerate() {
                let h = (3. + v.clamp(0., 1.) * 15.).round() as i32;
                boxc(
                    dc,
                    z(width / 2 - 13 + j as i32 * 6, 95 - h / 2, 3, h),
                    WHITE,
                    f(3),
                );
            }
        }
    }
    unsafe fn draw_side_compact(dc: H, s: &State, size: (i32, i32)) {
        let (width, height) = size;
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let z = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let br = CreateSolidBrush(BLACK);
        FillRect(dc, &z(0, 0, width, height), br);
        DeleteObject(br);
        let stats = s.stats.lock().map(|a| a.clone()).unwrap_or_default();
        use crate::dock::{SIDE_DEVICE_INSET, SIDE_DEVICE_OFFSET, SIDE_DOT_Y};
        use crate::personal::IDLE_DOT_DIAMETER;
        let devices_y = height - SIDE_DEVICE_OFFSET
            + crate::layout_settings::side_device_reduction(s.compact_devices);
        let mut idle = false;
        if let Some((text, _)) = &s.alert {
            let accent = color(255, 222, 156);
            boxc(dc, z(width / 2 - 3, 25, 7, 7), accent, f(7));
            let area = z(3, 44, width - 6, devices_y - 56);
            draw_text_clipped(
                dc,
                &alert_caption(text),
                area,
                f(10),
                true,
                accent,
                true,
                true,
                Some(area),
            );
        } else if timer_active(s) || stopwatch_active(s) {
            side_chrono(dc, s, size);
        } else if s.show_in_games && s.in_game {
            let fps = game_fps(s, &stats)
                .map(|n| n.to_string())
                .unwrap_or("—".into());
            let ram_label = if s.language == "en" {
                "RAM GB"
            } else {
                "RAM ГБ"
            };
            for (i, (label, value)) in [
                ("FPS", fps),
                ("CPU", pc(s.cpu)),
                ("GPU", pc(stats.gpu)),
                (ram_label, ram_gib(s, false)),
            ]
            .iter()
            .enumerate()
            {
                let y = 16 + i as i32 * 23;
                txt(dc, label, z(1, y, width - 2, 12), f(8), false, MUTED, true);
                txt(
                    dc,
                    value,
                    z(1, y + 12, width - 2, 13),
                    f(10),
                    true,
                    if i == 0 { GREEN } else { WHITE },
                    true,
                );
            }
        } else if compact_media_visible(s, &stats) {
            if !artwork(dc, z((width - 25) / 2, 24, 25, 25), &stats) {
                txt(dc, "♪", z(2, 20, width - 4, 33), f(17), true, MUTED, true);
            }
            side_music(dc, s, width, &stats, true);
        } else if !s.dnd && !stats.notifications.is_empty() {
            let area = z(3, 25, width - 6, devices_y - 35);
            draw_text_clipped(
                dc,
                &stats.notifications[0].0,
                area,
                f(9),
                true,
                WHITE,
                true,
                true,
                Some(area),
            );
        } else {
            idle = true;
            boxc(
                dc,
                z(
                    (width - IDLE_DOT_DIAMETER) / 2,
                    SIDE_DOT_Y,
                    IDLE_DOT_DIAMETER,
                    IDLE_DOT_DIAMETER,
                ),
                GREEN,
                f(IDLE_DOT_DIAMETER),
            );
        }
        if !idle && devices_y > 20 && s.compact_devices.iter().any(|&v| v) {
            boxc(
                dc,
                z(12, devices_y - 6, width - 24, 1),
                color(52, 52, 57),
                f(1),
            );
        }
        for (slot, (j, p)) in device_indicators(&stats)
            .iter()
            .enumerate()
            .filter(|(j, _)| s.compact_devices[*j])
            .enumerate()
        {
            let x = (width - 25) / 2;
            let y = devices_y + SIDE_DEVICE_INSET + slot as i32 * 29;
            let c = if p.connected {
                GREEN
            } else if p.known {
                color(234, 103, 110)
            } else {
                MUTED
            };
            let charge = match p.percent {
                Some(0..=20) => color(240, 111, 106),
                Some(21..=45) => color(230, 190, 101),
                _ => GREEN,
            };
            ring(
                dc,
                z(x, y, 25, 25),
                p.percent.unwrap_or(0),
                if p.percent.is_some() { charge } else { c },
                f(if p.percent.is_some() { 2 } else { 1 }),
            );
            peripheral_glyph(dc, z(x + 5, y + 5, 15, 15), j, c);
        }
        time_icon(dc, z(width / 2 - 8, height - 50, 16, 16), s.phase);
        if let Some(period) = s.clock_period {
            txt(
                dc,
                &s.clock,
                z(1, height - 34, width - 2, 19),
                f(11),
                true,
                WHITE,
                true,
            );
            txt(
                dc,
                period,
                z(1, height - 17, width - 2, 11),
                f(8),
                true,
                MUTED,
                true,
            );
        } else {
            txt(
                dc,
                &s.clock,
                z(1, height - 30, width - 2, 22),
                f(11),
                true,
                WHITE,
                true,
            );
        }
    }

    unsafe fn draw_side_frame(dc: H, s: &State) {
        use crate::dock::{Edge, SIDE_BODY_Y, SIDE_H, SIDE_TABS_Y, SIDE_TAB_STEP, SIDE_W};
        let f = |v: i32| (v as f32 * s.scale).round() as i32;
        let z = |x: i32, y: i32, w: i32, h: i32| r(f(x), f(y), f(w), f(h));
        let br = CreateSolidBrush(BLACK);
        FillRect(dc, &z(0, 0, SIDE_W, SIDE_H), br);
        DeleteObject(br);
        let grip = if s.drag.is_some() {
            WHITE
        } else {
            color(107, 107, 116)
        };
        boxc(dc, z(SIDE_W / 2 - 20, 5, 40, 3), grip, f(3));
        boxc(
            dc,
            z(
                if s.dock.edge == Edge::Right {
                    SIDE_W - 8
                } else {
                    5
                },
                236,
                3,
                41,
            ),
            grip,
            f(3),
        );
        txt(
            dc,
            "IsleCue",
            z(19, 15, SIDE_W - 100, 31),
            f(17),
            true,
            WHITE,
            false,
        );
        txt(
            dc,
            "−",
            z(SIDE_W - 76, 15, 29, 31),
            f(20),
            true,
            MUTED,
            true,
        );
        txt(
            dc,
            "×",
            z(SIDE_W - 46, 15, 32, 31),
            f(20),
            true,
            MUTED,
            true,
        );
        for (slot, &i) in s.order.iter().enumerate() {
            let y = SIDE_TABS_Y + slot as i32 * SIDE_TAB_STEP;
            let selected = i == s.tab.min(6);
            boxc(
                dc,
                z(18, y, SIDE_W - 36, 30),
                if selected { WHITE } else { CARD },
                f(12),
            );
            txt(
                dc,
                TABS[i],
                z(30, y, SIDE_W - 60, 30),
                f(14),
                selected,
                if selected { BLACK } else { MUTED },
                false,
            );
        }
        boxc(
            dc,
            z(18, SIDE_BODY_Y - 5, SIDE_W - 36, 1),
            color(52, 52, 57),
            f(1),
        );
    }

    // DIBs stay allocated across frames; layout content is redrawn only when data changes.
    // The compositor presents size, pixels and position together in one API call.
    struct Surface {
        dc: H,
        bmp: H,
        old: H,
        bits: *mut u32,
        w: i32,
        h: i32,
    }
    impl Surface {
        unsafe fn new(w: i32, h: i32) -> Option<Self> {
            let dc = CreateCompatibleDC(nil());
            if dc.is_null() {
                return None;
            }
            let info = [
                40u32,
                w as u32,
                (-h) as u32,
                (32 << 16) | 1,
                0,
                0,
                0,
                0,
                0,
                0,
            ];
            let mut bits = nil();
            let bmp = CreateDIBSection(dc, info.as_ptr(), 0, &mut bits, nil(), 0);
            if bmp.is_null() || bits.is_null() {
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bmp);
            Some(Self {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
    impl Drop for Surface {
        fn drop(&mut self) {
            unsafe {
                SelectObject(self.dc, self.old);
                DeleteObject(self.bmp);
                DeleteDC(self.dc);
            }
        }
    }
    #[derive(Default)]
    struct FrameCache {
        sharp: bool,
        expanded: Option<Surface>,
        compact: Option<Surface>,
        body: Option<Surface>,
        body_hi: Option<Surface>,
        out: Option<Surface>,
        dpi: f32,
        compact_size: (i32, i32),
        side: bool,
        body_pending: bool,
    }
    thread_local! {static FRAMES:RefCell<FrameCache>=RefCell::new(FrameCache::default());}
    unsafe fn copy_layer(
        dst: &Surface,
        src: &Surface,
        w: i32,
        h: i32,
        alpha: u32,
        edge: crate::dock::Edge,
    ) {
        if alpha == 0 {
            return;
        }
        let offset = crate::dock::layer_x(edge, w, src.w);
        let dx = offset.max(0);
        let sx = (-offset).max(0);
        let cw = (src.w - sx).min(w - dx);
        let offset_y = if edge != crate::dock::Edge::Top {
            (h - src.h) / 2
        } else {
            0
        };
        let dy = offset_y.max(0);
        let sy = (-offset_y).max(0);
        let ch = (h - dy).min(src.h - sy);
        if cw <= 0 || ch <= 0 {
            return;
        }
        if alpha == 255 {
            BitBlt(dst.dc, dx, dy, cw, ch, src.dc, sx, sy, 0x00cc0020);
        } else {
            AlphaBlend(dst.dc, dx, dy, cw, ch, src.dc, sx, sy, cw, ch, alpha << 16);
        }
    }
    unsafe fn compose(
        w: H,
        s: &mut State,
        compact: (i32, i32),
        redraw: bool,
        wheel_patch: bool,
        chrono_patch: bool,
        visual_patch: bool,
    ) -> bool {
        FRAMES.with(|cache| {
            use crate::dock::{
                expanded_size, MAIN_BODY_Y, SIDE_BODY_SCALE, SIDE_BODY_X, SIDE_BODY_Y,
            };
            let mut c = cache.borrow_mut();
            let dpi = s.scale;
            let f = |v: i32| (v as f32 * dpi).round().max(1.) as i32;
            let side = s.dock.vertical();
            let full = expanded_size(side);
            let body_scale = if side { dpi * SIDE_BODY_SCALE } else { dpi };
            let bf = |v: i32| (v as f32 * body_scale).round().max(1.) as i32;
            let sharp = side && s.resize.is_none() && bf(540) <= 750;
            let format_changed = c.dpi != s.scale || c.side != side || c.sharp != sharp;
            let changed = format_changed || c.compact_size != compact;
            if format_changed || c.expanded.is_none() || c.out.is_none() {
                c.expanded = Surface::new(f(full.0), f(full.1));
                c.body = if side {
                    Surface::new(bf(540), bf(350))
                } else {
                    None
                };
                // At higher native pixel densities direct text is already finely sampled.
                c.body_hi = if sharp {
                    Surface::new(2 * bf(540), 2 * bf(350))
                } else {
                    None
                };
                c.sharp = sharp;
                c.out = Surface::new(f(if side { full.0 } else { 680 }), f(full.1));
                c.dpi = s.scale;
                c.side = side;
            }
            if changed || c.compact.is_none() {
                c.compact = Surface::new(f(compact.0), f(compact.1));
                c.compact_size = compact;
            }
            let redraw_frame = changed || redraw;
            if redraw_frame {
                c.body_pending = true;
            }
            let redraw_body =
                crate::performance::need_body(c.body_pending, s.exp, s.size != compact);
            if redraw_body {
                c.body_pending = false;
            }
            let (Some(expanded), Some(small), Some(out)) = (&c.expanded, &c.compact, &c.out) else {
                return false;
            };
            let body = if side {
                let Some(b) = &c.body else { return false };
                b
            } else {
                expanded
            };
            let mut blit_body = false;
            if redraw_frame {
                if side {
                    draw_side_compact(small.dc, s, compact);
                } else {
                    draw_layout(small.dc, s, compact, false);
                }
            }
            if redraw_body {
                s.scale = body_scale;
                if let Some(hi) = &c.body_hi {
                    s.scale = 2. * body_scale;
                    SIDE_PAINT.with(|p| p.set((s.scale, true)));
                    let brush = CreateSolidBrush(BLACK);
                    FillRect(hi.dc, &r(0, 0, hi.w, hi.h), brush);
                    DeleteObject(brush);
                    draw_layout(hi.dc, s, (540, 350), true);
                    SIDE_PAINT.with(|p| p.set((0., false)));
                    GdiFlush();
                    let source =
                        std::slice::from_raw_parts(hi.bits, (hi.w as usize) * (hi.h as usize));
                    let target = std::slice::from_raw_parts_mut(
                        body.bits,
                        (body.w as usize) * (body.h as usize),
                    );
                    crate::resample::half_rgb(source, target, body.w as usize, body.h as usize);
                } else {
                    if side {
                        SIDE_PAINT.with(|p| p.set((s.scale, false)));
                    }
                    draw_layout(body.dc, s, (540, 350), true);
                    SIDE_PAINT.with(|p| p.set((0., false)));
                }
                s.scale = dpi;
                if side {
                    draw_side_frame(expanded.dc, s);
                    blit_body = true;
                }
            } else if !redraw_frame {
                if wheel_patch && s.tab == 1 && s.wheel.is_some() {
                    s.scale = body_scale;
                    draw_wheel_panel(body.dc, s);
                    s.scale = dpi;
                    blit_body = true;
                }
                if chrono_patch {
                    if s.exp && s.tab == 1 {
                        s.scale = body_scale;
                        draw_stopwatch_card(body.dc, s);
                        s.scale = dpi;
                        blit_body = true;
                    }
                    if !s.exp && s.alert.is_none() && stopwatch_active(s) {
                        if side {
                            side_chrono(small.dc, s, compact);
                        } else {
                            draw_layout(small.dc, s, compact, false);
                        }
                    }
                }
                if visual_patch {
                    if let Ok(stats) = s.stats.lock() {
                        if !s.exp && compact_media_visible(s, &stats) {
                            let title_dirty = compact_marquee_needed(s, compact, &stats);
                            if side {
                                side_music(small.dc, s, compact.0, &stats, title_dirty);
                            } else {
                                if title_dirty {
                                    compact_title(
                                        small.dc,
                                        s,
                                        compact.0
                                            - crate::layout_settings::device_width(
                                                s.compact_devices,
                                            ),
                                        &stats,
                                    );
                                }
                                if wave_visible(s, &stats) {
                                    compact_wave(
                                        small.dc,
                                        s,
                                        compact.0
                                            - crate::layout_settings::device_width(
                                                s.compact_devices,
                                            ),
                                    );
                                }
                            }
                        }
                        if s.exp && s.tab == 0 && stats.playing && stats.duration == 0 {
                            s.scale = body_scale;
                            draw_media_progress(body.dc, s, &stats);
                            s.scale = dpi;
                            blit_body = true;
                        }
                    }
                }
            }
            if side && blit_body {
                let sy = bf(MAIN_BODY_Y);
                let dy = f(SIDE_BODY_Y);
                BitBlt(
                    expanded.dc,
                    f(SIDE_BODY_X),
                    dy,
                    body.w,
                    (body.h - sy).min(expanded.h - dy),
                    body.dc,
                    0,
                    sy,
                    0x00cc0020,
                );
            }
            GdiFlush();
            let (width, height) = (f(s.size.0), f(s.size.1));
            if width > out.w || height > out.h {
                return false;
            }
            let br = CreateSolidBrush(BLACK);
            FillRect(out.dc, &r(0, 0, width, height), br);
            DeleteObject(br);
            let openness = (if side {
                (s.size.0 - compact.0) as f32 / (full.0 - compact.0) as f32
            } else {
                (s.size.1 - compact.1) as f32 / (full.1 - compact.1) as f32
            })
            .clamp(0., 1.);
            let (a, b) = frame_opacities(openness);
            copy_layer(out, small, width, height, a, s.dock.edge);
            copy_layer(out, expanded, width, height, b, s.dock.edge);
            if s.exp && fully_open(s) {
                let left = left_corner(s);
                let x = if left { f(8) } else { width - f(8) };
                let y = height - f(8);
                let tone = if s.resize.is_some() {
                    WHITE
                } else {
                    color(121, 121, 135)
                };
                if let Some(icon) = Icon::new(out.dc, r(0, 0, 32, 32)) {
                    for n in [5, 9, 13] {
                        let d = f(n);
                        if left {
                            icon.soft_line(
                                x as f32,
                                (y - d) as f32,
                                (x + d) as f32,
                                y as f32,
                                1.1 * s.scale,
                                tone,
                            );
                        } else {
                            icon.soft_line(
                                (x - d) as f32,
                                y as f32,
                                x as f32,
                                (y - d) as f32,
                                1.1 * s.scale,
                                tone,
                            );
                        }
                    }
                }
            }
            GdiFlush();
            // Premultiplied BGRA. Only corner pixels need fractional alpha.
            let radius = ((18. + 6. * openness) * s.scale)
                .min(width as f32 / 2.)
                .min(height as f32 / 2.);
            for y in 0..height {
                let row = std::slice::from_raw_parts_mut(
                    out.bits.add(y as usize * out.w as usize),
                    width as usize,
                );
                for pixel in row.iter_mut() {
                    *pixel |= 0xff000000;
                }
                let py = (y as f32 + 0.5).min(height as f32 - y as f32 - 0.5);
                if py >= radius {
                    continue;
                }
                let dy = radius - py;
                for x in 0..radius.ceil() as usize {
                    let dx = radius - (x as f32 + 0.5);
                    let alpha = ((radius + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.) * 255.)
                        .round() as u32;
                    row[x] = premul(row[x], alpha);
                    let right = width as usize - 1 - x;
                    if right != x {
                        row[right] = premul(row[right], alpha);
                    }
                }
            }
            let [x, y] = s
                .drag
                .map(|d| d.position)
                .unwrap_or_else(|| s.dock.position(s.mon.a(), (width, height), f(5)));
            let pos = Pt { x, y };
            let size = Pt {
                x: width,
                y: height,
            };
            let origin = Pt { x: 0, y: 0 };
            let blend = 0x01000000u32 | (transparency_alpha(s.transparency, openness) << 16);
            UpdateLayeredWindow(w, nil(), &pos, &size, out.dc, &origin, 0, &blend, 2) != 0
        })
    }
    fn mark_dirty() {
        S.with(|a| {
            if let Ok(mut state) = a.try_borrow_mut() {
                if let Some(s) = state.as_mut() {
                    s.dirty = true;
                }
            }
        });
    }
    unsafe fn begin_editor(w: H, f: Field) {
        let old = GetForegroundWindow();
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                if old != w {
                    s.previous_focus = old;
                }
                s.editor = Some(f);
                s.pending_high = None;
                s.input_status.clear();
                s.dirty = true;
            }
        });
        SetForegroundWindow(w);
        SetFocus(w);
        if GetForegroundWindow() != w {
            S.with(|a| {
                if let Some(s) = a.borrow_mut().as_mut() {
                    s.input_status = "Кликни поле ещё раз для ввода.".into();
                    s.editor = None;
                    s.dirty = true;
                }
            });
        }
    }
    unsafe fn end_editor(w: H, restore: bool) {
        let previous = S.with(|a| {
            let Ok(mut a) = a.try_borrow_mut() else {
                return nil();
            };
            let Some(s) = a.as_mut() else { return nil() };
            if s.editor.take().is_some() {
                s.dirty = true;
            }
            s.text_drag = None;
            s.translation_scroll_drag = None;
            s.pending_high = None;
            let p = s.previous_focus;
            s.previous_focus = nil();
            p
        });
        if restore
            && !previous.is_null()
            && previous != w
            && GetForegroundWindow() == w
            && IsWindow(previous) != 0
        {
            SetForegroundWindow(previous);
        }
    }
    unsafe fn char_input(w: H, ch: u16) {
        let field = S.with(|a| a.borrow().as_ref().and_then(|s| s.editor));
        let Some(f) = field else { return };
        if ch == 27 {
            end_editor(w, true);
            return;
        }
        if ch == 9 {
            if matches!(f, Field::Note | Field::Delay) {
                begin_editor(
                    w,
                    if f == Field::Note {
                        Field::Delay
                    } else {
                        Field::Note
                    },
                );
            }
            return;
        }
        if ch == 13 || (ch == 10 && f == Field::TranslateText) {
            if f == Field::TranslateText {
                if GetKeyState(0x11) < 0 {
                    start_translation();
                } else {
                    S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            s.translate_input.insert_multiline("\n", 4000);
                            schedule_translation(s, false);
                        }
                    });
                }
                return;
            }
            let ok = S.with(|a| {
                let mut a = a.borrow_mut();
                let Some(s) = a.as_mut() else { return false };
                let ok = if f == Field::Timer {
                    start_custom(s)
                } else if f == Field::GameExe {
                    add_game(s)
                } else if f == Field::DeviceName {
                    save_device_name(s, false)
                } else {
                    add_note(s)
                };
                s.dirty = true;
                ok
            });
            if ok {
                end_editor(w, true);
            }
            return;
        }
        let paste = if ch == 22 { clipboard(w) } else { None };
        if ch == 3 || ch == 24 {
            let t = S
                .with(|a| {
                    a.borrow_mut().as_mut().map(|s| {
                        let e = editor_mut(s, f);
                        let t = e.selection_text().unwrap_or(&e.text).to_owned();
                        if ch == 24 && e.delete_selection() {
                            if f == Field::TranslateText {
                                schedule_translation(s, false);
                            }
                            s.dirty = true;
                        }
                        t
                    })
                })
                .unwrap_or_default();
            copy_text(w, &t);
            return;
        }
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                s.input_status.clear();
                s.dirty = true;
                if f == Field::Timer && s.deadline.is_none() && s.paused.is_none() {
                    s.timer_ready = true;
                }
                let max = match f {
                    Field::TranslateText => 4000,
                    Field::Note => 300,
                    Field::GameExe => 100,
                    Field::DeviceName => crate::device_names::MAX_CHARS,
                    _ => 12,
                };
                let numeric = matches!(f, Field::Timer | Field::Delay);
                if (0xd800..=0xdbff).contains(&ch) {
                    s.pending_high = Some(ch);
                    return;
                }
                let pending = s.pending_high.take();
                if f == Field::TranslateText {
                    s.input_scroll = None;
                }
                let e = editor_mut(s, f);
                let before = e.text.clone();
                match ch {
                    1 => e.select_everything(),
                    8 => e.backspace(),
                    22 => {
                        if let Some(t) = paste.as_ref() {
                            if f == Field::TranslateText {
                                e.insert_multiline(t, max)
                            } else {
                                e.insert(&personal::clean_text(t), max, numeric)
                            }
                        }
                    }
                    32..=0xffff => {
                        let v = if (0xdc00..=0xdfff).contains(&ch) {
                            pending.and_then(|hi| {
                                char::decode_utf16([hi, ch]).next().and_then(Result::ok)
                            })
                        } else {
                            char::from_u32(ch as u32)
                        };
                        if let Some(v) = v {
                            e.insert(&v.to_string(), max, numeric);
                        }
                    }
                    _ => (),
                }
                if f == Field::TranslateText && before != e.text {
                    schedule_translation(s, false);
                }
            }
        });
    }
    unsafe fn tick(w: H) -> u64 {
        translation_tick(w);
        if S.with(|a| {
            a.borrow()
                .as_ref()
                .and_then(|s| s.drag)
                .is_some_and(|d| d.pending)
        }) {
            move_dock_drag(w);
        }
        if S.with(|a| {
            a.borrow()
                .as_ref()
                .and_then(|s| s.resize)
                .is_some_and(|d| d.pending)
        }) {
            move_resize();
        }
        let mut delay = crate::performance::IDLE_US;
        let mut show = None;
        let mut present = None;
        let mut end_edit = false;
        let mut cancel_drag = false;
        S.with(|a| {
            let mut a = a.borrow_mut();
            let Some(s) = a.as_mut() else { return };
            if s.resize.is_none() && s.prefs_last.elapsed() >= Duration::from_millis(1000) {
                save_preferences(s);
            }
            if s.deadline.is_some_and(|t| Instant::now() >= t) {
                s.deadline = None;
                s.paused = None;
                s.timer_ready = false;
                enqueue_alert(s, "Таймер завершён".into());
                s.dirty = true;
            }
            let periodic = s.last.elapsed() >= Duration::from_millis(950);
            if periodic {
                let previous = (s.mon.a(), s.refresh_hz);
                update(s);
                if previous != (s.mon.a(), s.refresh_hz) {
                    s.dirty = true;
                }
                crate::notifications::tick(&s.stats);
                crate::peripheral::check_health(&s.stats);
                let due = personal::due_notes(&mut s.notes, unix_now());
                if !due.is_empty() {
                    save_notes(s);
                    for text in due {
                        enqueue_alert(s, text);
                    }
                }
                if s.exp {
                    s.dirty = true;
                }
            }
            refresh_alerts(s);
            if s.drag.is_none() {
                let dpi = win_dpi(w);
                let need = if s.dock.vertical() {
                    (crate::dock::SIDE_W + 12, crate::dock::SIDE_H + 12)
                } else {
                    (690, 360)
                };
                let scale = crate::layout_settings::fit_scale(
                    dpi,
                    s.zoom,
                    (s.mon.r - s.mon.l, s.mon.b - s.mon.t),
                    need,
                );
                if s.scale != scale {
                    s.scale = scale;
                    s.dirty = true;
                }
            }
            let ingame = game(w, s);
            if ingame != s.in_game {
                s.in_game = ingame;
                s.dirty = true;
            }
            let fps_pid = if ingame && s.show_in_games && !s.manual_hide {
                s.game_pid
            } else {
                0
            };
            if fps_pid != s.fps_monitor.pid {
                s.fps_monitor.target(fps_pid);
                s.dirty = true;
            }
            if s.manual_hide || (!s.show_in_games && s.in_game) {
                delay = crate::performance::HIDDEN_US;
                crate::audio::set_meter_needed(false);
                crate::desktop_media::set_player_visible(false);
                cancel_drag = s.drag.take().is_some();
                if s.resize.take().is_some() {
                    cancel_drag = true;
                    save_preferences(s);
                }
                if s.visible {
                    s.visible = false;
                    s.exp = false;
                    s.animation_start = None;
                    s.hover = Hover::default();
                    end_edit = s.editor.is_some();
                    show = Some(0);
                }
                return;
            }
            let was_visible = s.visible;
            if !s.visible {
                s.visible = true;
                s.dirty = true;
                show = Some(4);
            }
            let mut p = Pt::default();
            let mut q = R::default();
            let inside = was_visible
                && GetCursorPos(&mut p) != 0
                && GetWindowRect(w, &mut q) != 0
                && inside_rect([p.x, p.y], q.a());
            let now = Instant::now();
            let was_expanded = s.exp;
            s.exp = s.hover.expanded(
                inside
                    || s.opacity_drag
                    || s.volume_drag
                    || s.seek_drag.is_some()
                    || s.drag.is_some()
                    || s.resize.is_some(),
                now,
            );
            if s.exp != was_expanded {
                s.dirty = true;
            }
            if !inside
                && !s.opacity_drag
                && !s.volume_drag
                && s.seek_drag.is_none()
                && s.drag.is_none()
                && s.resize.is_none()
            {
                if s.editor.is_some() || !s.previous_focus.is_null() {
                    end_edit = true;
                }
                s.wheel_drag = None;
            }
            let current_timer = timer_value(s);
            if s.last_timer_value != current_timer {
                s.last_timer_value = current_timer;
                s.dirty = true;
            }
            let content = s
                .stats
                .lock()
                .is_ok_and(|a| !a.title.is_empty() || (!s.dnd && !a.notifications.is_empty()));
            let compact = if s.dock.vertical() {
                (
                    crate::dock::COMPACT_THICKNESS,
                    crate::dock::compact_side(
                        s.alert.is_some(),
                        timer_active(s),
                        stopwatch_active(s),
                        s.show_in_games && s.in_game,
                        content,
                    )
                    .1 - crate::layout_settings::side_device_reduction(s.compact_devices),
                )
            } else {
                (
                    compact_width(
                        timer_active(s),
                        stopwatch_active(s),
                        s.alert.is_some(),
                        s.show_in_games && s.in_game,
                        content,
                    ) + crate::layout_settings::device_width(s.compact_devices),
                    crate::dock::COMPACT_THICKNESS,
                )
            };
            let mut wheel_patch = false;
            let mut chrono_patch = false;
            let mut visual_patch = false;
            let (peak, wave, marquee, indeterminate, snapshot, revision, new_title) = s
                .stats
                .lock()
                .map(|stats| {
                    let media_visible = !s.exp && compact_media_visible(s, &stats);
                    let wave = media_visible && stats.playing;
                    let marquee = media_visible && compact_marquee_needed(s, compact, &stats);
                    let revision = stats.media_revision;
                    let snapshot =
                        if periodic || revision != s.music_revision || s.compact_snapshot.is_none()
                        {
                            Some(compact_snapshot(s, &stats))
                        } else {
                            None
                        };
                    let new_title = (s.marquee_title != stats.title).then(|| stats.title.clone());
                    (
                        stats.audio_peak,
                        wave,
                        marquee,
                        s.exp && s.tab == 0 && stats.playing && stats.duration == 0,
                        snapshot,
                        revision,
                        new_title,
                    )
                })
                .unwrap_or((0., false, false, false, None, s.music_revision, None));
            if revision != s.music_revision {
                s.music_revision = revision;
                if s.exp {
                    s.dirty = true;
                }
            }
            if let Some(snapshot) = snapshot {
                if s.compact_snapshot.as_ref() != Some(&snapshot) {
                    s.compact_snapshot = Some(snapshot);
                    s.dirty = true;
                }
            }
            if let Some(title) = new_title {
                s.marquee_title = title;
                s.marquee_phase = 0.;
            }
            crate::audio::set_meter_needed(wave);
            crate::desktop_media::set_player_visible(s.exp && s.tab == 0);
            if wave || marquee || indeterminate {
                let interval = frame_micros(s.refresh_hz.min(120));
                delay = delay.min(interval);
                if now.saturating_duration_since(s.visual_last)
                    >= Duration::from_micros(interval.saturating_sub(300))
                {
                    let dt = now
                        .saturating_duration_since(s.visual_last)
                        .as_secs_f32()
                        .min(0.15);
                    s.visual_phase += dt;
                    s.marquee_phase += dt;
                    s.visual_last = now;
                    s.wave = crate::metrics::smooth_audio_bars(
                        s.wave,
                        if wave { peak } else { 0. },
                        s.visual_phase,
                        dt,
                    );
                    visual_patch = true;
                }
            } else {
                s.wave = [0.; 5];
                s.visual_last = now;
            }

            if s.tab == 1 && s.exp && fully_open(s) && s.wheel_rolling {
                if let Some(rolls) = s.wheel_motion.as_ref() {
                    wheel_patch = true;
                    if rolls.iter().any(|r| r.moving(now)) {
                        delay = delay.min(frame_micros(s.refresh_hz));
                    } else {
                        s.wheel_rolling = false;
                    }
                } else {
                    s.wheel_rolling = false;
                }
            }
            if s.stopwatch.is_some() && ((s.exp && s.tab == 1) || (!s.exp && s.alert.is_none())) {
                let interval = frame_micros(s.refresh_hz.min(60));
                delay = delay.min(interval);
                if now.saturating_duration_since(s.stopwatch_redraw)
                    >= Duration::from_micros(interval.saturating_sub(500))
                {
                    s.stopwatch_redraw = now;
                    chrono_patch = true;
                }
            }
            let t = if s.exp {
                crate::dock::expanded_size(s.dock.vertical())
            } else {
                compact
            };
            if s.motion.to != t {
                s.animation_start = Some(now);
                s.animation_frames = 0;
            }
            s.motion.retarget(t, now);
            let next = s.motion.at(now);
            if s.motion.progress(now) < 1. {
                delay = frame_micros(s.refresh_hz);
            }
            if s.drag.is_some() {
                delay = delay.min(frame_micros(s.refresh_hz.min(120)));
            }
            if s.resize.is_some() {
                delay = 33_333;
            }
            if next != s.size || s.dirty || wheel_patch || chrono_patch || visual_patch {
                let redraw = s.dirty;
                s.size = next;
                s.dirty = false;
                present = Some((compact, redraw, wheel_patch, chrono_patch, visual_patch));
            }
        });
        if cancel_drag {
            ReleaseCapture();
        }
        if end_edit || cancel_drag {
            end_editor(w, true);
        }
        if let Some((compact, redraw, wheel_patch, chrono_patch, visual_patch)) = present {
            let ok = S.with(|a| {
                a.borrow_mut().as_mut().is_some_and(|s| {
                    compose(
                        w,
                        s,
                        compact,
                        redraw,
                        wheel_patch,
                        chrono_patch,
                        visual_patch,
                    )
                })
            });
            if !ok {
                let code = GetLastError();
                msg(&format!("Ошибка отрисовки окна: {code}"), "IsleCue");
                DestroyWindow(w);
            } else {
                S.with(|a| {
                    if let Some(s) = a.borrow_mut().as_mut() {
                        if s.animation_start.is_some() {
                            s.animation_frames += 1;
                        }
                    }
                });
            }
        }
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                let now = Instant::now();
                if s.motion.progress(now) >= 1. {
                    if let Some(start) = s.animation_start.take() {
                        let seconds = now.saturating_duration_since(start).as_secs_f64();
                        if seconds >= 0.15 && s.animation_frames > 0 {
                            s.last_present_rate =
                                Some((s.animation_frames as f64 / seconds).round() as u32);
                            if s.tab == 6 {
                                s.dirty = true;
                            }
                        }
                    }
                }
            }
        });
        if let Some(n) = show {
            ShowWindow(w, n);
        }
        delay
    }
    unsafe fn media(k: u8) {
        keybd_event(k, 0, 0, 0);
        keybd_event(k, 0, 2, 0)
    }
    unsafe fn clipboard(w: H) -> Option<String> {
        clipboard_read(w, false)
    }
    unsafe fn private_clipboard_format() -> bool {
        let exclude =
            RegisterClipboardFormatW(wide("ExcludeClipboardContentFromMonitorProcessing").as_ptr());
        if exclude != 0 && IsClipboardFormatAvailable(exclude) != 0 {
            return true;
        }
        for name in ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
            let format = RegisterClipboardFormatW(wide(name).as_ptr());
            if format == 0 || IsClipboardFormatAvailable(format) == 0 {
                continue;
            }
            let h = GetClipboardData(format);
            if h.is_null() {
                return true;
            }
            if GlobalSize(h) < 4 {
                return true;
            }
            let p = GlobalLock(h);
            if p.is_null() {
                return true;
            }
            let flag = std::ptr::read_unaligned(p.cast::<u32>());
            GlobalUnlock(h);
            if flag == 0 {
                return true;
            }
        }
        false
    }
    unsafe fn clipboard_read(w: H, automatic: bool) -> Option<String> {
        if OpenClipboard(w) == 0 {
            return None;
        }
        if automatic && private_clipboard_format() {
            CloseClipboard();
            return None;
        }
        let h = GetClipboardData(13);
        let v = if h.is_null() {
            None
        } else {
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                None
            } else {
                let a = std::slice::from_raw_parts(p, (GlobalSize(h) / 2).min(4001));
                let n = a.iter().position(|v| *v == 0).unwrap_or(a.len());
                let st = String::from_utf16_lossy(&a[..n.min(4000)]);
                GlobalUnlock(h);
                if st.trim().is_empty() {
                    None
                } else {
                    Some(st)
                }
            }
        };
        CloseClipboard();
        v
    }
    unsafe fn msg(s: &str, title: &str) {
        MessageBoxW(nil(), wide(s).as_ptr(), wide(title).as_ptr(), 0x40000);
    }
    fn schedule_translation(s: &mut State, immediate: bool) {
        s.worker.invalidate(JobKind::Manual);
        s.output_scroll = 0;
        s.input_scroll = None;
        s.translation_wheel = [0; 2];
        s.dirty = true;
        s.manual_due = None;
        if s.translate_input.text.trim().is_empty() {
            if let Ok(mut r) = s.trans.lock() {
                *r = ResultView::default();
            }
            return;
        }
        s.manual_due =
            Some(Instant::now() + Duration::from_millis(if immediate { 0 } else { 550 }));
        if let Ok(mut r) = s.trans.lock() {
            r.output.clear();
            r.status = "Перевожу после паузы…".into();
            r.busy = true;
        }
    }
    fn submit_manual(s: &mut State) {
        s.manual_due = None;
        let text = s.translate_input.text.clone();
        if let Err(e) = translator::validate(&s.source_lang, &s.target_lang, &text) {
            if let Ok(mut r) = s.trans.lock() {
                *r = ResultView {
                    status: e,
                    ..Default::default()
                };
            }
            return;
        }
        let job = Job {
            kind: JobKind::Manual,
            id: s.worker.current(JobKind::Manual),
            source: s.source_lang.clone(),
            target: s.target_lang.clone(),
            text,
        };
        s.worker.submit(job);
    }
    fn start_translation() {
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                schedule_translation(s, true);
            }
        });
    }
    unsafe fn paste_translation(w: H, hotkey: bool) {
        let text = clipboard(w);
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                s.tab = 5;
                s.manual_hide = false;
                s.dirty = true;
                if let Some(t) = text {
                    s.translate_input.set("");
                    s.translate_input.insert_multiline(&t, 4000);
                    s.input_status.clear();
                    schedule_translation(s, hotkey);
                } else {
                    s.input_status = "Буфер обмена пуст.".into();
                }
            }
        });
    }
    fn open_clip_result(s: &mut State) {
        if let Some(last) = s.clip_preview.clone() {
            s.worker.invalidate(JobKind::Manual);
            s.manual_due = None;
            s.tab = 5;
            s.source_lang = last.job.source;
            s.target_lang = last.job.target;
            s.translate_input.set(&last.job.text);
            s.output_scroll = 0;
            s.input_scroll = None;
            s.translation_wheel = [0; 2];
            if let Ok(mut r) = s.trans.lock() {
                *r = ResultView {
                    output: last.output,
                    ..Default::default()
                };
            }
            s.dirty = true;
        }
    }
    fn alert_caption(text: &str) -> String {
        if let Some(body) = text.strip_prefix("Перевод: ") {
            format!("{}{body}", crate::locale::tr("Перевод: "))
        } else {
            format!(
                "{}{}",
                crate::locale::tr("Напоминание: "),
                crate::locale::tr(text)
            )
        }
    }
    unsafe fn translation_tick(w: H) {
        let clipboard_due = S.with(|a| {
            let mut a = a.borrow_mut();
            let Some(s) = a.as_mut() else { return false };
            let rev = s.worker.revision.load(std::sync::atomic::Ordering::Acquire);
            if rev != s.trans_revision {
                s.trans_revision = rev;
                s.dirty = true;
            }
            if s.manual_due.is_some_and(|due| Instant::now() >= due) {
                submit_manual(s);
                s.dirty = true;
            }
            let due = s.clip_due.is_some_and(|due| Instant::now() >= due);
            if due {
                s.clip_due = None;
            }
            due
        });
        if clipboard_due {
            let text = clipboard_read(w, true);
            S.with(|a| {
                if let Some(s) = a.borrow_mut().as_mut() {
                    if text.is_none()
                        && s.clip_retries > 0
                        && s.clip_mode != ClipboardMode::Off
                        && !s.dnd
                    {
                        s.clip_retries -= 1;
                        s.clip_due = Some(Instant::now() + Duration::from_millis(120));
                    }
                    if !s.dnd {
                        if let Some(t) = text {
                            s.clip_retries = 0;
                            let lang = GetUserDefaultUILanguage() & 0x3ff;
                            let system = match lang {
                                0x09 => Some("en"),
                                0x19 => Some("ru"),
                                _ => None,
                            };
                            if let Some((source, target)) =
                                translator::clipboard_pair(&t, s.clip_mode, system)
                            {
                                let job = Job {
                                    kind: JobKind::Clipboard,
                                    id: s.worker.current(JobKind::Clipboard),
                                    source: source.into(),
                                    target: target.into(),
                                    text: t,
                                };
                                s.worker.submit(job);
                            }
                        }
                    }
                }
            });
        }
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                let result = s.worker.clipboard.lock().ok().and_then(|mut v| v.take());
                if let Some(r) = result {
                    if !s.dnd
                        && s.clip_mode != ClipboardMode::Off
                        && r.job.id == s.worker.current(JobKind::Clipboard)
                    {
                        let preview = r
                            .output
                            .replace(['\r', '\n'], " ")
                            .chars()
                            .take(200)
                            .collect::<String>();
                        s.clip_preview = Some(r);
                        let txt = format!("Перевод: {preview}");
                        s.alerts.retain(|v| !v.starts_with("Перевод: "));
                        if s.alert
                            .as_ref()
                            .is_some_and(|(v, _)| v.starts_with("Перевод: "))
                        {
                            let until = Instant::now() + alert_duration(&txt);
                            s.alert = Some((txt, until));
                            s.dirty = true;
                        } else {
                            enqueue_alert(s, txt);
                        }
                    }
                }
            }
        });
    }
    unsafe fn copy_text(w: H, text: &str) {
        if text.is_empty() || OpenClipboard(w) == 0 {
            return;
        }
        let v = wide(text);
        let h = GlobalAlloc(2, v.len() * 2);
        if !h.is_null() {
            let q = GlobalLock(h) as *mut u16;
            if !q.is_null() {
                std::ptr::copy_nonoverlapping(v.as_ptr(), q, v.len());
                GlobalUnlock(h);
                if EmptyClipboard() == 0 || SetClipboardData(13, h).is_null() {
                    GlobalFree(h);
                }
            } else {
                GlobalFree(h);
            }
        }
        CloseClipboard();
        let seq = GetClipboardSequenceNumber();
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                s.clip_seq = seq;
                s.clip_due = None;
                s.worker.invalidate(JobKind::Clipboard);
            }
        });
    }
    unsafe fn discord(w: H) -> bool {
        if w.is_null() {
            return false;
        }
        let mut id = 0;
        GetWindowThreadProcessId(w, &mut id);
        let p = OpenProcess(0x1000, 0, id);
        if p.is_null() {
            return false;
        }
        let mut a = [0u16; 1024];
        let mut n = a.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, a.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 {
            return false;
        }
        let s = String::from_utf16_lossy(&a[..n as usize]);
        matches!(
            s.rsplit('\\')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "discord.exe" | "discordptb.exe" | "discordcanary.exe"
        )
    }
    unsafe extern "system" fn find_discord(w: H, p: isize) -> i32 {
        if IsWindowVisible(w) != 0 && discord(w) {
            *(p as *mut H) = w;
            return 0;
        }
        1
    }
    unsafe fn answer_discord() {
        let mut h = GetForegroundWindow();
        if !discord(h) {
            h = nil();
            EnumWindows(find_discord, &mut h as *mut H as isize);
            if !h.is_null() {
                if IsIconic(h) != 0 {
                    ShowWindow(h, 9);
                }
                SetForegroundWindow(h);
            }
        }
        if !discord(GetForegroundWindow()) {
            msg("Открой Discord и повтори. Команда Ctrl+Enter отправляется только активному окну Discord.","IsleCue");
            return;
        }
        keybd_event(0x11, 0, 0, 0);
        media(0x0D);
        keybd_event(0x11, 0, 2, 0);
    }
    fn fully_open(s: &State) -> bool {
        s.size == crate::dock::expanded_size(s.dock.vertical())
    }
    fn pointer_xy(s: &State, px: i32, py: i32) -> (i32, i32) {
        use crate::dock::{side_body_point, side_tab_row, SIDE_BODY_Y, SIDE_W};
        let x = (px as f32 / s.scale) as i32;
        let y = (py as f32 / s.scale) as i32;
        if !s.dock.vertical() || !s.exp || !fully_open(s) {
            return (x, y);
        }
        let start = (SIDE_BODY_Y as f32 * s.scale).round() as i32;
        if py >= start {
            return side_body_point(px, py, s.scale);
        }
        if let Some(row) = side_tab_row(x, y) {
            let (l, w) = nav_rect_order(&s.order, row);
            return (l + w / 2, 22);
        }
        if (15..46).contains(&y) {
            if (SIDE_W - 76..SIDE_W - 47).contains(&x) {
                return (480, 22);
            }
            if (SIDE_W - 46..SIDE_W - 14).contains(&x) {
                return (510, 22);
            }
        }
        (x, -100)
    }
    fn pointer_lp(s: &State, lp: isize) -> (i32, i32) {
        pointer_xy(s, lp as i16 as i32, (lp >> 16) as i16 as i32)
    }
    fn body_pointer_lp(s: &State, lp: isize) -> (i32, i32) {
        if s.dock.vertical() {
            crate::dock::side_body_point(lp as i16 as i32, (lp >> 16) as i16 as i32, s.scale)
        } else {
            pointer_lp(s, lp)
        }
    }
    fn grip_hit(s: &State, x: i32, y: i32) -> bool {
        s.exp
            && fully_open(s)
            && if s.dock.vertical() {
                crate::dock::side_grip(s.dock.edge, x, y)
            } else {
                crate::dock::grip(x, y)
            }
    }
    unsafe fn start_dock_drag(w: H, lp: isize) -> bool {
        let mut cursor = Pt::default();
        let mut window = R::default();
        if GetCursorPos(&mut cursor) == 0 || GetWindowRect(w, &mut window) == 0 {
            return false;
        }
        let started = S.with(|a| {
            let mut a = a.borrow_mut();
            let Some(s) = a.as_mut() else { return false };
            let x = (lp as i16 as f32 / s.scale) as i32;
            let y = ((lp >> 16) as i16 as f32 / s.scale) as i32;
            if !grip_hit(s, x, y) {
                return false;
            }
            s.drag = Some(DockDrag {
                start: cursor,
                grab: [cursor.x - window.l, cursor.y - window.t],
                position: [window.l, window.t],
                moved: false,
                pending: false,
            });
            s.dirty = true;
            true
        });
        if started {
            let prev = GetForegroundWindow();
            if prev != w {
                S.with(|a| {
                    if let Some(s) = a.borrow_mut().as_mut() {
                        s.previous_focus = prev;
                    }
                });
                SetForegroundWindow(w);
            }
            SetCapture(w);
        }
        started
    }
    unsafe fn move_dock_drag(w: H) -> bool {
        let mut cursor = Pt::default();
        let mut window = R::default();
        let valid = GetCursorPos(&mut cursor) != 0 && GetWindowRect(w, &mut window) != 0;
        let (active, position) = S.with(|a| {
            let mut a = a.borrow_mut();
            let Some(s) = a.as_mut() else {
                return (false, None);
            };
            let Some(d) = s.drag.as_mut() else {
                return (false, None);
            };
            d.pending = false;
            if !valid
                || (!d.moved
                    && (cursor.x - d.start.x)
                        .abs()
                        .max((cursor.y - d.start.y).abs())
                        < (4. * s.scale).max(2.) as i32)
            {
                return (true, None);
            }
            d.moved = true;
            let Some(m) = monitor(MonitorFromPoint(cursor, 2)) else {
                return (true, None);
            };
            let size = (window.r - window.l, window.b - window.t);
            let target = crate::dock::drag_position(
                m.work.a(),
                [cursor.x, cursor.y],
                d.grab,
                size,
                (5. * s.scale).round() as i32,
            );
            d.position = target;
            (true, (target != [window.l, window.t]).then_some(target))
        });
        if let Some([x, y]) = position {
            // The compositor keeps the existing bitmap. No layout re-render on each mouse movement.
            SetWindowPos(w, nil(), x, y, 0, 0, 0x0001 | 0x0004 | 0x0010 | 0x0200);
        }
        active
    }
    unsafe fn finish_dock_drag(w: H) -> bool {
        if !S.with(|a| a.borrow().as_ref().is_some_and(|s| s.drag.is_some())) {
            return false;
        }
        move_dock_drag(w);
        let mut cursor = Pt::default();
        let valid = GetCursorPos(&mut cursor) != 0;
        let mut window = R::default();
        let valid = valid && GetWindowRect(w, &mut window) != 0;
        let saved = S.with(|a| {
            let mut a = a.borrow_mut();
            let s = a.as_mut()?;
            let d = s.drag.take()?;
            s.dirty = true;
            if !d.moved || !valid {
                return None;
            }
            let h = MonitorFromPoint(cursor, 2);
            let m = monitor(h)?;
            let center = [
                m.rect.l + (m.rect.r - m.rect.l) / 2,
                m.rect.t + (m.rect.b - m.rect.t) / 2,
            ];
            let snap = ((m.work.r - m.work.l) / 6).min((110. * s.scale).round() as i32);
            let dock = crate::dock::Dock::dropped(
                m.work.a(),
                center,
                [cursor.x, cursor.y],
                window.a(),
                snap,
            );
            if s.dock.vertical() != dock.vertical() {
                let now = Instant::now();
                let full = crate::dock::expanded_size(dock.vertical());
                s.size = full;
                s.motion = Motion::new(full, now);
                s.animation_start = None;
                s.hover.dismissed = false;
                s.hover.reveal_until = Some(now + Duration::from_millis(450));
            }
            s.dock = dock;
            s.mon = m.work;
            s.refresh_hz = current_refresh(h);
            Some(dock)
        });
        ReleaseCapture();
        end_editor(w, true);
        if let Some(dock) = saved {
            dock.save();
        }
        true
    }
    fn left_corner(s: &State) -> bool {
        s.dock.edge == crate::dock::Edge::Right
    }
    fn resize_hit(s: &State, x: i32, y: i32) -> bool {
        s.exp && fully_open(s) && crate::layout_settings::grip_at(left_corner(s), s.size, x, y)
    }
    fn win_dpi(w: H) -> f32 {
        unsafe { (GetDpiForWindow(w).max(96) as f32 / 96.).min(4.) }
    }
    unsafe fn start_resize(w: H, lp: isize) -> bool {
        let mut cursor = Pt::default();
        if GetCursorPos(&mut cursor) == 0 {
            return false;
        }
        let started = S.with(|a| {
            let mut a = a.borrow_mut();
            let Some(s) = a.as_mut() else { return false };
            let x = (lp as i16 as f32 / s.scale) as i32;
            let y = ((lp >> 16) as i16 as f32 / s.scale) as i32;
            if !resize_hit(s, x, y) {
                return false;
            }
            let vector = if s.dock.vertical() {
                (
                    (if left_corner(s) { -1. } else { 1. }) * s.size.0 as f32,
                    s.size.1 as f32 / 2.,
                )
            } else {
                (s.size.0 as f32 / 2., s.size.1 as f32)
            };
            s.resize = Some(ResizeDrag {
                start: cursor,
                scale: s.scale,
                dpi: win_dpi(w),
                vector,
                pending: false,
            });
            s.dirty = true;
            true
        });
        if started {
            let prev = GetForegroundWindow();
            if prev != w {
                S.with(|a| {
                    if let Some(s) = a.borrow_mut().as_mut() {
                        s.previous_focus = prev;
                    }
                });
                SetForegroundWindow(w);
            }
            SetCapture(w);
        }
        started
    }
    unsafe fn move_resize() {
        let mut p = Pt::default();
        if GetCursorPos(&mut p) == 0 {
            return;
        }
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                let Some(d) = s.resize.as_mut() else { return };
                d.pending = false;
                let delta = (p.x - d.start.x, p.y - d.start.y);
                if delta.0 == 0 && delta.1 == 0 {
                    return;
                }
                let next = crate::layout_settings::drag_zoom(d.scale, delta, d.vector, d.dpi);
                if s.zoom != next {
                    s.zoom = next;
                    s.dirty = true;
                }
            }
        });
    }
    unsafe fn finish_resize(w: H) -> bool {
        if !S.with(|a| a.borrow().as_ref().is_some_and(|s| s.resize.is_some())) {
            return false;
        }
        move_resize();
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                s.resize = None;
                s.dirty = true;
                save_preferences(s);
            }
        });
        ReleaseCapture();
        end_editor(w, true);
        true
    }
    unsafe extern "system" fn proc(w: H, m: u32, wp: usize, lp: isize) -> isize {
        if m == crate::tray::CALLBACK || m >= 0xc000 {
            let (english, hidden) = S.with(|a| {
                a.try_borrow()
                    .ok()
                    .and_then(|a| a.as_ref().map(|s| (s.language == "en", s.manual_hide)))
                    .unwrap_or((false, false))
            });
            if let Some(action) = crate::tray::handle(w, m, wp, lp, english, hidden) {
                match action {
                    crate::tray::Action::Show => S.with(|a| {
                        if let Ok(mut a) = a.try_borrow_mut() {
                            if let Some(s) = a.as_mut() {
                                s.manual_hide = false;
                                s.hover.reveal(Instant::now());
                                s.dirty = true;
                            }
                        }
                    }),
                    crate::tray::Action::Hide => S.with(|a| {
                        if let Ok(mut a) = a.try_borrow_mut() {
                            if let Some(s) = a.as_mut() {
                                s.manual_hide = true;
                                s.dirty = true;
                            }
                        }
                    }),
                    crate::tray::Action::Exit => {
                        DestroyWindow(w);
                    }
                    crate::tray::Action::None => {}
                }
                return 0;
            }
        }
        match m {
            0x000F => {
                let mut p: Paint = zeroed();
                BeginPaint(w, &mut p);
                EndPaint(w, &p);
                0
            }
            0x0014 => 1,
            0x0021 => {
                let mut p = Pt::default();
                let mut q = R::default();
                if GetCursorPos(&mut p) != 0 && GetWindowRect(w, &mut q) != 0 {
                    let focus = S.with(|a| {
                        let Ok(mut a) = a.try_borrow_mut() else {
                            return false;
                        };
                        let Some(s) = a.as_mut() else { return false };
                        let (rx, ry) = (
                            ((p.x - q.l) as f32 / s.scale) as i32,
                            ((p.y - q.t) as f32 / s.scale) as i32,
                        );
                        let grip = grip_hit(s, rx, ry) || resize_hit(s, rx, ry);
                        let (x, y) = pointer_xy(s, p.x - q.l, p.y - q.t);
                        if fully_open(s)
                            && s.exp
                            && (grip
                                || input_hit(s, x, y).is_some()
                                || (s.tab == 1
                                    && (25..259).contains(&x)
                                    && (101..195).contains(&y)))
                        {
                            let prev = GetForegroundWindow();
                            if prev != w {
                                s.previous_focus = prev;
                            }
                            true
                        } else {
                            false
                        }
                    });
                    if focus {
                        return 1;
                    }
                }
                3
            }
            0x0020 => {
                if lp as u16 == 1 {
                    let mut p = Pt::default();
                    let mut q = R::default();
                    if GetCursorPos(&mut p) != 0 && GetWindowRect(w, &mut q) != 0 {
                        let cursor = S.with(|a| {
                            a.try_borrow()
                                .ok()
                                .and_then(|a| {
                                    a.as_ref().map(|s| {
                                        let x = ((p.x - q.l) as f32 / s.scale) as i32;
                                        let y = ((p.y - q.t) as f32 / s.scale) as i32;
                                        if s.resize.is_some() || resize_hit(s, x, y) {
                                            if left_corner(s) {
                                                32643usize
                                            } else {
                                                32642usize
                                            }
                                        } else if s.drag.is_some() || grip_hit(s, x, y) {
                                            32646usize
                                        } else {
                                            0
                                        }
                                    })
                                })
                                .unwrap_or(0)
                        });
                        if cursor != 0 {
                            SetCursor(LoadCursorW(nil(), cursor as *const u16));
                            return 1;
                        }
                    }
                }
                DefWindowProcW(w, m, wp, lp)
            }
            0x02E0 | 0x007e => {
                mark_dirty();
                0
            }
            0x031d => {
                let seq = GetClipboardSequenceNumber();
                S.with(|a| {
                    if let Ok(mut a) = a.try_borrow_mut() {
                        if let Some(s) = a.as_mut() {
                            if seq != s.clip_seq {
                                s.clip_seq = seq;
                                s.worker.invalidate(JobKind::Clipboard);
                                if s.clip_mode != ClipboardMode::Off && !s.dnd {
                                    s.clip_retries = 2;
                                    s.clip_due = Some(Instant::now() + Duration::from_millis(120));
                                } else {
                                    s.clip_due = None;
                                }
                            }
                        }
                    }
                });
                0
            }
            0x0008 => {
                end_editor(w, false);
                0
            }
            0x0102 => {
                char_input(w, wp as u16);
                0
            }
            0x0100 => {
                let shift = GetKeyState(0x10) < 0;
                let handled = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    let Some(f) = s.editor else { return false };
                    if f == Field::TranslateText
                        && matches!(wp, 0x25 | 0x27 | 0x26 | 0x28 | 0x24 | 0x23 | 0x2e)
                    {
                        s.input_scroll = None;
                    }
                    let e = editor_mut(s, f);
                    let before = e.text.clone();
                    match wp {
                        0x25 => e.left_select(shift),
                        0x27 => e.right_select(shift),
                        0x26 => e.document_edge(false, shift),
                        0x28 => e.document_edge(true, shift),
                        0x24 => e.move_to(0, shift),
                        0x23 => e.move_to(e.text.len(), shift),
                        0x2e => e.delete(),
                        _ => return false,
                    }
                    if f == Field::TranslateText && before != e.text {
                        schedule_translation(s, false);
                    }
                    s.dirty = true;
                    true
                });
                if handled {
                    0
                } else {
                    DefWindowProcW(w, m, wp, lp)
                }
            }
            0x0201 => {
                if start_resize(w, lp) || start_dock_drag(w, lp) {
                    return 0;
                }
                let media_drag = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    if !s.exp || !fully_open(s) || s.tab != 0 {
                        return false;
                    }
                    let (x, y) = pointer_lp(s, lp);
                    if (282..324).contains(&y)
                        && (40..156).contains(&x)
                        && s.stats.lock().is_ok_and(|v| v.app_volume.is_some())
                    {
                        s.volume_drag = true;
                        set_app_volume(s, x);
                        return true;
                    }
                    if (241..273).contains(&y) && (74..=444).contains(&x) {
                        let entry = s.stats.lock().ok().and_then(|v| {
                            if v.seek {
                                crate::metrics::seek_at(x, 74, 370, v.duration)
                                    .map(|p| (v.source.clone(), v.title.clone(), p))
                            } else {
                                None
                            }
                        });
                        if entry.is_some() {
                            s.seek_drag = entry;
                            s.dirty = true;
                            return true;
                        }
                    }
                    false
                });
                if media_drag {
                    SetCapture(w);
                    return 0;
                }
                let slider = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    let (x, y) = pointer_lp(s, lp);
                    if slider_hit(s, x, y) {
                        s.opacity_drag = true;
                        slide(s, x);
                        true
                    } else {
                        false
                    }
                });
                if slider {
                    SetCapture(w);
                    return 0;
                }
                let text_scroll = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    if s.tab != 5 || !s.exp || !fully_open(s) {
                        return false;
                    }
                    let (x, y) = pointer_lp(s, lp);
                    if !(494..515).contains(&x) {
                        return false;
                    }
                    let output = if (141..205).contains(&y) {
                        false
                    } else if (212..277).contains(&y) {
                        true
                    } else {
                        return false;
                    };
                    let (total, rows, _, _, _) = translation_view(s, output);
                    if total <= rows {
                        return false;
                    }
                    s.translation_scroll_drag = Some(output);
                    drag_translation_scroll(s, output, y);
                    true
                });
                if text_scroll {
                    SetCapture(w);
                    return 0;
                }
                let input = S.with(|a| {
                    let a = a.borrow();
                    let s = a.as_ref()?;
                    let (x, y) = pointer_lp(s, lp);
                    if !fully_open(s) || !s.exp {
                        return None;
                    }
                    let f = input_hit(s, x, y)?;
                    Some((f, input_index(s, f, x, y)))
                });
                if let Some((f, pos)) = input {
                    begin_editor(w, f);
                    S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            if s.editor == Some(f) {
                                editor_mut(s, f).move_to(pos, GetKeyState(0x10) < 0);
                                s.text_drag = Some(f);
                                s.dirty = true;
                            }
                        }
                    });
                    return 0;
                }
                S.with(|a| {
                    if let Some(s) = a.borrow_mut().as_mut() {
                        s.wheel_drag = None;
                        if s.tab == 1 && s.wheel.is_some() && s.exp && fully_open(s) {
                            let (x, y) = pointer_lp(s, lp);
                            if let Some(col) = wheel_column(x, y) {
                                s.wheel_drag = Some((col, y, false));
                            }
                        }
                    }
                });
                0
            }
            0x0200 => {
                if wp & 1 != 0 {
                    if S.with(|a| {
                        let mut a = a.borrow_mut();
                        if let Some(s) = a.as_mut() {
                            if let Some(d) = s.resize.as_mut() {
                                d.pending = true;
                                return true;
                            }
                            if let Some(d) = s.drag.as_mut() {
                                d.pending = true;
                                return true;
                            }
                        }
                        false
                    }) {
                        return 0;
                    }
                    S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            if s.volume_drag {
                                set_app_volume(s, body_pointer_lp(s, lp).0);
                                return;
                            }
                            let (bx, by) = body_pointer_lp(s, lp);
                            if let Some(output) = s.translation_scroll_drag {
                                drag_translation_scroll(s, output, by);
                                return;
                            }
                            if let Some((_, _, pos)) = s.seek_drag.as_mut() {
                                let x = bx;
                                let duration = s.stats.lock().map(|v| v.duration).unwrap_or(0);
                                if let Some(p) =
                                    crate::metrics::seek_at(x.clamp(74, 444), 74, 370, duration)
                                {
                                    *pos = p;
                                    s.dirty = true;
                                }
                                return;
                            }
                            if s.opacity_drag {
                                slide(s, body_pointer_lp(s, lp).0);
                                return;
                            }
                            if let Some(f) = s.text_drag {
                                let pos = input_index(s, f, bx, by);
                                editor_mut(s, f).move_to(pos, true);
                                s.dirty = true;
                                return;
                            }
                            if let Some((col, last, moved)) = s.wheel_drag {
                                let y = by;
                                let delta = (last - y) / 18;
                                if delta != 0 {
                                    wheel_step(s, col, delta);
                                    s.wheel_drag = Some((col, last - delta * 18, true));
                                } else {
                                    s.wheel_drag = Some((col, last, moved));
                                }
                            }
                        }
                    });
                }
                0
            }
            0x020a => {
                let wheel = ((wp >> 16) as i16) as i32;
                let mut q = R::default();
                GetWindowRect(w, &mut q);
                S.with(|a| {
                    if let Some(s) = a.borrow_mut().as_mut() {
                        if s.tab == 1 && s.wheel.is_some() && s.exp && fully_open(s) {
                            let (x, y) = pointer_xy(
                                s,
                                lp as i16 as i32 - q.l,
                                (lp >> 16) as i16 as i32 - q.t,
                            );
                            if let Some(col) = wheel_column(x, y) {
                                let delta = wheel_detents(&mut s.wheel_delta[col], wheel);
                                wheel_step(s, col, delta);
                            }
                        } else if s.tab == 5 && s.exp && fully_open(s) {
                            let (x, y) = pointer_xy(
                                s,
                                lp as i16 as i32 - q.l,
                                (lp >> 16) as i16 as i32 - q.t,
                            );
                            if (25..515).contains(&x) {
                                let output = if (141..205).contains(&y) {
                                    Some(false)
                                } else if (212..277).contains(&y) {
                                    Some(true)
                                } else {
                                    None
                                };
                                if let Some(output) = output {
                                    let (total, rows, first, _, _) = translation_view(s, output);
                                    let steps = wheel_detents(
                                        &mut s.translation_wheel[usize::from(output)],
                                        wheel,
                                    );
                                    if steps != 0 {
                                        set_translation_scroll(
                                            s,
                                            output,
                                            crate::text_view::scroll(first, steps, total, rows),
                                        );
                                    }
                                }
                            }
                        } else if s.tab == 17 && s.exp {
                            if wheel < 0 {
                                s.device_scroll = (s.device_scroll + 1)
                                    .min(s.device_list.len().saturating_sub(4));
                            } else if wheel > 0 {
                                s.device_scroll = s.device_scroll.saturating_sub(1);
                            }
                            s.dirty = true;
                        } else if s.tab == 12 && s.exp {
                            if wheel < 0 {
                                s.game_scroll =
                                    (s.game_scroll + 1).min(s.custom_games.len().saturating_sub(3));
                            } else if wheel > 0 {
                                s.game_scroll = s.game_scroll.saturating_sub(1);
                            }
                            s.dirty = true;
                        } else if s.tab == 4 && s.exp {
                            let count = s
                                .stats
                                .lock()
                                .map(|a| charge_rows(&a, &s.device_names).len())
                                .unwrap_or(0);
                            if wheel < 0 {
                                s.charge_scroll =
                                    (s.charge_scroll + 1).min(count.saturating_sub(5));
                            } else if wheel > 0 {
                                s.charge_scroll = s.charge_scroll.saturating_sub(1);
                            }
                            s.dirty = true;
                        } else if s.tab == 10 && s.exp {
                            let count = s
                                .stats
                                .lock()
                                .map(|v| v.audio_candidates.len())
                                .unwrap_or(0);
                            if wheel < 0 {
                                s.audio_scroll = (s.audio_scroll + 1).min(count.saturating_sub(5));
                            } else if wheel > 0 {
                                s.audio_scroll = s.audio_scroll.saturating_sub(1);
                            }
                            s.dirty = true;
                        } else if s.tab == 3 && s.exp {
                            let delta = (wheel / 120).max(1) as usize;
                            if wheel > 0 {
                                s.notes_scroll =
                                    (s.notes_scroll + delta).min(s.notes.len().saturating_sub(4));
                            } else if wheel < 0 {
                                s.notes_scroll = s
                                    .notes_scroll
                                    .saturating_sub((-wheel / 120).max(1) as usize);
                            }
                            s.dirty = true;
                        }
                    }
                });
                0
            }
            0x0312 => {
                end_editor(w, true);
                match wp {
                    1 => S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            s.manual_hide = false;
                            s.hover.reveal(Instant::now());
                        }
                    }),
                    2 => S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            s.manual_hide = !s.manual_hide;
                        }
                    }),
                    3 => {
                        S.with(|a| {
                            if let Some(s) = a.borrow_mut().as_mut() {
                                s.hover.reveal(Instant::now());
                            }
                        });
                        paste_translation(w, true)
                    }
                    4 => S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            s.deadline = Some(Instant::now() + Duration::from_secs(1500));
                            s.paused = None;
                            s.timer_ready = false;
                            s.wheel = None;
                            s.tab = 1;
                            s.hover.reveal(Instant::now());
                            s.manual_hide = false;
                        }
                    }),
                    5 => {
                        DestroyWindow(w);
                        return 0;
                    }
                    _ => (),
                }
                mark_dirty();
                0
            }
            0x0215 => {
                S.with(|a| {
                    if let Ok(mut a) = a.try_borrow_mut() {
                        if let Some(s) = a.as_mut() {
                            if s.drag.take().is_some() {
                                s.dirty = true;
                            }
                            if s.resize.take().is_some() {
                                s.dirty = true;
                                save_preferences(s);
                            }
                            if s.volume_drag || s.seek_drag.is_some() {
                                if s.volume_drag {
                                    commit_app_volume(s);
                                }
                                s.volume_drag = false;
                                s.seek_drag = None;
                                s.dirty = true;
                            }
                            if s.translation_scroll_drag.take().is_some() {
                                s.dirty = true;
                            }
                            if s.opacity_drag {
                                s.opacity_drag = false;
                                save_transparency(s);
                                s.dirty = true;
                            }
                        }
                    }
                });
                0
            }
            0x0202 => {
                if finish_resize(w) || finish_dock_drag(w) {
                    return 0;
                }
                let media_drag = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    if s.volume_drag {
                        s.volume_drag = false;
                        set_app_volume(s, body_pointer_lp(s, lp).0);
                        commit_app_volume(s);
                        return true;
                    }
                    if let Some((source, title, pos)) = s.seek_drag.take() {
                        if let Ok(v) = s.stats.lock() {
                            if v.source == source && v.title == title && v.seek {
                                crate::media::send(crate::media::Action::Seek(pos), &v);
                            }
                        }
                        s.dirty = true;
                        return true;
                    }
                    false
                });
                if media_drag {
                    ReleaseCapture();
                    return 0;
                }
                let slider = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    if s.opacity_drag {
                        slide(s, body_pointer_lp(s, lp).0);
                        s.opacity_drag = false;
                        save_transparency(s);
                        true
                    } else {
                        false
                    }
                });
                if slider {
                    ReleaseCapture();
                    return 0;
                }
                let text_scroll = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    if let Some(output) = s.translation_scroll_drag.take() {
                        let y = body_pointer_lp(s, lp).1;
                        drag_translation_scroll(s, output, y);
                        true
                    } else {
                        false
                    }
                });
                if text_scroll {
                    ReleaseCapture();
                    return 0;
                }
                let dragging = S.with(|a| {
                    let mut a = a.borrow_mut();
                    let Some(s) = a.as_mut() else { return false };
                    s.text_drag.take().is_some()
                });
                if dragging {
                    mark_dirty();
                    return 0;
                }
                let mut action = 0;
                let mut focus = None;
                S.with(|a| {
                    let mut a = a.borrow_mut();
                    if let Some(s) = a.as_mut() {
                        let (x, y) = pointer_lp(s, lp);
                        if s.wheel_drag.take().is_some_and(|(_, _, moved)| moved) {
                            return;
                        }
                        if !fully_open(s) || !s.exp {
                            if s.alert
                                .as_ref()
                                .is_some_and(|(v, _)| v.starts_with("Перевод: "))
                            {
                                s.alert = None;
                                open_clip_result(s);
                                s.hover.reveal(Instant::now());
                            }
                            return;
                        }
                        if s.alert.is_some() && (325..350).contains(&y) {
                            let clip = s
                                .alert
                                .as_ref()
                                .is_some_and(|(v, _)| v.starts_with("Перевод: "));
                            s.alert = None;
                            if clip {
                                open_clip_result(s);
                            }
                            refresh_alerts(s);
                            return;
                        }
                        if let Some(f) = input_hit(s, x, y) {
                            if f == Field::Timer {
                                s.wheel = None;
                                s.wheel_motion = None;
                            }
                            focus = Some(f);
                            return;
                        }
                        if let Some(hit) = nav_hit_order(&s.order, x, y) {
                            s.input_status.clear();
                            s.wheel = None;
                            s.wheel_motion = None;
                            match hit {
                                0..=6 => s.tab = hit,
                                8 => s.hover.dismiss(),
                                9 => action = 1,
                                _ => (),
                            }
                            return;
                        }
                        if let Some(tab) = settings_hit(s.tab, x, y) {
                            if tab == 9 {
                                s.clip_mode = s.clip_mode.next();
                                s.clip_mode.save();
                                s.worker.invalidate(JobKind::Clipboard);
                                s.clip_due = None;
                            } else {
                                let old = s.tab;
                                s.input_status.clear();
                                if tab == 17 && old != 18 {
                                    s.device_back = old;
                                    s.device_scroll = 0;
                                    refresh_device_list(s);
                                }
                                if tab == 17 && old == 18 {
                                    s.device_edit = None;
                                    s.device_input.set("");
                                    refresh_device_list(s);
                                }
                                s.tab = if old == 17 && tab == 13 {
                                    s.device_back
                                } else {
                                    tab
                                };
                                if tab == 15 {
                                    crate::autostart::request(None);
                                }
                            }
                            return;
                        }
                        match s.tab {
                            0 => {
                                if (241..271).contains(&y) && (74..=444).contains(&x) {
                                    if let Ok(a) = s.stats.lock() {
                                        if a.seek {
                                            if let Some(target) =
                                                crate::metrics::seek_at(x, 74, 370, a.duration)
                                            {
                                                crate::media::send(
                                                    crate::media::Action::Seek(target),
                                                    &a,
                                                );
                                            }
                                        } else if !a.source.is_empty() {
                                            crate::media::send(crate::media::Action::Seek(0), &a);
                                        }
                                    }
                                } else if (278..325).contains(&y) {
                                    if (24..156).contains(&x) {
                                        s.tab = 10;
                                        s.audio_scroll = 0;
                                        s.input_status.clear();
                                        return;
                                    }
                                    if let Some((j, _)) =
                                        [(1, 188i32), (2, 270), (3, 352), (5, 493)]
                                            .iter()
                                            .find(|(_, cx)| (x - *cx).abs() <= 26)
                                    {
                                        match j {
                                            1 | 2 | 3 => {
                                                if let Ok(a) = s.stats.lock() {
                                                    let cmd = match j {
                                                        1 => crate::media::Action::Previous,
                                                        2 => crate::media::Action::Toggle,
                                                        _ => crate::media::Action::Next,
                                                    };
                                                    crate::media::send(cmd, &a);
                                                }
                                            }
                                            5 => s.tab = 6,
                                            _ => (),
                                        }
                                    }
                                }
                            }
                            1 => {
                                if s.wheel.is_some() {
                                    if let Some(col) = wheel_column(x, y) {
                                        if y < 139 {
                                            wheel_step(s, col, -1);
                                        } else if y >= 166 {
                                            wheel_step(s, col, 1);
                                        }
                                    } else if (204..236).contains(&y) && (25..139).contains(&x) {
                                        apply_wheel(s);
                                    } else if (204..236).contains(&y) && (145..259).contains(&x) {
                                        s.wheel = None;
                                        s.wheel_motion = None;
                                        s.input_status.clear();
                                    } else if (255..297).contains(&y) && (25..139).contains(&x) {
                                        if apply_wheel(s) {
                                            start_custom(s);
                                        }
                                    } else if (255..297).contains(&y) && (145..259).contains(&x) {
                                        reset_timer(s);
                                    }
                                } else if (101..195).contains(&y) && (25..259).contains(&x) {
                                    open_wheel(s);
                                } else if (207..249).contains(&y) && (25..139).contains(&x) {
                                    if s.deadline.is_some() {
                                        s.paused = Some(remain(s).max(1));
                                        s.deadline = None;
                                    } else if let Some(seconds) = s.paused.take() {
                                        s.deadline = Some(
                                            Instant::now() + Duration::from_secs(seconds as u64),
                                        );
                                        s.timer_ready = false;
                                    } else {
                                        start_custom(s);
                                    }
                                } else if (207..249).contains(&y) && (145..259).contains(&x) {
                                    reset_timer(s);
                                }
                                if (207..249).contains(&y) && (281..395).contains(&x) {
                                    if s.stopwatch.is_some() {
                                        s.stopwatch_elapsed = stopwatch(s);
                                        s.stopwatch = None;
                                    } else {
                                        s.stopwatch = Some(Instant::now());
                                        s.stopwatch_redraw = Instant::now();
                                    }
                                } else if (207..249).contains(&y) && (401..515).contains(&x) {
                                    s.stopwatch_elapsed = Duration::ZERO;
                                    s.stopwatch = None;
                                } else if (255..297).contains(&y) && (281..515).contains(&x) {
                                    s.dnd = !s.dnd;
                                    refresh_alerts(s);
                                }
                            }
                            3 => {
                                if (143..177).contains(&y) && (258..383).contains(&x) {
                                    action = 4;
                                } else if (143..177).contains(&y) && (391..515).contains(&x) {
                                    add_note(s);
                                } else if (184..320).contains(&y) && (25..515).contains(&x) {
                                    let j = ((y - 184) / 34) as usize;
                                    let first = note_first(s);
                                    if let Some(n) = s.notes.get_mut(first + j) {
                                        n.done = !n.done;
                                        if n.done {
                                            n.due = None;
                                        }
                                        save_notes(s);
                                    }
                                }
                            }
                            4 => {
                                if (287..326).contains(&y) && (25..264).contains(&x) {
                                    action = 5;
                                }
                            }
                            5 => {
                                if (98..132).contains(&y)
                                    && ((25..236).contains(&x)
                                        || (242..298).contains(&x)
                                        || (304..515).contains(&x))
                                {
                                    swap_languages(s);
                                } else if (283..321).contains(&y) {
                                    if (25..151).contains(&x) {
                                        action = 7;
                                    } else if (158..369).contains(&x) {
                                        action = 2;
                                    } else if (376..515).contains(&x) {
                                        action = 6;
                                    }
                                }
                            }
                            11 => {
                                if (101..304).contains(&y) {
                                    let i = ((y - 101) / 29) as usize;
                                    if i < 7 {
                                        if (397..447).contains(&x) && i > 0 {
                                            s.order.swap(i, i - 1);
                                        } else if (455..505).contains(&x) && i < 6 {
                                            s.order.swap(i, i + 1);
                                        }
                                        save_preferences(s);
                                        s.dirty = true;
                                    }
                                } else if (310..340).contains(&y) {
                                    s.order = crate::preferences::DEFAULT_ORDER;
                                    save_preferences(s);
                                    s.dirty = true;
                                }
                            }
                            17 => {
                                if (284..321).contains(&y) && (25..515).contains(&x) {
                                    s.input_status.clear();
                                    refresh_device_list(s);
                                } else if (25..515).contains(&x)
                                    && (112..276).contains(&y)
                                    && (y - 112) % 41 < 37
                                {
                                    let i =
                                        s.device_scroll.min(s.device_list.len().saturating_sub(4))
                                            + ((y - 112) / 41) as usize;
                                    if let Some(row) = s.device_list.get(i).cloned() {
                                        s.device_input.set(s.device_names.display(&row));
                                        s.device_input.select_everything();
                                        s.device_edit = Some(row);
                                        s.tab = 18;
                                        s.input_status.clear();
                                        focus = Some(Field::DeviceName);
                                    }
                                }
                            }
                            18 => {
                                if (233..273).contains(&y) {
                                    if (25..264).contains(&x) {
                                        save_device_name(s, false);
                                    } else if (276..515).contains(&x) {
                                        save_device_name(s, true);
                                    }
                                }
                            }
                            16 => {
                                if let Some(i) = crate::layout_settings::device_setting_hit(x, y) {
                                    s.compact_devices[i] = !s.compact_devices[i];
                                    s.compact_snapshot = None;
                                    s.dirty = true;
                                    save_preferences(s);
                                }
                            }
                            15 => {
                                if (181..216).contains(&y) {
                                    if (40..258).contains(&x) {
                                        crate::autostart::request(Some(true));
                                    } else if (280..500).contains(&x) {
                                        crate::autostart::request(Some(false));
                                    }
                                } else if (300..335).contains(&y) && (25..515).contains(&x) {
                                    crate::autostart::request(None);
                                }
                            }
                            13 => {
                                if (148..187).contains(&y) {
                                    let change = if (40..98).contains(&x) {
                                        Some(s.zoom as i32 - 5)
                                    } else if (226..284).contains(&x) {
                                        Some(s.zoom as i32 + 5)
                                    } else if (333..498).contains(&x) {
                                        Some(100)
                                    } else {
                                        None
                                    };
                                    if let Some(z) = change {
                                        s.zoom = crate::layout_settings::clamp_zoom(z);
                                        s.dirty = true;
                                        save_preferences(s);
                                    }
                                }
                            }
                            14 => {
                                let choice = if (37..260).contains(&x) {
                                    Some(false)
                                } else if (280..503).contains(&x) {
                                    Some(true)
                                } else {
                                    None
                                };
                                if let Some(right) = choice {
                                    if (131..165).contains(&y) {
                                        s.language = if right { "en".into() } else { "ru".into() };
                                        crate::locale::set(&s.language);
                                    } else if (207..241).contains(&y) {
                                        s.clock12 = right;
                                        refresh_clock(s);
                                    } else if (283..317).contains(&y) {
                                        s.fahrenheit = right;
                                    }
                                    s.dirty = true;
                                    save_preferences(s);
                                }
                            }
                            12 => {
                                if (245..279).contains(&y) && (383..515).contains(&x) {
                                    add_game(s);
                                } else if (137..230).contains(&y) && (448..505).contains(&x) {
                                    let first =
                                        s.game_scroll.min(s.custom_games.len().saturating_sub(3));
                                    let i = first + ((y - 137) / 31) as usize;
                                    if i < s.custom_games.len() {
                                        s.custom_games.remove(i);
                                        save_preferences(s);
                                        s.dirty = true;
                                    }
                                }
                            }
                            8 => {
                                if (282..326).contains(&y) {
                                    if x < 260 {
                                        crate::notifications::request(&s.stats);
                                    } else {
                                        action = 3;
                                    }
                                }
                            }
                            10 => {
                                if (25..116).contains(&x) && (57..94).contains(&y) {
                                    s.tab = 0;
                                } else if (25..515).contains(&x) && (123..283).contains(&y) {
                                    let entry = s.stats.lock().ok().and_then(|v| {
                                        let first = s
                                            .audio_scroll
                                            .min(v.audio_candidates.len().saturating_sub(5));
                                        v.audio_candidates
                                            .get(first + ((y - 123) / 32) as usize)
                                            .map(|c| (v.source.clone(), c.exe.clone()))
                                    });
                                    if let Some((source, exe)) = entry {
                                        crate::audio::bind(&source, Some(&exe));
                                        if let Ok(mut v) = s.stats.lock() {
                                            v.app_volume = None;
                                        }
                                        s.input_status = format!("Привязано: {exe}");
                                        s.tab = 0;
                                        s.dirty = true;
                                    }
                                } else if (286..320).contains(&y) {
                                    if (25..225).contains(&x) {
                                        let source = s
                                            .stats
                                            .lock()
                                            .map(|v| v.source.clone())
                                            .unwrap_or_default();
                                        crate::audio::bind(&source, None);
                                        s.input_status = "Автовыбор включён".into();
                                        s.dirty = true;
                                    } else if (236..515).contains(&x) {
                                        write_media_diagnostics(s);
                                    }
                                }
                            }
                            _ => (),
                        }
                    }
                });
                if let Some(f) = focus {
                    begin_editor(w, f);
                    return 0;
                }
                let keep_wheel = S.with(|a| {
                    a.borrow()
                        .as_ref()
                        .is_some_and(|s| s.tab == 1 && s.wheel.is_some())
                });
                if keep_wheel {
                    let prev = GetForegroundWindow();
                    S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            if prev != w {
                                s.previous_focus = prev;
                            }
                            s.editor = None;
                        }
                    });
                    SetForegroundWindow(w);
                    SetFocus(w);
                } else {
                    end_editor(w, true);
                }
                match action {
                    1 => {
                        DestroyWindow(w);
                        return 0;
                    }
                    2 => S.with(|a| {
                        if let Some(s) = a.borrow_mut().as_mut() {
                            s.translate_input.set("");
                            schedule_translation(s, false);
                        }
                    }),
                    3 => answer_discord(),
                    4 => {
                        if let Some(t) = clipboard(w) {
                            S.with(|a| {
                                if let Some(s) = a.borrow_mut().as_mut() {
                                    s.note_input.set(&personal::clean_text(&t));
                                    s.input_status.clear();
                                }
                            });
                        }
                    }
                    5 => {
                        ShellExecuteW(
                            nil(),
                            wide("open").as_ptr(),
                            wide("ms-settings:bluetooth").as_ptr(),
                            null(),
                            null(),
                            1,
                        );
                    }
                    6 => {
                        let t = S
                            .with(|a| {
                                a.borrow()
                                    .as_ref()
                                    .and_then(|s| s.trans.lock().ok().map(|q| q.output.clone()))
                            })
                            .unwrap_or_default();
                        copy_text(w, &t);
                    }
                    7 => paste_translation(w, false),
                    _ => (),
                }
                mark_dirty();
                0
            }
            0x0002 => {
                crate::tray::shutdown();
                S.with(|a| {
                    if let Ok(mut a) = a.try_borrow_mut() {
                        if let Some(s) = a.as_mut() {
                            if s.volume_drag {
                                commit_app_volume(s);
                            }
                            save_preferences(s);
                        }
                    }
                });
                RemoveClipboardFormatListener(w);
                for id in 1..=5 {
                    UnregisterHotKey(w, id);
                }
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(w, m, wp, lp),
        }
    }
    pub unsafe fn run() {
        let _ = windows::Win32::System::WinRT::RoInitialize(
            windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED,
        );
        let guard = CreateMutexW(nil(), 0, wide("Local\\RustIslandPreview").as_ptr());
        if guard.is_null() {
            return;
        }
        if GetLastError() == 183 {
            CloseHandle(guard);
            return;
        }
        if SetProcessDpiAwarenessContext(-4) == 0 {
            SetProcessDPIAware();
        }
        let mut gdi_token = 0usize;
        let startup = GpStartup {
            version: 1,
            debug: nil(),
            background: 0,
            external: 0,
        };
        if GdiplusStartup(&mut gdi_token, &startup, nil()) != 0 {
            CloseHandle(guard);
            return;
        }
        let inst = GetModuleHandleW(null());
        let name = wide("IsleCuePreviewWnd");
        let c = C {
            style: 0,
            proc: Some(proc),
            extra: 0,
            extra_win: 0,
            inst,
            icon: crate::tray::window_icon(inst),
            cursor: LoadCursorW(nil(), 32512usize as *const u16),
            bg: nil(),
            menu: null(),
            name: name.as_ptr(),
        };
        if RegisterClassW(&c) == 0 {
            return;
        }
        let dock = crate::dock::Dock::load();
        let mon = monitor(dock_monitor(dock))
            .map(|m| m.work)
            .unwrap_or(r(0, 0, 1920, 1080));
        let prefs = crate::preferences::load_ui();
        let initial = if dock.vertical() {
            (
                crate::dock::COMPACT_THICKNESS,
                crate::dock::compact_side(false, false, false, false, false).1
                    - crate::layout_settings::side_device_reduction(prefs.compact_devices),
            )
        } else {
            (
                crate::personal::IDLE_WIDTH
                    + crate::layout_settings::device_width(prefs.compact_devices),
                crate::dock::COMPACT_THICKNESS,
            )
        };
        let [x, y] = dock.position(mon.a(), initial, 5);
        let w = CreateWindowExW(
            0x08000000 | 0x00000080 | 0x00000008 | 0x00080000,
            name.as_ptr(),
            wide("IsleCue 0.1.1").as_ptr(),
            0x80000000,
            x,
            y,
            initial.0,
            initial.1,
            nil(),
            nil(),
            inst,
            nil(),
        );
        if w.is_null() {
            return;
        }
        let scale = (GetDpiForWindow(w).max(96) as f32 / 96.0).min(4.0);
        let config = crate::native::Config::load();
        let show_in_games = config.show_in_games;
        let game_config = config.game.clone();
        let dir = config.dir.clone();
        let stats = crate::native::start(config);
        let fps_monitor = crate::fps::Monitor::new(dir, stats.clone());
        let worker = Worker::new();
        let mut timer_input = Editor::default();
        timer_input.set(&prefs.timer);
        crate::locale::set(&prefs.language);
        let mut s = State {
            device_names: DeviceNames::load(),
            device_list: vec![],
            device_scroll: 0,
            device_edit: None,
            device_input: Editor::default(),
            device_back: 13,
            compact_devices: prefs.compact_devices,
            compact_snapshot: None,
            zoom: prefs.zoom,
            clock12: prefs.clock12,
            fahrenheit: prefs.fahrenheit,
            clock_period: None,
            resize: None,
            dock,
            drag: None,
            order: prefs.order,
            language: prefs.language.clone(),
            custom_games: prefs.games.clone(),
            game_config,
            game_hwnd: nil(),
            game_pid: 0,
            active_game: String::new(),
            game_checked: Instant::now(),
            game_input: Editor::default(),
            game_scroll: 0,
            fps_monitor,
            saved_preferences: prefs.clone(),
            prefs_last: Instant::now(),
            size: initial,
            motion: Motion::new(initial, Instant::now()),
            refresh_hz: 0,
            animation_start: None,
            animation_frames: 0,
            last_present_rate: None,
            dirty: true,
            exp: false,
            visible: true,
            last: Instant::now(),
            old: None,
            cpu: None,
            ram_used: None,
            battery: None,
            clock: String::new(),
            day: String::new(),
            phase: crate::metrics::DayPhase::default(),
            music_revision: 0,
            wave: [0.; 5],
            marquee_title: String::new(),
            marquee_phase: 0.,
            volume_drag: false,
            audio_scroll: 0,
            charge_scroll: 0,
            seek_drag: None,
            visual_phase: 0.,
            visual_last: Instant::now(),
            scale,
            mon,
            stats,
            show_in_games,
            tab: prefs.tab,
            hover: Hover::default(),
            manual_hide: false,
            in_game: false,
            deadline: None,
            paused: None,
            stopwatch: None,
            stopwatch_elapsed: Duration::ZERO,
            stopwatch_redraw: Instant::now(),
            last_timer_value: 0,
            timer_ready: duration(&prefs.timer).is_some(),
            wheel: None,
            wheel_drag: None,
            wheel_motion: None,
            wheel_rolling: false,
            wheel_delta: [0; 3],
            dnd: prefs.dnd,
            notes: load_notes(),
            notes_scroll: 0,
            timer_input,
            note_input: Editor::default(),
            delay_input: Editor::default(),
            editor: None,
            text_drag: None,
            transparency: load_transparency(),
            opacity_drag: false,
            previous_focus: nil(),
            pending_high: None,
            input_status: String::new(),
            alerts: std::collections::VecDeque::new(),
            alert: None,
            trans: worker.result.clone(),
            worker,
            trans_revision: 0,
            manual_due: None,
            clip_mode: ClipboardMode::load(),
            clip_due: None,
            clip_retries: 0,
            clip_seq: GetClipboardSequenceNumber(),
            clip_preview: None,
            translate_input: Editor::default(),
            source_lang: prefs.source.clone(),
            target_lang: if prefs.source == "ru" {
                "en".into()
            } else {
                "ru".into()
            },
            output_scroll: 0,
            input_scroll: None,
            translation_wheel: [0; 2],
            translation_scroll_drag: None,
            hotkeys: 0,
        };
        for (i, k) in [b'I', b'H', b'L', b'T', b'Q'].iter().enumerate() {
            if RegisterHotKey(w, (i + 1) as i32, 0x4003, *k as u32) != 0 {
                s.hotkeys += 1;
            }
        }
        update(&mut s);
        S.with(|a| *a.borrow_mut() = Some(s));
        AddClipboardFormatListener(w);
        crate::tray::init(w, inst);
        tick(w);
        ShowWindow(w, 4);
        let timer = CreateWaitableTimerExW(nil(), null(), 2, 0x001f0003);
        let mut next = Instant::now();
        let mut precise = false;
        let mut m: M = zeroed();
        'main: loop {
            while PeekMessageW(&mut m, nil(), 0, 0, 1) != 0 {
                if m.msg == 0x0012 {
                    break 'main;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
                if matches!(
                    m.msg,
                    0x0201 | 0x0202 | 0x020a | 0x0312 | 0x031d | 0x0100 | 0x0102 | 0x007e | 0x02e0
                ) || m.msg == crate::tray::CALLBACK
                    || m.msg == 0x0200
                        && S.with(|a| {
                            a.borrow()
                                .as_ref()
                                .is_some_and(|s| !s.exp && !s.hover.dismissed && !s.manual_hide)
                        })
                {
                    next = Instant::now();
                }
            }
            let now = Instant::now();
            if now >= next {
                crate::tray::retry_if_needed();
                let wait = tick(w);
                precise = crate::performance::precise_wait(wait);
                next = now + Duration::from_micros(wait);
            }
            let remaining = next.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                continue;
            }
            let due = -(remaining.as_nanos().div_ceil(100).min(i64::MAX as u128) as i64).max(1);
            if precise && !timer.is_null() && SetWaitableTimer(timer, &due, 0, nil(), nil(), 0) != 0
            {
                MsgWaitForMultipleObjectsEx(1, &timer, u32::MAX, 0x04ff, 4);
            } else {
                MsgWaitForMultipleObjectsEx(
                    0,
                    null(),
                    crate::performance::normal_wait_ms(
                        remaining.as_micros().min(u64::MAX as u128) as u64
                    ),
                    0x04ff,
                    4,
                );
            }
        }
        if !timer.is_null() {
            CloseHandle(timer);
        }
        S.with(|a| {
            if let Some(s) = a.borrow_mut().as_mut() {
                s.fps_monitor.stop();
            }
        });
        FRAMES.with(|c| *c.borrow_mut() = FrameCache::default());
        GdiplusShutdown(gdi_token);
        CloseHandle(guard);
    }
}
