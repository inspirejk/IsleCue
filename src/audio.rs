// Windows audio session mixer. No system-master-volume writes or recording.
use crate::native::Stats;
use std::{
    collections::HashMap,
    ffi::c_void,
    sync::{Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, PWSTR},
    Win32::{
        Media::Audio::{
            eMultimedia, eRender, AudioSessionStateActive, Endpoints::IAudioMeterInformation,
            IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
            ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
            COINIT_MULTITHREADED,
        },
    },
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub exe: String,
    pub name: String,
    pub active: bool,
}
struct Session {
    candidate: Candidate,
    identity: String,
    volume: ISimpleAudioVolume,
    meter: Option<IAudioMeterInformation>,
}
static METER_NEEDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static AUDIO_THREAD: OnceLock<std::thread::Thread> = OnceLock::new();
fn wake() {
    if let Some(t) = AUDIO_THREAD.get() {
        t.unpark();
    }
}
pub fn set_meter_needed(needed: bool) {
    use std::sync::atomic::Ordering;
    if METER_NEEDED.swap(needed, Ordering::AcqRel) != needed {
        wake();
    }
}
static REQUEST: OnceLock<Mutex<Option<(String, String, f32)>>> = OnceLock::new();
static BINDINGS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
fn request_cell() -> &'static Mutex<Option<(String, String, f32)>> {
    REQUEST.get_or_init(|| Mutex::new(None))
}
fn binding_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("audio-bindings.json")))
        .unwrap_or_else(|| "audio-bindings.json".into())
}
fn bindings() -> &'static Mutex<HashMap<String, String>> {
    BINDINGS.get_or_init(|| {
        Mutex::new(
            std::fs::read_to_string(binding_path())
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default(),
        )
    })
}
pub fn binding(source: &str) -> Option<String> {
    bindings().lock().ok()?.get(source).cloned()
}
pub fn bind(source: &str, exe: Option<&str>) {
    if source.is_empty() {
        return;
    }
    if let Ok(mut b) = bindings().lock() {
        if let Some(exe) = exe {
            b.insert(source.into(), exe.to_lowercase());
        } else {
            b.remove(source);
        }
        if let Ok(value) = serde_json::to_string_pretty(&*b) {
            let _ = std::fs::write(binding_path(), value);
        }
    }
    wake();
}
pub fn set_volume(source: &str, target: &str, volume: f32) {
    if !source.is_empty() && !target.is_empty() {
        if let Ok(mut v) = request_cell().lock() {
            *v = Some((source.into(), target.into(), volume.clamp(0., 1.)));
        }
    }
    wake();
}
static VOLUMES: OnceLock<Mutex<crate::preferences::VolumePrefs>> = OnceLock::new();
fn volume_path() -> std::path::PathBuf {
    crate::preferences::config_path("audio-volumes.json")
}
fn volumes() -> &'static Mutex<crate::preferences::VolumePrefs> {
    VOLUMES.get_or_init(|| {
        Mutex::new(
            std::fs::read_to_string(volume_path())
                .ok()
                .map(|s| crate::preferences::VolumePrefs::from_text(&s))
                .unwrap_or_default(),
        )
    })
}
fn saved_volume(source: &str, target: &str) -> Option<u8> {
    volumes().lock().ok()?.get(source, target)
}
pub fn remember_volume(source: &str, target: &str, value: u8) {
    if let Ok(mut v) = volumes().lock() {
        if v.set(source, target, value) {
            let _ = crate::preferences::replace_file(&volume_path(), &v.encode());
        }
    }
}

unsafe fn owned(p: PWSTR) -> String {
    if p.0.is_null() {
        return String::new();
    }
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as *const c_void));
    s
}
fn normalized(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn match_identity(source: &str, exe: &str, identity: &str) -> bool {
    if crate::metrics::media_process_matches(source, exe) {
        return true;
    }
    let label = crate::metrics::media_source_label(source);
    let id = normalized(identity);
    match label {
        "Яндекс Музыка" => id.contains("yandexmusic") || id.contains("яндексмузыка"),
        "Spotify" => id.contains("spotify"),
        "Telegram" => id.contains("telegramdesktop") || id.contains("telegramexe"),
        _ => false,
    }
}
unsafe fn device_sessions(d: &IMMDevice, out: &mut Vec<Session>, errors: &mut Vec<String>) {
    let m = match d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
        Ok(m) => m,
        Err(e) => {
            errors.push(format!("Activate: {:#x}", e.code().0));
            return;
        }
    };
    let list = match m.GetSessionEnumerator() {
        Ok(l) => l,
        Err(e) => {
            errors.push(format!("GetSessionEnumerator: {:#x}", e.code().0));
            return;
        }
    };
    for j in 0..list.GetCount().unwrap_or(0).min(128) {
        let Ok(s) = list.GetSession(j) else { continue };
        let Ok(c) = s.cast::<IAudioSessionControl2>() else {
            continue;
        };
        let pid = c.GetProcessId().unwrap_or(0);
        if pid == 0 {
            continue;
        }
        let id = c
            .GetSessionIdentifier()
            .map(|v| owned(v))
            .unwrap_or_default();
        let display = s.GetDisplayName().map(|v| owned(v)).unwrap_or_default();
        let exe = crate::desktop_media::process_name(pid)
            .or_else(|| {
                let p = id.split('|').next()?;
                let x = p.rsplit(['\\', '/']).next()?;
                let low = x.to_lowercase();
                let end = low.find(".exe")? + 4;
                x.get(..end).map(str::to_owned)
            })
            .unwrap_or_default();
        if exe.is_empty() {
            continue;
        }
        let name = if display.is_empty() || display.starts_with('@') {
            exe.clone()
        } else {
            display.chars().take(48).collect()
        };
        let active = s.GetState().ok() == Some(AudioSessionStateActive);
        let volume = match s.cast::<ISimpleAudioVolume>() {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!("Volume {exe}: {:#x}", e.code().0));
                continue;
            }
        };
        let identity = format!("{exe} {id} {display}");
        out.push(Session {
            candidate: Candidate {
                exe: exe.to_lowercase(),
                name,
                active,
            },
            identity,
            volume,
            meter: s.cast::<IAudioMeterInformation>().ok(),
        });
    }
}
unsafe fn discover() -> windows::core::Result<(Vec<Session>, Option<IAudioMeterInformation>, String)>
{
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let default = e.GetDefaultAudioEndpoint(eRender, eMultimedia).ok();
    let endpoint = default
        .as_ref()
        .and_then(|d| d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok());
    let mut sessions = Vec::new();
    let mut errors = Vec::new();
    if let Ok(devices) = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) {
        for i in 0..devices.GetCount().unwrap_or(0).min(16) {
            if let Ok(d) = devices.Item(i) {
                device_sessions(&d, &mut sessions, &mut errors);
            }
        }
    }
    if sessions.is_empty() {
        if let Some(d) = default.as_ref() {
            device_sessions(d, &mut sessions, &mut errors);
        }
    }
    Ok((sessions, endpoint, errors.join("; ")))
}
pub fn start(stats: Arc<Mutex<Stats>>) {
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let _ = AUDIO_THREAD.set(std::thread::current());
        let mut sessions: Vec<Session> = Vec::new();
        let mut endpoint = None;
        let mut last_source = String::new();
        let mut previous_binding = None;
        let mut refresh = Instant::now() - Duration::from_secs(20);
        let mut volume_check = Instant::now();
        let mut restored: Option<(String, String, usize)> = None;
        let mut pending_save: Option<(String, String, u8, Instant)> = None;
        loop {
            let (source, playing) = stats
                .lock()
                .map(|s| (s.source.clone(), s.playing))
                .unwrap_or_default();
            if source.is_empty() {
                if let Some((src, target, v, _)) = pending_save.take() {
                    remember_volume(&src, &target, v);
                }
                sessions.clear();
                endpoint = None;
                last_source.clear();
                restored = None;
                if let Ok(mut s) = stats.lock() {
                    s.audio_peak = 0.;
                    s.audio_candidates.clear();
                    s.audio_target.clear();
                    if s.app_volume.take().is_some() {
                        s.media_revision = s.media_revision.wrapping_add(1);
                    }
                }
                std::thread::park_timeout(crate::performance::audio_interval(false, false));
                continue;
            }
            let bound = binding(&source);
            let needs_refresh = source != last_source
                || bound != previous_binding
                || refresh.elapsed() > Duration::from_secs(2);
            if needs_refresh {
                let (all, ep, debug) = match discover() {
                    Ok(v) => v,
                    Err(e) => (vec![], None, format!("Audio discover: {:#x}", e.code().0)),
                };
                let mut candidates = Vec::<Candidate>::new();
                for session in &all {
                    let c = &session.candidate;
                    if let Some(old) = candidates.iter_mut().find(|x| x.exe == c.exe) {
                        old.active |= c.active;
                    } else {
                        candidates.push(c.clone());
                    }
                }
                candidates.sort_by_key(|c| (!c.active, c.name.to_lowercase()));
                candidates.truncate(40);
                sessions = all
                    .into_iter()
                    .filter(|s| {
                        if let Some(b) = &bound {
                            s.candidate.exe == *b
                        } else {
                            match_identity(&source, &s.candidate.exe, &s.identity)
                        }
                    })
                    .collect();
                let target = sessions
                    .first()
                    .map(|s| s.candidate.exe.clone())
                    .unwrap_or_default();
                let identity = (source.clone(), target.clone(), sessions.len());
                if restored.as_ref() != Some(&identity) {
                    if let Some((src, exe, v, _)) = pending_save.take() {
                        remember_volume(&src, &exe, v);
                    }
                    if let Some(v) = saved_volume(&source, &target) {
                        for session in &sessions {
                            let _ = session
                                .volume
                                .SetMasterVolume(f32::from(v) / 100., std::ptr::null());
                        }
                    }
                    restored = Some(identity);
                }
                endpoint = ep;
                last_source = source.clone();
                previous_binding = bound.clone();
                refresh = Instant::now();
                if let Ok(mut s) = stats.lock() {
                    if s.source == source {
                        if s.audio_candidates != candidates || s.audio_target != target {
                            s.audio_candidates = candidates;
                            s.audio_target = target;
                            s.app_volume = None;
                            s.media_revision = s.media_revision.wrapping_add(1);
                        }
                        s.audio_debug = debug;
                    }
                }
            }
            let requested = request_cell().lock().ok().and_then(|mut v| v.take());
            let changed = requested.is_some();
            if let Some((src, target, v)) = requested {
                if src == source && sessions.first().is_some_and(|s| s.candidate.exe == target) {
                    for session in &sessions {
                        let _ = session.volume.SetMasterVolume(v, std::ptr::null());
                    }
                }
            }
            let meter = playing && METER_NEEDED.load(std::sync::atomic::Ordering::Acquire);
            let peak = if meter {
                let mut iter = sessions
                    .iter()
                    .filter_map(|s| s.meter.as_ref().and_then(|m| m.GetPeakValue().ok()));
                if let Some(p) = iter.next() {
                    iter.fold(p, f32::max)
                } else {
                    endpoint
                        .as_ref()
                        .and_then(|m| m.GetPeakValue().ok())
                        .unwrap_or(0.)
                }
            } else {
                0.
            };
            let vol = if changed
                || needs_refresh
                || volume_check.elapsed() > Duration::from_millis(180)
            {
                volume_check = Instant::now();
                Some(
                    sessions
                        .iter()
                        .filter_map(|s| s.volume.GetMasterVolume().ok())
                        .reduce(f32::max),
                )
            } else {
                None
            };
            if let Some(Some(v)) = vol {
                if let Some(first) = sessions.first() {
                    let target = &first.candidate.exe;
                    let value = (v.clamp(0., 1.) * 100.).round() as u8;
                    if saved_volume(&source, target) != Some(value) {
                        if !pending_save.as_ref().is_some_and(|(src, exe, p, _)| {
                            src == &source && exe == target && *p == value
                        }) {
                            pending_save =
                                Some((source.clone(), target.clone(), value, Instant::now()));
                        }
                    } else if pending_save
                        .as_ref()
                        .is_some_and(|(src, exe, _, _)| src == &source && exe == target)
                    {
                        pending_save = None;
                    }
                }
            }
            if pending_save
                .as_ref()
                .is_some_and(|(_, _, _, t)| t.elapsed() >= Duration::from_millis(500))
            {
                if let Some((src, target, v, _)) = pending_save.take() {
                    remember_volume(&src, &target, v);
                }
            }
            if let Ok(mut s) = stats.lock() {
                if s.source == source {
                    s.audio_peak = peak.clamp(0., 1.);
                    if let Some(v) = vol {
                        if s.app_volume.map(|v| (v * 100.).round() as u8)
                            != v.map(|v| (v * 100.).round() as u8)
                        {
                            s.app_volume = v;
                            s.media_revision = s.media_revision.wrapping_add(1);
                        }
                    }
                }
            }
            std::thread::park_timeout(crate::performance::audio_interval(true, meter));
        }
        #[allow(unreachable_code)]
        CoUninitialize();
    });
}
