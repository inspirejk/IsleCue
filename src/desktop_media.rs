// Limited accessibility fallback for already selected standalone music apps.
// Never reads browser tabs, Telegram messages, window text beyond identified progress controls.
use crate::native::Stats;
use std::{
    ffi::c_void,
    sync::{
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::VARIANT,
    Win32::{
        Foundation::HWND,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
        },
        UI::Accessibility::*,
    },
};
type H = *mut c_void;
#[link(name = "user32")]
extern "system" {
    fn EnumWindows(cb: unsafe extern "system" fn(H, isize) -> i32, p: isize) -> i32;
    fn IsWindowVisible(w: H) -> i32;
    fn GetWindowThreadProcessId(w: H, p: *mut u32) -> u32;
    fn GetWindowTextW(w: H, b: *mut u16, n: i32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> H;
    fn QueryFullProcessImageNameW(p: H, flags: u32, s: *mut u16, n: *mut u32) -> i32;
    fn CloseHandle(h: H) -> i32;
}
pub unsafe fn process_name(pid: u32) -> Option<String> {
    let h = OpenProcess(0x1000, 0, pid);
    if h.is_null() {
        return None;
    }
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
    CloseHandle(h);
    if ok == 0 {
        return None;
    }
    Some(
        String::from_utf16_lossy(&b[..n as usize])
            .rsplit('\\')
            .next()?
            .to_owned(),
    )
}
struct Target<'a> {
    source: &'a str,
    preferred: &'a str,
    windows: Vec<HWND>,
}
unsafe extern "system" fn enum_windows(w: H, p: isize) -> i32 {
    let a = &mut *(p as *mut Target);
    if IsWindowVisible(w) != 0 {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        if process_name(pid).is_some_and(|e| {
            if crate::metrics::media_process_matches(a.source, &e) {
                return true;
            }
            if !a.preferred.is_empty() && e.eq_ignore_ascii_case(a.preferred) {
                let mut title = [0u16; 256];
                let n = GetWindowTextW(w, title.as_mut_ptr(), 256).max(0) as usize;
                let t = String::from_utf16_lossy(&title[..n]).to_lowercase();
                return if crate::metrics::media_source_label(a.source) == "Spotify" {
                    t.contains("spotify")
                } else {
                    t.contains("яндекс музыка") || t.contains("yandex music")
                };
            }
            false
        }) {
            a.windows.push(HWND(w));
        }
    }
    if a.windows.len() >= 8 {
        0
    } else {
        1
    }
}
type Range = IUIAutomationRangeValuePattern;
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub source: String,
    pub title: String,
    pub pos: u32,
    pub duration: u32,
    pub seek: bool,
    seen: Instant,
}
struct Found {
    data: Snapshot,
    pattern: Range,
    min: f64,
    max: f64,
    offscreen: bool,
}
static SNAP: OnceLock<Mutex<Option<Snapshot>>> = OnceLock::new();
enum Request {
    Wake,
    Seek(String, String, u32),
}
static SEEK: OnceLock<SyncSender<Request>> = OnceLock::new();
static PLAYER_VISIBLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn set_player_visible(visible: bool) {
    use std::sync::atomic::Ordering;
    if PLAYER_VISIBLE.swap(visible, Ordering::AcqRel) != visible {
        if let Some(tx) = SEEK.get() {
            let _ = tx.try_send(Request::Wake);
        }
    }
}

fn snapshot_cell() -> &'static Mutex<Option<Snapshot>> {
    SNAP.get_or_init(|| Mutex::new(None))
}
pub fn snapshot(source: &str, title: &str) -> Option<Snapshot> {
    snapshot_cell()
        .lock()
        .ok()?
        .as_ref()
        .filter(|s| {
            s.source == source && s.title == title && s.seen.elapsed() < Duration::from_secs(4)
        })
        .cloned()
}
pub fn seek(source: &str, title: &str, pos: u32) -> bool {
    SEEK.get().is_some_and(|tx| {
        tx.try_send(Request::Seek(source.to_owned(), title.to_owned(), pos))
            .is_ok()
    })
}
unsafe fn query(
    u: &IUIAutomation,
    source: &str,
    title: &str,
    preferred: &str,
    debug: &mut String,
) -> Option<Found> {
    if !matches!(
        crate::metrics::media_source_label(source),
        "Яндекс Музыка" | "Spotify"
    ) {
        return None;
    }
    let mut target = Target {
        source,
        preferred,
        windows: Vec::new(),
    };
    EnumWindows(enum_windows, &mut target as *mut _ as isize);
    *debug = format!("UIA windows: {}", target.windows.len());
    let cond = u
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_SliderControlTypeId.0),
        )
        .ok()?;
    let text_cond = u
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TextControlTypeId.0),
        )
        .ok()?;
    let walker = u.ControlViewWalker().ok()?;
    let mut found = Vec::new();
    let mut count = 0;
    let mut ranges = 0;
    for hwnd in target.windows {
        let Ok(root) = u.ElementFromHandle(hwnd) else {
            continue;
        };
        let Ok(sliders) = root.FindAll(TreeScope_Descendants, &cond) else {
            continue;
        };
        for i in 0..sliders.Length().unwrap_or(0).min(32) {
            count += 1;
            let Ok(sl) = sliders.GetElement(i) else {
                continue;
            };
            let label = format!(
                "{} {} {}",
                String::from_utf16_lossy(sl.CurrentName().unwrap_or_default().as_wide()),
                String::from_utf16_lossy(sl.CurrentAutomationId().unwrap_or_default().as_wide()),
                String::from_utf16_lossy(sl.CurrentHelpText().unwrap_or_default().as_wide())
            );
            let known = crate::metrics::progress_control(&label);
            let l = label.to_lowercase();
            if ["громк", "volume", "звук", "sound"]
                .iter()
                .any(|v| l.contains(v))
            {
                continue;
            }
            let Ok(pattern) = sl.GetCurrentPatternAs::<Range>(UIA_RangeValuePatternId) else {
                continue;
            };
            ranges += 1;
            let (Ok(min), Ok(max), Ok(value)) = (
                pattern.CurrentMinimum(),
                pattern.CurrentMaximum(),
                pattern.CurrentValue(),
            ) else {
                continue;
            };
            let mut times = crate::metrics::time_tokens(&label);
            if let Ok(v) = sl.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                if let Ok(v) = v.CurrentValue() {
                    times.extend(crate::metrics::time_tokens(&String::from_utf16_lossy(
                        v.as_wide(),
                    )));
                }
            }
            let own_time = !times.is_empty();
            let mut node = sl.clone();
            for _ in 0..2 {
                let Ok(parent) = walker.GetParentElement(&node) else {
                    break;
                };
                if let Ok(texts) = parent.FindAll(TreeScope_Descendants, &text_cond) {
                    let n = texts.Length().unwrap_or(0);
                    if n <= 32 {
                        for j in 0..n {
                            if let Ok(e) = texts.GetElement(j) {
                                if let Ok(t) = e.CurrentName() {
                                    let v = String::from_utf16_lossy(t.as_wide());
                                    if v.len() <= 24 {
                                        times.extend(crate::metrics::time_tokens(&v));
                                    }
                                }
                            }
                        }
                    }
                }
                node = parent;
                if times.len() >= 2 {
                    break;
                }
            }
            if !known && (!own_time || times.len() < 2) {
                continue;
            }
            let interpreted = if known { label.as_str() } else { "progress" };
            let Some((pos, duration)) =
                crate::metrics::slider_timing(interpreted, min, max, value, &times)
            else {
                continue;
            };
            if !known && (max - min > 101. || times.len() < 2) {
                continue;
            }
            let seek = pattern
                .CurrentIsReadOnly()
                .map(|v| !v.as_bool())
                .unwrap_or(false);
            found.push(Found {
                data: Snapshot {
                    source: source.into(),
                    title: title.into(),
                    pos,
                    duration,
                    seek,
                    seen: Instant::now(),
                },
                pattern,
                min,
                max,
                offscreen: sl
                    .CurrentIsOffscreen()
                    .map(|v| v.as_bool())
                    .unwrap_or(false),
            });
        }
    }
    // Multiple plausible controls: avoid moving an ambiguous slider.
    *debug = format!(
        "{}, sliders: {count}, range patterns: {ranges}, usable: {}",
        debug,
        found.len()
    );
    if found.iter().any(|f| !f.offscreen) {
        found.retain(|f| !f.offscreen);
    }
    if found.len() == 1 {
        found.pop()
    } else {
        None
    }
}
pub fn start(stats: Arc<Mutex<Stats>>) {
    let (tx, rx) = sync_channel::<Request>(8);
    if SEEK.set(tx).is_err() {
        return;
    }
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let u: windows::core::Result<IUIAutomation> =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL);
        if let Ok(u) = u {
            loop {
                let (source, title, need, preferred) = stats
                    .lock()
                    .map(|s| {
                        (
                            s.source.clone(),
                            s.title.clone(),
                            s.native_timeline_missing,
                            s.audio_target.clone(),
                        )
                    })
                    .unwrap_or_default();
                let mut debug = String::new();
                let found = if need && !title.is_empty() {
                    query(&u, &source, &title, &preferred, &mut debug)
                } else {
                    None
                };
                if let Ok(mut s) = stats.lock() {
                    if s.source == source {
                        s.desktop_debug = debug;
                    }
                }
                if let Ok(mut cell) = snapshot_cell().lock() {
                    *cell = found.as_ref().map(|v| v.data.clone());
                }
                if let Ok(Request::Seek(src, track, pos)) =
                    rx.recv_timeout(crate::performance::fallback_interval(
                        need,
                        PLAYER_VISIBLE.load(std::sync::atomic::Ordering::Acquire),
                    ))
                {
                    let matches = stats
                        .lock()
                        .is_ok_and(|s| s.source == src && s.title == track);
                    if matches {
                        if let Some(f) = found.filter(|f| {
                            f.data.source == src && f.data.title == track && f.data.seek
                        }) {
                            let ratio =
                                f64::from(pos.min(f.data.duration)) / f64::from(f.data.duration);
                            let _ = f.pattern.SetValue(f.min + (f.max - f.min) * ratio);
                        }
                    }
                }
            }
        }
        CoUninitialize();
    });
}
