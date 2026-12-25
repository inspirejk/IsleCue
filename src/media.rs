// Native Windows SMTC integration. No third-party account access or media key injection.
use crate::native::Stats;
use std::{
    io::Cursor,
    sync::{
        mpsc::{channel, sync_channel, SyncSender},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    Media::Control::*,
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
#[derive(Clone, Copy)]
pub enum Action {
    Previous,
    Toggle,
    Next,
    Seek(u32),
}
struct Request {
    action: Action,
    source: String,
    title: String,
}
static COMMAND: OnceLock<SyncSender<Request>> = OnceLock::new();
pub fn send(action: Action, stats: &Stats) -> bool {
    if stats.source.is_empty() {
        return false;
    }
    COMMAND.get().is_some_and(|s| {
        s.try_send(Request {
            action,
            source: stats.source.clone(),
            title: stats.title.clone(),
        })
        .is_ok()
    })
}
fn thumbnail(m: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Option<Arc<Vec<u8>>> {
    let stream = m.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let len = stream.Size().ok()?;
    if len == 0 || len > 4_000_000 {
        return None;
    }
    let input = stream.GetInputStreamAt(0).ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = reader.LoadAsync(len as u32).ok()?.get().ok()?;
    if loaded as u64 != len {
        return None;
    }
    let mut bytes = vec![0; len as usize];
    reader.ReadBytes(&mut bytes).ok()?;
    decode_cover(bytes)
}
pub fn decode_cover(bytes: Vec<u8>) -> Option<Arc<Vec<u8>>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader
        .decode()
        .ok()?
        .resize_to_fill(512, 512, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let mut pixels = img.into_raw();
    for p in pixels.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 0;
    }
    Some(Arc::new(pixels))
}
type Session = GlobalSystemMediaTransportControlsSession;
type Properties = GlobalSystemMediaTransportControlsSessionMediaProperties;
fn source_id(s: &Session) -> String {
    s.SourceAppUserModelId()
        .map(|x| x.to_string_lossy())
        .unwrap_or_default()
}
fn select_session(
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) -> windows::core::Result<Option<(Session, Option<Properties>)>> {
    let current = manager.GetCurrentSession().ok();
    let list = manager.GetSessions()?;
    let mut candidates = Vec::new();
    for i in 0..list.Size()?.min(64) {
        if let Ok(s) = list.GetAt(i) {
            candidates.push(s);
        }
    }
    if let Some(c) = current.as_ref() {
        if !candidates.iter().any(|s| s == c) {
            candidates.push(c.clone());
        }
    }
    candidates.sort_by_key(|s| {
        let status = s
            .GetPlaybackInfo()
            .ok()
            .and_then(|i| i.PlaybackStatus().ok());
        let source = source_id(s);
        std::cmp::Reverse(crate::metrics::media_priority(
            status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing),
            status == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Paused),
            current.as_ref().is_some_and(|c| c == s),
            &source,
        ))
    });
    let mut fallback = None;
    for s in candidates {
        let p = s.TryGetMediaPropertiesAsync().and_then(|o| o.get()).ok();
        let has_title = p
            .as_ref()
            .and_then(|m| m.Title().ok())
            .is_some_and(|v| !v.is_empty());
        if has_title {
            return Ok(Some((s, p)));
        }
        if fallback.is_none() {
            fallback = Some((s, p));
        }
    }
    Ok(fallback)
}
pub fn start(stats: Arc<Mutex<Stats>>) {
    let (tx, rx) = sync_channel::<Request>(8);
    if COMMAND.set(tx).is_err() {
        return;
    }
    let (cover_tx, cover_rx) = sync_channel::<(String, Properties)>(1);
    let (done_tx, done_rx) = channel::<(String, Option<Arc<Vec<u8>>>)>();
    std::thread::spawn(move || {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        while let Ok(mut job) = cover_rx.recv() {
            for newer in cover_rx.try_iter() {
                job = newer;
            }
            let result = thumbnail(&job.1);
            if done_tx.send((job.0, result)).is_err() {
                break;
            }
        }
        unsafe {
            RoUninitialize();
        }
    });
    std::thread::spawn(move || {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        let mut manager = None;
        let mut estimate = crate::metrics::PlaybackEstimate::default();
        let mut last = String::new();
        let mut art = None;
        let mut artwork_check = Instant::now();
        let mut status = String::new();
        loop {
            if manager.is_none() {
                manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .and_then(|o| o.get())
                    .ok()
            }
            let session = match manager.as_ref().map(select_session) {
                Some(Ok(v)) => v,
                Some(Err(_)) => {
                    manager = None;
                    None
                }
                None => None,
            };
            if let Some((s, prop)) = session {
                let source = source_id(&s);
                let title = prop
                    .as_ref()
                    .and_then(|m| m.Title().ok())
                    .map(|x| x.to_string_lossy())
                    .unwrap_or_default();
                let artist = prop
                    .as_ref()
                    .and_then(|m| m.Artist().ok())
                    .map(|x| x.to_string_lossy())
                    .unwrap_or_default();
                let info = s.GetPlaybackInfo().ok();
                let controls = info.as_ref().and_then(|i| i.Controls().ok());
                let playing = info.as_ref().and_then(|i| i.PlaybackStatus().ok())
                    == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
                let key = format!("{source}\0{title}\0{artist}");
                let mut timeline_debug = "SMTC timeline unavailable".to_owned();
                let timeline = s
                    .GetTimelineProperties()
                    .ok()
                    .map(|t| {
                        let st = t.StartTime().map(|x| x.Duration).unwrap_or(0);
                        let end = t.EndTime().map(|x| x.Duration).unwrap_or(0);
                        let min = t.MinSeekTime().map(|x| x.Duration).unwrap_or(0);
                        let max = t.MaxSeekTime().map(|x| x.Duration).unwrap_or(0);
                        let p = t.Position().map(|x| x.Duration).unwrap_or(0);
                        let delta = if playing {
                            let stamp = t.LastUpdatedTime().map(|x| x.UniversalTime).unwrap_or(0);
                            let now = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap_or_default();
                            let ticks = now
                                .as_secs()
                                .saturating_add(11644473600)
                                .saturating_mul(10_000_000)
                                .saturating_add(u64::from(now.subsec_nanos() / 100))
                                as i64;
                            if stamp > 0 && ticks >= stamp && ticks - stamp < 12 * 3600 * 10_000_000
                            {
                                ticks - stamp
                            } else {
                                0
                            }
                        } else {
                            0
                        };
                        timeline_debug = format!(
                            "SMTC start={st}, end={end}, min={min}, max={max}, position={p}"
                        );
                        crate::metrics::media_timeline(st, end, min, max, p, delta)
                    })
                    .unwrap_or_default();
                let native_seek = timeline.target(0).is_some()
                    && controls
                        .as_ref()
                        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
                        .unwrap_or(false);
                let need = timeline.duration == 0 || !native_seek;
                let fallback = if need {
                    crate::desktop_media::snapshot(&source, &title)
                } else {
                    None
                };
                let duration = if timeline.duration > 0 {
                    timeline.duration
                } else {
                    fallback.as_ref().map(|f| f.duration).unwrap_or(0)
                };
                let actual = timeline
                    .position
                    .or_else(|| fallback.as_ref().map(|f| f.pos));
                let estimated = actual.is_none();
                let pos = estimate.update(&key, Instant::now(), playing, actual);
                let seek = native_seek || fallback.as_ref().is_some_and(|f| f.seek);
                if key != last {
                    status.clear();
                    art = None;
                    last = key.clone();
                    artwork_check = Instant::now() - Duration::from_secs(10);
                }
                for (k, cover) in done_rx.try_iter() {
                    if k == key && cover.is_some() {
                        art = cover;
                    }
                }
                if art.is_none() && artwork_check.elapsed() >= Duration::from_secs(2) {
                    if let Some(m) = prop.as_ref() {
                        if cover_tx.try_send((key.clone(), m.clone())).is_ok() {
                            artwork_check = Instant::now();
                        }
                    }
                }
                if let Ok(mut a) = stats.lock() {
                    let cover_changed = match (&a.cover, &art) {
                        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
                        (None, None) => false,
                        _ => true,
                    };
                    let changed = a.source != source
                        || a.title != title
                        || a.artist != artist
                        || a.pos != pos
                        || a.duration != duration
                        || a.playing != playing
                        || a.seek != seek
                        || a.position_estimated != estimated
                        || a.media_status != status
                        || cover_changed;
                    if a.source != source {
                        a.app_volume = None;
                    }
                    a.source = source.clone();
                    a.title = title.clone();
                    a.artist = artist;
                    a.timeline_debug = timeline_debug;
                    a.native_timeline_missing = need;
                    a.pos = pos;
                    a.position_estimated = estimated;
                    a.duration = duration;
                    a.playing = playing;
                    a.seek = seek;
                    a.cover = art.clone();
                    a.media_status = status.clone();
                    if changed {
                        a.media_revision = a.media_revision.wrapping_add(1);
                    }
                }
                // The channel wakes immediately on a click; no half-second polling penalty.
                if let Ok(r) = rx.recv_timeout(Duration::from_millis(220)) {
                    if r.source != source || matches!(r.action, Action::Seek(_)) && r.title != title
                    {
                        status = "Медиасессия изменилась".into();
                        continue;
                    }
                    if let Action::Seek(v) = r.action {
                        if !native_seek && seek {
                            if crate::desktop_media::seek(&source, &title, v) {
                                status.clear();
                            } else {
                                status = "Перемотка недоступна".into();
                            }
                            continue;
                        }
                    }
                    let result = match r.action {
                        Action::Previous => s.TrySkipPreviousAsync(),
                        Action::Toggle => s.TryTogglePlayPauseAsync(),
                        Action::Next => s.TrySkipNextAsync(),
                        Action::Seek(v) if seek => s.TryChangePlaybackPositionAsync(
                            timeline.target(v).unwrap_or(timeline.origin),
                        ),
                        Action::Seek(_) => {
                            status = "Плеер не передаёт данные для перемотки".into();
                            continue;
                        }
                    };
                    let success = result.and_then(|o| o.get()).unwrap_or(false);
                    status = if success {
                        String::new()
                    } else {
                        "Плеер отклонил команду".into()
                    };
                    if success {
                        if let Ok(mut a) = stats.lock() {
                            match r.action {
                                Action::Toggle => a.playing = !playing,
                                Action::Seek(v) => a.pos = v.min(duration),
                                _ => (),
                            }
                            a.media_revision = a.media_revision.wrapping_add(1);
                        }
                    }
                }
            } else {
                for _ in rx.try_iter().take(8) {}
                last.clear();
                estimate = crate::metrics::PlaybackEstimate::default();
                art = None;
                status.clear();
                if let Ok(mut a) = stats.lock() {
                    if !a.source.is_empty() || !a.title.is_empty() || a.playing || a.cover.is_some()
                    {
                        a.media_revision = a.media_revision.wrapping_add(1);
                    }
                    a.source.clear();
                    a.app_volume = None;
                    a.native_timeline_missing = false;
                    a.title.clear();
                    a.artist.clear();
                    a.pos = 0;
                    a.position_estimated = false;
                    a.duration = 0;
                    a.playing = false;
                    a.seek = false;
                    a.cover = None;
                    a.media_status = if manager.is_none() {
                        "Медиасервис Windows недоступен".into()
                    } else {
                        "Включи музыку в приложении или браузере".into()
                    };
                }
                let _ = rx.recv_timeout(Duration::from_millis(if manager.is_none() {
                    1500
                } else {
                    400
                }));
            }
        }
        #[allow(unreachable_code)]
        unsafe {
            RoUninitialize();
        }
    });
}
