use crate::metrics::gpu_load;
use std::{
    ffi::c_void,
    os::windows::process::CommandExt,
    process::Command,
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
type H = *mut c_void;
#[repr(C)]
struct Fmt {
    status: u32,
    pad: u32,
    value: f64,
}
#[repr(C)]
struct Item {
    name: *const u16,
    val: Fmt,
}
#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, q: *mut H) -> u32;
    fn PdhAddEnglishCounterW(q: H, path: *const u16, data: usize, c: *mut H) -> u32;
    fn PdhCollectQueryData(q: H) -> u32;
    fn PdhGetFormattedCounterArrayW(
        c: H,
        fmt: u32,
        bytes: *mut u32,
        count: *mut u32,
        items: *mut Item,
    ) -> u32;
    fn PdhCloseQuery(q: H) -> u32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
struct Gpu(H, H, Vec<usize>);
impl Gpu {
    unsafe fn open() -> Option<Self> {
        let (mut q, mut c) = (null_mut(), null_mut());
        if PdhOpenQueryW(null(), 0, &mut q) != 0 {
            return None;
        }
        if PdhAddEnglishCounterW(
            q,
            wide(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
            0,
            &mut c,
        ) != 0
        {
            PdhCloseQuery(q);
            return None;
        }
        PdhCollectQueryData(q);
        Some(Gpu(q, c, Vec::new()))
    }
    unsafe fn sample(&mut self) -> Option<u32> {
        if PdhCollectQueryData(self.0) != 0 {
            return None;
        }
        let (mut b, mut n) = (0u32, 0u32);
        PdhGetFormattedCounterArrayW(self.1, 0x200, &mut b, &mut n, null_mut());
        if b == 0 || b > 8_000_000 {
            return None;
        }
        let buf = &mut self.2;
        buf.resize((b as usize + 7) / 8, 0);
        if PdhGetFormattedCounterArrayW(
            self.1,
            0x200,
            &mut b,
            &mut n,
            buf.as_mut_ptr() as *mut Item,
        ) != 0
        {
            return None;
        }
        if (n as usize) * std::mem::size_of::<Item>() > buf.len() * 8 {
            return None;
        }
        let rows = std::slice::from_raw_parts(buf.as_ptr() as *const Item, n as usize)
            .iter()
            .filter_map(|x| {
                if x.name.is_null() || x.val.status > 1 {
                    return None;
                }
                let start = buf.as_ptr() as usize;
                let p = x.name as usize;
                let end = start + buf.len() * 8;
                if p < start || p >= end {
                    return None;
                }
                let len = ((end - p) / 2).min(1024);
                let s = std::slice::from_raw_parts(x.name, len);
                let n = s.iter().position(|x| *x == 0)?;
                Some((String::from_utf16_lossy(&s[..n]), x.val.value))
            });
        gpu_load(rows)
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
#[derive(Clone, Default)]
pub struct Stats {
    pub gpu: Option<u32>,
    pub fps: Option<u32>,
    pub fps_pid: u32,
    pub fps_at: Option<Instant>,
    pub fps_status: &'static str,
    pub title: String,
    pub artist: String,
    pub source: String,
    pub cover: Option<Arc<Vec<u8>>>,
    pub seek: bool,
    pub media_status: String,
    pub notifications: Vec<(String, String)>,
    pub notify_status: String,
    pub pos: u32,
    pub position_estimated: bool,
    pub audio_peak: f32,
    pub app_volume: Option<f32>,
    pub audio_candidates: Vec<crate::audio::Candidate>,
    pub audio_target: String,
    pub audio_debug: String,
    pub desktop_debug: String,
    pub timeline_debug: String,
    pub native_timeline_missing: bool,
    pub media_revision: u64,
    pub duration: u32,
    pub playing: bool,
    pub airpods_connected: Vec<String>,
    pub airpods: Vec<(String, String, Option<u32>, bool)>,
    pub bluetooth: Vec<(String, String)>,
    pub peripherals: Vec<(String, String)>,
    pub named_peripherals: Vec<crate::device_names::DeviceReading>,
    pub bluetooth_named: Vec<crate::device_names::DeviceReading>,
    pub gamepads: Vec<crate::metrics::GamepadStatus>,
    pub connected_devices: Vec<crate::metrics::ConnectedDevice>,
    pub presence_known: bool,
    pub battery_poll_at: Option<Instant>,
    pub battery_status: String,
    pub weather: String,
    pub weather_kind: crate::metrics::WeatherKind,
    pub weather_day: bool,
    pub weather_c: Option<f64>,
    pub city: String,
}
#[derive(Clone)]
pub struct Config {
    pub game: String,
    pub show_in_games: bool,
    pub dir: std::path::PathBuf,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
    pub weather: bool,
    pub bridge: bool,
    pub vendors: bool,
    pub atk_name: String,
    pub lamzu_name: String,
}
impl Config {
    pub fn load() -> Self {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|x| x.to_path_buf()))
            .unwrap_or_default();
        let text = std::fs::read_to_string(dir.join("island.ini")).unwrap_or_default();
        let mut c = Self {
            game: String::new(),
            show_in_games: true,
            dir,
            city: "Санкт-Петербург".into(),
            lat: 59.9343,
            lon: 30.3351,
            weather: true,
            bridge: true,
            vendors: true,
            atk_name: "ATK A9 Air+".into(),
            lamzu_name: String::new(),
        };
        for l in text.lines() {
            if let Some((k, v)) = l.split_once('=') {
                let v = v.trim();
                match k.trim() {
                    "game" => {
                        if v.to_ascii_lowercase().ends_with(".exe")
                            && !v.contains(['\\', '/'])
                            && !v.starts_with('-')
                        {
                            c.game = v.to_owned()
                        }
                    }
                    "show_in_games" => c.show_in_games = v == "true",
                    "city" => c.city = v.chars().take(40).collect(),
                    "latitude" => {
                        if let Ok(n) = v.parse::<f64>() {
                            if n.abs() <= 90. {
                                c.lat = n
                            }
                        }
                    }
                    "longitude" => {
                        if let Ok(n) = v.parse::<f64>() {
                            if n.abs() <= 180. {
                                c.lon = n
                            }
                        }
                    }
                    "weather" => c.weather = v == "true",
                    "media_bluetooth" => c.bridge = v == "true",
                    "vendor_battery" => c.vendors = v == "true",
                    "atk_mouse_name" => c.atk_name = v.chars().take(60).collect(),
                    "lamzu_mouse_name" => c.lamzu_name = v.chars().take(60).collect(),
                    _ => (),
                }
            }
        }
        c
    }
}
pub fn start(c: Config) -> Arc<Mutex<Stats>> {
    let s = Arc::new(Mutex::new(Stats {
        city: c.city.clone(),
        ..Stats::default()
    }));
    crate::notifications::start(s.clone());
    if !c.vendors {
        crate::airpods::start(s.clone());
    }
    let data = s.clone();
    std::thread::spawn(move || {
        let mut gpu = unsafe { Gpu::open() };
        loop {
            let v = unsafe { gpu.as_mut().and_then(|g| g.sample()) };
            if let Ok(mut a) = data.lock() {
                a.gpu = v;
            }
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
    crate::media::start(s.clone());
    crate::audio::start(s.clone());
    crate::desktop_media::start(s.clone());
    if c.bridge {
        crate::bluetooth::start(s.clone(), c.vendors);
    }
    if c.weather {
        let d = s.clone();
        let lat = c.lat;
        let lon = c.lon;
        std::thread::spawn(move || loop {
            let url=format!("https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,weather_code,is_day");
            let v = crate::security::system_dir()
                .and_then(|dir| {
                    Command::new(dir.join("curl.exe"))
                        .args([
                            "--disable",
                            "--proto",
                            "=https",
                            "--silent",
                            "--fail",
                            "--max-time",
                            "12",
                            "--max-filesize",
                            "1048576",
                            &url,
                        ])
                        .creation_flags(0x08000000)
                        .output()
                        .ok()
                })
                .and_then(|o| {
                    if o.status.success() {
                        let j = String::from_utf8_lossy(&o.stdout);
                        crate::metrics::weather_read_raw(&j)
                    } else {
                        None
                    }
                });
            if let Ok(mut a) = d.lock() {
                if let Some((text, kind, day, c)) = v {
                    a.weather = text;
                    a.weather_kind = kind;
                    a.weather_day = day;
                    a.weather_c = Some(c);
                }
            }
            std::thread::sleep(Duration::from_secs(900));
        });
    }
    if c.vendors {
        crate::peripheral::start(s.clone(), c.atk_name.clone(), c.lamzu_name.clone());
    }
    s
}
