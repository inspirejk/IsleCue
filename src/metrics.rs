pub fn used_ram_gib(total: u64, available: u64) -> Option<f64> {
    if total == 0 {
        return None;
    }
    total
        .checked_sub(available)
        .map(|used| used as f64 / 1_073_741_824.)
}
#[cfg(test)]
#[test]
fn used_physical_memory_is_total_minus_available() {
    let gib = 1u64 << 30;
    assert_eq!(used_ram_gib(32 * gib, 21 * gib + gib / 2), Some(10.5));
    assert_eq!(used_ram_gib(0, 0), None);
    assert_eq!(used_ram_gib(gib, 2 * gib), None);
}
use std::collections::HashMap;
pub fn gpu_load(rows: impl IntoIterator<Item = (String, f64)>) -> Option<u32> {
    let mut sums: HashMap<String, f64> = HashMap::new();
    for (name, value) in rows {
        if !value.is_finite() || value < 0.0 {
            continue;
        }
        if let Some((_, key)) = name.split_once("_luid_") {
            *sums.entry(key.to_ascii_lowercase()).or_default() += value;
        }
    }
    sums.values()
        .copied()
        .reduce(f64::max)
        .map(|v| v.clamp(0., 100.).round() as u32)
}
pub(crate) fn csv(line: &str) -> Vec<String> {
    let mut q = false;
    let mut s = String::new();
    let mut out = Vec::new();
    let mut iter = line.chars().peekable();
    while let Some(c) = iter.next() {
        match c {
            '"' if q && iter.peek() == Some(&'"') => {
                s.push('"');
                iter.next();
            }
            '"' => q = !q,
            ',' if !q => {
                out.push(std::mem::take(&mut s));
            }
            _ => s.push(c),
        }
    }
    out.push(s);
    out
}
pub fn present_fps(text: &str, game: &str) -> Option<u32> {
    let mut header = None;
    let mut chains = HashMap::<(String, String), (usize, f64)>::new();
    for line in text.lines() {
        let f = csv(line);
        if let (Some(i), Some(j), Some(k), Some(m)) = (
            f.iter()
                .position(|x| x.trim_start_matches('\u{feff}') == "Application"),
            f.iter().position(|x| x == "ProcessID"),
            f.iter().position(|x| x == "SwapChainAddress"),
            f.iter()
                .position(|x| x.eq_ignore_ascii_case("MsBetweenPresents")),
        ) {
            header = Some((i, j, k, m));
            continue;
        }
        let Some((i, j, k, m)) = header else { continue };
        if f.len() <= i.max(j).max(k).max(m) || !f[i].eq_ignore_ascii_case(game) {
            continue;
        }
        if let Ok(v) = f[m].parse::<f64>() {
            if v.is_finite() && v > 0. && v <= 1000. {
                let a = chains.entry((f[j].clone(), f[k].clone())).or_default();
                a.0 += 1;
                a.1 += v;
            }
        }
    }
    let (n, sum) = chains.values().max_by_key(|(n, _)| *n).copied()?;
    if n < 3 {
        return None;
    }
    Some((n as f64 * 1000. / sum).round() as u32)
}
pub fn json_quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            x if x.is_control() => o.push_str(&format!("\\u{:04x}", x as u32)),
            _ => o.push(c),
        }
    }
    o.push('"');
    o
}
pub fn translated_text(json: &str) -> Option<String> {
    let (_, s) = json.split_once("\"translatedText\"")?;
    let s = s.split_once(':')?.1.trim_start().strip_prefix('"')?;
    let mut it = s.chars().peekable();
    let mut out = Vec::<u16>::new();
    while let Some(c) = it.next() {
        match c {
            '"' => return String::from_utf16(&out).ok(),
            '\\' => match it.next()? {
                'u' => {
                    let h: String = it.by_ref().take(4).collect();
                    if h.len() != 4 {
                        return None;
                    }
                    out.push(u16::from_str_radix(&h, 16).ok()?);
                }
                'n' => out.push(10),
                'r' => out.push(13),
                't' => out.push(9),
                'b' => out.push(8),
                'f' => out.push(12),
                x @ ('"' | '\\' | '/') => out.push(x as u16),
                _ => return None,
            },
            x => out.extend(x.encode_utf16(&mut [0; 2]).iter().copied()),
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gpu() {
        assert_eq!(
            gpu_load([
                ("pid_1_luid_a_phys_0_eng_1".into(), 20.),
                ("pid_2_luid_a_phys_0_eng_1".into(), 35.),
                ("pid_3_luid_a_phys_0_eng_2".into(), 80.)
            ]),
            Some(80)
        );
    }
    #[test]
    fn fps() {
        let t="Application,ProcessID,SwapChainAddress,MsBetweenPresents\nGame.exe,1,a,5\nGame.exe,1,a,5\nGame.exe,1,a,5\nOther.exe,2,z,1\nGame.exe,1,b,1";
        assert_eq!(present_fps(t, "game.exe"), Some(200));
        assert_eq!(present_fps(t, "missing.exe"), None);
    }
    #[test]
    fn json() {
        assert_eq!(json_quote("a\n\""), "\"a\\n\\\"\"");
        assert_eq!(
            translated_text(r#"{"translatedText":"Привет \ud83d\ude0a"}"#).unwrap(),
            "Привет 😊"
        );
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeatherKind {
    #[default]
    Unknown,
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Rain,
    FreezingRain,
    Snow,
    Thunder,
}
pub fn weather_kind(code: i64) -> WeatherKind {
    use WeatherKind::*;
    match code {
        0 => Clear,
        1 | 2 => PartlyCloudy,
        3 => Cloudy,
        45 | 48 => Fog,
        51 | 53 | 55 | 61 | 63 | 65 | 80 | 81 | 82 => Rain,
        56 | 57 | 66 | 67 => FreezingRain,
        71 | 73 | 75 | 77 | 85 | 86 => Snow,
        95 | 96 | 99 => Thunder,
        _ => Unknown,
    }
}
pub fn weather_read_raw(json: &str) -> Option<(String, WeatherKind, bool, f64)> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let cur = value.get("current")?;
    let t = cur.get("temperature_2m")?.as_f64()?;
    if !t.is_finite() {
        return None;
    }
    let kind = weather_kind(cur.get("weather_code")?.as_i64()?);
    let day = cur.get("is_day").and_then(|x| x.as_i64()).unwrap_or(1) == 1;
    use WeatherKind::*;
    let w = match kind {
        Clear => "ясно",
        PartlyCloudy => "перем. облачность",
        Cloudy => "облачно",
        Fog => "туман",
        Rain => "дождь",
        FreezingRain => "ледяной дождь",
        Snow => "снег",
        Thunder => "гроза",
        Unknown => "погода",
    };
    Some((format!("{:+.0}° · {w}", t), kind, day, t))
}
pub fn weather_read(json: &str) -> Option<(String, WeatherKind, bool)> {
    weather_read_raw(json).map(|(text, kind, day, _)| (text, kind, day))
}
pub fn weather_text(json: &str) -> Option<String> {
    weather_read(json).map(|v| v.0)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DayPhase {
    #[default]
    Night,
    Dawn,
    Day,
    Dusk,
}
pub fn day_phase(hour: u16) -> DayPhase {
    match hour {
        5 => DayPhase::Dawn,
        6..=17 => DayPhase::Day,
        18..=20 => DayPhase::Dusk,
        _ => DayPhase::Night,
    }
}
pub fn media_source_label(source: &str) -> &'static str {
    let id = source.to_lowercase();
    if id.contains("telegram") {
        "Telegram"
    } else if id.contains("spotify") {
        "Spotify"
    } else if [
        "yandexmusic",
        "yandex.music",
        "yandex-music",
        "yandex music",
        "яндекс музыка",
    ]
    .iter()
    .any(|v| id.contains(&v.to_lowercase()))
    {
        "Яндекс Музыка"
    } else if id.contains("yandex") || id.contains("browser.exe") {
        "Яндекс Браузер"
    } else if id.contains("chrome") {
        "Chrome"
    } else if id.contains("msedge") || id.contains("microsoftedge") {
        "Edge"
    } else if id.contains("firefox") {
        "Firefox"
    } else if id.contains("opera") {
        "Opera"
    } else if id.contains("brave") {
        "Brave"
    } else {
        "Медиаплеер Windows"
    }
}
pub fn media_priority(playing: bool, paused: bool, current: bool, source: &str) -> u8 {
    let known = matches!(media_source_label(source), "Spotify" | "Яндекс Музыка");
    (if playing {
        10
    } else if paused {
        5
    } else {
        0
    }) + (if known { 2 } else { 0 })
        + u8::from(current)
}
#[cfg(test)]
mod icon_media_tests {
    use super::*;
    #[test]
    fn weather_icons() {
        use WeatherKind::*;
        for (code, kind) in [
            (0, Clear),
            (1, PartlyCloudy),
            (3, Cloudy),
            (45, Fog),
            (63, Rain),
            (67, FreezingRain),
            (75, Snow),
            (86, Snow),
            (95, Thunder),
            (100, Unknown),
        ] {
            assert_eq!(weather_kind(code), kind);
        }
        assert_eq!(
            weather_read(r#"{"current":{"temperature_2m":4,"weather_code":63,"is_day":0}}"#),
            Some(("+4° · дождь".into(), Rain, false))
        );
    }
    #[test]
    fn clock_icons() {
        assert_eq!(day_phase(0), DayPhase::Night);
        assert_eq!(day_phase(5), DayPhase::Dawn);
        assert_eq!(day_phase(12), DayPhase::Day);
        assert_eq!(day_phase(19), DayPhase::Dusk);
        assert_eq!(day_phase(22), DayPhase::Night);
    }
    #[test]
    fn media_sources() {
        assert_eq!(media_source_label("Spotify.exe"), "Spotify");
        assert_eq!(media_source_label("ru.yandex.music"), "Яндекс Музыка");
        assert_eq!(media_source_label("YandexBrowser"), "Яндекс Браузер");
        assert_eq!(media_source_label("Chrome"), "Chrome");
        assert!(
            media_priority(true, false, false, "Chrome")
                > media_priority(false, true, true, "Spotify")
        );
        assert!(
            media_priority(true, false, false, "Spotify")
                > media_priority(true, false, true, "Chrome")
        );
    }
}
fn num_field(s: &str, key: &str) -> Option<i32> {
    let (_, v) = s.split_once(key)?;
    v.split_once(':')?
        .1
        .trim_start()
        .split(|c: char| !matches!(c, '-' | '0'..='9'))
        .next()?
        .parse()
        .ok()
}
pub fn atk_battery(s: &str) -> Option<String> {
    let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if !compact.contains("\"app\":\"atk-battery\"")
        || !compact.contains("\"connected\":true")
        || !compact.contains("\"awake\":true")
    {
        return None;
    }
    let age = num_field(&compact, "\"age_s\"")?;
    if age < 0 || age > 150 {
        return None;
    }
    let n = num_field(&compact, "\"percent\"")?;
    if (0..=100).contains(&n) {
        Some(format!("{n}%"))
    } else {
        None
    }
}
pub fn headsets(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for part in s.split("\"device\"").skip(1) {
        let Some(name) = part
            .split_once(':')
            .and_then(|x| x.1.trim_start().strip_prefix('"'))
            .and_then(|x| x.split_once('"'))
            .map(|x| x.0)
        else {
            continue;
        };
        let Some(b) = part.split_once("\"battery\"").map(|x| x.1) else {
            continue;
        };
        if b.contains("BATTERY_UNAVAILABLE") {
            continue;
        }
        if let Some(n) = num_field(b, "\"level\"") {
            if (0..=100).contains(&n) {
                out.push((name.into(), format!("{n}%")));
                continue;
            }
        }
        if b.contains("BATTERY_CHARGING") {
            out.push((name.into(), "Зарядка".into()));
        }
    }
    out
}
#[cfg(test)]
mod extras {
    use super::*;
    #[test]
    fn weather() {
        assert_eq!(
            weather_text(r#"{"current":{"temperature_2m":-6.4,"weather_code":3}}"#),
            Some("-6° · облачно".into())
        );
    }
    #[test]
    fn batteries() {
        assert_eq!(
            atk_battery(
                r#"{"app":"atk-battery","connected":true,"awake":true,"age_s":15.0,"percent":76}"#
            ),
            Some("76%".into())
        );
        assert_eq!(headsets(r#"{"devices":[{"device":"Logitech G PRO X 2 LIGHTSPEED","battery":{"status":"BATTERY_AVAILABLE","level":89}}]}"#)[0].1,"89%");
    }
}
pub fn batteryhub(s: &str, now: u64) -> Vec<(String, String)> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(s) else {
        return vec![];
    };
    value
        .as_array()
        .map(|rows| batteryhub_rows(rows, now))
        .unwrap_or_default()
}
pub fn batteryhub_rows(rows: &[serde_json::Value], now: u64) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for v in rows.iter().take(128) {
        if v.get("connected").and_then(|v| v.as_bool()) != Some(true)
            || v.get("asleep").and_then(|v| v.as_bool()) == Some(true)
            || v.get("kind").and_then(|v| v.as_str()) == Some("gamepad")
        {
            continue;
        }
        let Some(name) = v
            .get("name")
            .and_then(|v| v.as_str())
            .filter(|n| !n.is_empty())
        else {
            continue;
        };
        let Some(n) = v
            .get("percent")
            .and_then(|v| v.as_i64())
            .filter(|n| (0..=100).contains(n))
        else {
            continue;
        };
        let age = v.get("measuredAt").and_then(|v| v.as_u64());
        let via = v.get("via").and_then(|v| v.as_str()).unwrap_or("");
        // Windows Bluetooth battery property has no measurement timestamp; report as approximate.
        if !age.is_some_and(|t| t <= now + 10 && now.saturating_sub(t) <= 180)
            && !(age.is_none() && via.eq_ignore_ascii_case("Bluetooth"))
        {
            continue;
        }
        let estimated = age.is_none()
            || v.get("level")
                .and_then(|v| v.as_str())
                .is_some_and(|t| t.starts_with('~'));
        out.push((
            name.to_owned(),
            format!("{}{n}%", if estimated { "~" } else { "" }),
        ));
    }
    out
}
#[cfg(test)]
mod batteryhub_tests {
    use super::*;
    #[test]
    fn fresh_only() {
        let s = r#"[{"name":"ATK A9 Air+","connected":true,"asleep":false,"percent":76,"measuredAt":1000},{"name":"G Pro X 2","connected":true,"asleep":false,"percent":92,"measuredAt":997},{"name":"Stale","connected":true,"asleep":false,"percent":12,"measuredAt":700},{"name":"Gone","connected":false,"percent":33,"measuredAt":998}]"#;
        assert_eq!(batteryhub(s, 1010).len(), 2);
    }
}

/// Point on the visible progress bar maps to a real media offset.
pub fn seek_at(x: i32, left: i32, width: i32, duration: u32) -> Option<u32> {
    if width <= 0 || duration == 0 || x < left || i64::from(x) > i64::from(left) + i64::from(width)
    {
        return None;
    }
    Some((u64::from(duration) * (i64::from(x) - i64::from(left)) as u64 / width as u64) as u32)
}
pub fn notification_app(display: &str, id: &str) -> Option<&'static str> {
    let id = id.to_ascii_lowercase();
    if ["Telegram", "Telegram Desktop"]
        .iter()
        .any(|s| display.eq_ignore_ascii_case(s))
        || id.starts_with("telegramdesktop.")
        || id.starts_with("telegramdesktop_")
    {
        Some("Telegram")
    } else if ["Discord", "Discord PTB", "Discord Canary"]
        .iter()
        .any(|s| display.eq_ignore_ascii_case(s))
        || id.starts_with("com.squirrel.discord.")
    {
        Some("Discord")
    } else {
        None
    }
}
#[cfg(test)]
mod v4_tests {
    use super::*;
    #[test]
    fn seek_bounds() {
        assert_eq!(seek_at(259, 74, 370, 180), Some(90));
        assert_eq!(seek_at(74, 74, 370, 180), Some(0));
        assert_eq!(seek_at(444, 74, 370, 180), Some(180));
        assert_eq!(seek_at(445, 74, 370, 180), None);
        assert_eq!(seek_at(74, 74, 370, 0), None);
    }
    #[test]
    fn notification_filter() {
        assert_eq!(notification_app("Telegram Desktop", ""), Some("Telegram"));
        assert_eq!(
            notification_app("", "com.squirrel.Discord.Discord"),
            Some("Discord")
        );
        assert_eq!(notification_app("Browser", "Telegram clone"), None);
    }
}

// Preserve the last known charge while a wireless device is asleep or misses a poll.
// A tilde marks stale/estimated values; a fresh reading always replaces it.
pub fn merge_batteries(
    old: &[(String, String)],
    fresh: Vec<(String, String)>,
    alias: &str,
) -> Vec<(String, String)> {
    let mut result = Vec::new();
    for (name, value) in fresh {
        let name = if name.eq_ignore_ascii_case("ATK Mouse") && !alias.is_empty() {
            alias.to_owned()
        } else {
            name
        };
        if !result
            .iter()
            .any(|(n, _): &(String, String)| n.eq_ignore_ascii_case(&name))
        {
            result.push((name, value));
        }
    }
    for (name, value) in old {
        if !result.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)) {
            let v = if value.starts_with('~') {
                value.clone()
            } else {
                format!("~{value}")
            };
            result.push((name.clone(), v));
        }
    }
    result.truncate(12);
    result
}
#[cfg(test)]
mod battery_cache_tests {
    use super::*;
    #[test]
    fn retain_and_recover() {
        let a = merge_batteries(&[], vec![("ATK Mouse".into(), "60%".into())], "ATK A9 Air+");
        assert_eq!(a[0], ("ATK A9 Air+".into(), "60%".into()));
        let b = merge_batteries(&a, vec![], "ATK A9 Air+");
        assert_eq!(b[0].1, "~60%");
        assert_eq!(
            merge_batteries(&b, vec![("ATK Mouse".into(), "59%".into())], "ATK A9 Air+")[0].1,
            "59%"
        );
    }
}

// Convert SMTC 100-ns timestamps to a real item-relative timeline, not a guessed song length.
pub const TICKS_PER_SECOND: i64 = 10_000_000;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaTimeline {
    pub position: Option<u32>,
    pub duration: u32,
    pub origin: i64,
    pub seek_min: i64,
    pub seek_max: i64,
}
impl MediaTimeline {
    pub fn target(&self, seconds: u32) -> Option<i64> {
        if self.duration == 0 || self.seek_max <= self.seek_min {
            return None;
        }
        Some(
            self.origin
                .saturating_add(i64::from(seconds.min(self.duration)) * TICKS_PER_SECOND)
                .clamp(self.seek_min, self.seek_max),
        )
    }
}
pub fn media_timeline(
    start: i64,
    end: i64,
    min: i64,
    max: i64,
    position: i64,
    delta: i64,
) -> MediaTimeline {
    let (origin, finish) = if end > start {
        (start, end)
    } else if max > min {
        (min, max)
    } else {
        (start, start)
    };
    let duration = finish
        .saturating_sub(origin)
        .saturating_div(TICKS_PER_SECOND)
        .clamp(0, u32::MAX as i64) as u32;
    let valid = duration > 0 || position > origin;
    let pos = if valid {
        let p = position.saturating_sub(origin).saturating_add(delta.max(0)) / TICKS_PER_SECOND;
        Some(p.clamp(
            0,
            if duration > 0 {
                i64::from(duration)
            } else {
                86400
            },
        ) as u32)
    } else {
        None
    };
    let (low, high) = if max > min {
        (min.max(origin), max.min(finish))
    } else {
        (origin, finish)
    };
    MediaTimeline {
        position: pos,
        duration,
        origin,
        seek_min: low,
        seek_max: high,
    }
}
#[derive(Default)]
pub struct PlaybackEstimate {
    key: String,
    last: Option<std::time::Instant>,
    playing: bool,
    elapsed: std::time::Duration,
}
impl PlaybackEstimate {
    pub fn update(
        &mut self,
        key: &str,
        now: std::time::Instant,
        playing: bool,
        actual: Option<u32>,
    ) -> u32 {
        if self.key != key {
            self.key = key.to_owned();
            self.elapsed = std::time::Duration::ZERO;
            self.last = None;
            self.playing = false;
        }
        if let Some(p) = actual {
            self.elapsed = std::time::Duration::from_secs(p.into());
        } else if self.playing {
            if let Some(last) = self.last {
                self.elapsed = self
                    .elapsed
                    .saturating_add(now.saturating_duration_since(last));
            }
        }
        self.last = Some(now);
        self.playing = playing;
        self.elapsed.as_secs().min(86400) as u32
    }
}
pub fn audio_bars(old: [f32; 5], peak: f32) -> [f32; 5] {
    let peak = if peak.is_finite() {
        peak.clamp(0., 1.).sqrt()
    } else {
        0.
    };
    let target = [
        old[1] * 0.85,
        old[2] * 0.85,
        peak,
        old[2] * 0.92,
        old[3] * 0.83,
    ];
    std::array::from_fn(|i| old[i] * 0.40 + target[i] * 0.60)
}
#[cfg(test)]
mod timeline_tests {
    use super::*;
    #[test]
    fn actual_or_unknown() {
        let t = TICKS_PER_SECOND;
        let a = media_timeline(0, 180 * t, 0, 180 * t, 22 * t, 2 * t);
        assert_eq!(a.position, Some(24));
        assert_eq!(a.duration, 180);
        assert_eq!(a.target(999), Some(180 * t));
        let b = media_timeline(0, 0, 10 * t, 190 * t, 45 * t, 0);
        assert_eq!(b.duration, 180);
        assert_eq!(b.position, Some(35));
        assert_eq!(b.target(30), Some(40 * t));
        let c = media_timeline(0, 0, 0, 0, 0, 3 * t);
        assert_eq!(c.position, None);
        assert_eq!(c.target(1), None);
        assert_eq!(media_timeline(0, 0, 0, 0, 22 * t, 2 * t).position, Some(24));
    }
    #[test]
    fn observe_pause_and_reset() {
        let n = std::time::Instant::now();
        let mut e = PlaybackEstimate::default();
        assert_eq!(e.update("track", n, true, None), 0);
        assert_eq!(
            e.update("track", n + std::time::Duration::from_secs(4), false, None),
            4
        );
        assert_eq!(
            e.update("track", n + std::time::Duration::from_secs(8), false, None),
            4
        );
        assert_eq!(
            e.update("new", n + std::time::Duration::from_secs(8), true, None),
            0
        );
    }
    #[test]
    fn waveform_signal() {
        let mut b = [0.; 5];
        b = audio_bars(b, 1.);
        assert!(b[2] > 0.5);
        for _ in 0..60 {
            b = audio_bars(b, 0.);
        }
        assert!(b.iter().all(|v| *v < 0.01));
    }
}

// Match the selected media session to its Windows audio process, never all apps.
pub fn media_process_matches(source: &str, exe: &str) -> bool {
    let e = exe.to_lowercase();
    let label = media_source_label(source);
    match label {
        "Яндекс Музыка" => matches!(
            e.as_str(),
            "yandexmusic.exe"
                | "yandex music.exe"
                | "яндекс музыка.exe"
                | "яндекс.музыка.exe"
                | "yandex-music.exe"
                | "yandex.music.exe"
                | "yandexmusicdesktop.exe"
                | "yandexmusicapp.exe"
                | "yandexmusicbeta.exe"
        ),
        "Spotify" => e == "spotify.exe",
        "Telegram" => matches!(
            e.as_str(),
            "telegram.exe" | "telegramdesktop.exe" | "telegram desktop.exe"
        ),
        "Chrome" => e == "chrome.exe",
        "Edge" => e == "msedge.exe",
        "Firefox" => e == "firefox.exe",
        "Opera" => e == "opera.exe",
        "Brave" => e == "brave.exe",
        "Яндекс Браузер" => matches!(e.as_str(), "browser.exe" | "yandexbrowser.exe"),
        _ => {
            let id = source.to_lowercase();
            if id.contains("zunemusic") || id.contains("mediaplayer") {
                matches!(
                    e.as_str(),
                    "music.ui.exe"
                        | "microsoft.media.player.exe"
                        | "mediaplayer.exe"
                        | "wmplayer.exe"
                )
            } else {
                let basename = id.rsplit(['\\', '/']).next().unwrap_or("");
                basename.ends_with(".exe") && basename == e
            }
        }
    }
}
pub fn time_tokens(s: &str) -> Vec<u32> {
    s.split(|c: char| !c.is_ascii_digit() && c != ':')
        .filter_map(|v| {
            if !v.contains(':') {
                return None;
            }
            let p = v
                .split(':')
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            if !(2..=3).contains(&p.len()) || p[1..].iter().any(|n| *n >= 60) {
                return None;
            }
            p.into_iter()
                .try_fold(0u32, |a, b| a.checked_mul(60)?.checked_add(b))
                .filter(|t| *t <= 21600)
        })
        .collect()
}
pub fn progress_control(label: &str) -> bool {
    let l = label.to_lowercase();
    if ["volume", "громк", "звук", "sound"]
        .iter()
        .any(|v| l.contains(v))
    {
        return false;
    }
    [
        "seek",
        "progress",
        "position",
        "playback",
        "timeline",
        "перемот",
        "прогресс",
        "позици",
        "воспроизвед",
        "дорожк",
        "время",
    ]
    .iter()
    .any(|v| l.contains(v))
}
pub fn slider_timing(
    label: &str,
    min: f64,
    max: f64,
    value: f64,
    times: &[u32],
) -> Option<(u32, u32)> {
    if !progress_control(label)
        || !min.is_finite()
        || !max.is_finite()
        || !value.is_finite()
        || max <= min
        || value < min - 0.01
        || value > max + 0.01
    {
        return None;
    }
    let f = ((value - min) / (max - min)).clamp(0., 1.);
    // Accessible time values from the slider/nearby labels, validated against its range.
    let mut candidates = Vec::new();
    for &p in times {
        for &d in times {
            if d >= 10 && p <= d && (f - p as f64 / d as f64).abs() < 0.075 {
                candidates.push((p, d));
            }
            if let Some(total) = p.checked_add(d) {
                if total >= 10 && d > 0 && (f - p as f64 / total as f64).abs() < 0.075 {
                    candidates.push((p, total));
                }
            }
        }
    }
    candidates.sort_by(|(a, b), (c, d)| {
        ((f - *a as f64 / *b as f64).abs()).total_cmp(&(f - *c as f64 / *d as f64).abs())
    });
    if let Some(t) = candidates.first() {
        return Some(*t);
    }
    // Do not confuse percentage sliders with duration. A labelled time slider can expose seconds or milliseconds.
    let span = max - min;
    let duration = if span > 10_000. && span <= 21_600_000. {
        span / 1000.
    } else if span >= 10.
        && span <= 21_600.
        && (span - 100.).abs() > 0.01
        && (span - 1.).abs() > 0.01
    {
        span
    } else {
        return None;
    };
    Some(((duration * f).round() as u32, duration.round() as u32))
}
pub fn smooth_audio_bars(old: [f32; 5], peak: f32, phase: f32, dt: f32) -> [f32; 5] {
    let envelope = if peak.is_finite() {
        peak.clamp(0., 1.).sqrt()
    } else {
        0.
    };
    std::array::from_fn(|i| {
        let jit = (phase * (5.7 + i as f32 * 1.3) + i as f32 * 1.79).sin() * 0.5 + 0.5;
        let target = envelope
            * (0.32 + 0.68 * jit)
            * (if i == 2 {
                1.0
            } else if i == 1 || i == 3 {
                0.88
            } else {
                0.72
            });
        let rate = if target > old[i] { 24. } else { 12. };
        let a = 1. - (-rate * dt.clamp(0., 0.1)).exp();
        old[i] + (target - old[i]) * a
    })
}
#[cfg(test)]
mod media080_tests {
    use super::*;
    #[test]
    fn safe_process() {
        assert!(media_process_matches("YandexMusic", "YandexMusic.exe"));
        assert!(!media_process_matches("YandexMusic", "browser.exe"));
        assert!(media_process_matches("TelegramDesktop", "Telegram.exe"));
        assert!(!media_process_matches("Spotify", "discord.exe"));
        assert!(media_process_matches("Spotify", "Spotify.exe"));
    }
    #[test]
    fn timeline_slider() {
        assert_eq!(time_tokens("0:30 / 3:00"), vec![30, 180]);
        assert_eq!(
            slider_timing("Прогресс", 0., 100., 25., &[45, 180]),
            Some((45, 180))
        );
        assert_eq!(
            slider_timing("playback progress", 0., 180000., 45000., &[]),
            Some((45, 180))
        );
        assert_eq!(slider_timing("Громкость", 0., 100., 25., &[45, 180]), None);
        assert_eq!(slider_timing("перемотка", 0., 100., 25., &[]), None);
    }
    #[test]
    fn wave_smooth() {
        let a = smooth_audio_bars([0.; 5], 0.7, 0.4, 1. / 120.);
        assert!(a.iter().all(|v| *v >= 0. && *v < 0.2));
        assert_ne!(a[0], a[2]);
        assert!(smooth_audio_bars(a, 0., 1., 0.1)
            .iter()
            .zip(a)
            .all(|(x, y)| *x < y));
    }
}

// BatteryHub already reports Sony HID and Xbox WGI/XInput. WGI intentionally has no timestamp;
// XInput reports categories rather than precise percentages. Do not hide unknown connected pads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GamepadStatus {
    pub key: String,
    pub name: String,
    pub via: String,
    pub value: String,
    pub percent: Option<u32>,
    pub stale: bool,
}
pub fn gamepad_name(name: &str) -> bool {
    let n = name.to_lowercase();
    [
        "dualsense",
        "dualshock",
        "xbox controller",
        "xbox wireless controller",
        "gamepad",
        "wireless controller",
        "геймпад",
        "контроллер xbox",
    ]
    .iter()
    .any(|s| n.contains(s))
}
pub fn controller_batteries(json: &str, now: u64) -> Option<Vec<GamepadStatus>> {
    let data: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(controller_batteries_rows(data.as_array()?, now))
}
pub fn controller_batteries_rows(items: &[serde_json::Value], now: u64) -> Vec<GamepadStatus> {
    let mut result = Vec::new();
    for v in items.iter().take(128) {
        let kind = v.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        let name = v.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if (kind != "gamepad" && !(kind.is_empty() && gamepad_name(name)))
            || name.is_empty()
            || v.get("connected").and_then(|v| v.as_bool()) != Some(true)
        {
            continue;
        }
        let key = v
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_owned();
        let via = v
            .get("via")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned();
        let asleep = v.get("asleep").and_then(|v| v.as_bool()).unwrap_or(false);
        let charging = v.get("charging").and_then(|v| v.as_bool()).unwrap_or(false);
        let p = v
            .get("percent")
            .and_then(|v| v.as_i64())
            .filter(|v| (0..=100).contains(v))
            .map(|v| v as u32);
        let level = v
            .get("level")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let measured = v.get("measuredAt").and_then(|v| v.as_u64());
        let stale = asleep || measured.is_some_and(|t| t > now + 10 || now.saturating_sub(t) > 180);
        // Native Windows Gaming Input doesn't expose measurement time. Its report was obtained during this poll.
        let no_stamp_ok = key.starts_with("xbox:") || key.starts_with("xinput:");
        let known = p.filter(|_| measured.is_some() || no_stamp_ok);
        let (mut value, percent) = match level.as_str() {
            "empty" => ("Пусто".into(), None),
            "low" => ("Низкий".into(), None),
            "medium" => ("Средний".into(), None),
            "full" => ("Высокий".into(), None),
            _ => {
                if let Some(p) = known {
                    (
                        format!(
                            "{}{p}%",
                            if stale || level.starts_with('~') || key.starts_with("ps:") {
                                "~"
                            } else {
                                ""
                            }
                        ),
                        Some(p),
                    )
                } else if charging {
                    ("Зарядка".into(), None)
                } else if via == "USB cable" && name.to_lowercase().contains("xbox") {
                    ("Кабель".into(), None)
                } else {
                    ("Нет данных".into(), None)
                }
            }
        };
        if charging && known.is_some() {
            value.push_str(" ⚡");
        }
        if stale && percent.is_none() && !value.starts_with('~') {
            value = format!("~{value}");
        }
        if !result.iter().any(|x: &GamepadStatus| x.key == key) {
            result.push(GamepadStatus {
                key,
                name: name.chars().take(60).collect(),
                via,
                value,
                percent,
                stale,
            });
        }
    }
    result.sort_by(|a, b| a.name.cmp(&b.name).then(a.key.cmp(&b.key)));
    // Duplicate models must remain distinct, e.g. two DualSense controllers.
    let names: Vec<_> = result.iter().map(|v| v.name.clone()).collect();
    for (i, v) in result.iter_mut().enumerate() {
        if names.iter().filter(|n| *n == &names[i]).count() > 1 {
            let index = names[..=i].iter().filter(|n| *n == &names[i]).count();
            v.name = format!("{} {index}", v.name);
        }
    }
    result
}
#[cfg(test)]
mod controller_tests {
    use super::*;
    #[test]
    fn wgi_untimed_and_xinput_coarse() {
        let j = r#"[{"key":"xbox:1:0","kind":"gamepad","name":"Xbox Wireless Controller","connected":true,"percent":73,"measuredAt":null},{"key":"xinput:1:1","kind":"gamepad","name":"Xbox controller 2","connected":true,"percent":60,"level":"Medium","measuredAt":null}]"#;
        let a = controller_batteries(j, 1000).unwrap();
        assert!(a.iter().any(|v| v.value == "73%" && v.percent == Some(73)));
        assert!(a
            .iter()
            .any(|v| v.value == "Средний" && v.percent.is_none()));
        assert!(batteryhub(j, 1000).is_empty());
    }
    #[test]
    fn sony_unknown_and_multiple() {
        let j = r#"[{"key":"ps:1","kind":"gamepad","name":"DualSense","via":"Bluetooth","connected":true,"percent":-1,"measuredAt":null},{"key":"ps:2","kind":"gamepad","name":"DualSense","via":"USB cable","connected":true,"percent":65,"charging":true,"measuredAt":999},{"key":"ps:3","kind":"gamepad","name":"DualShock 4","connected":false,"percent":80,"measuredAt":999}]"#;
        let a = controller_batteries(j, 1000).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].name, "DualSense 1");
        assert_eq!(a[0].value, "Нет данных");
        assert_eq!(a[1].name, "DualSense 2");
        assert_eq!(a[1].value, "~65% ⚡");
    }
    #[test]
    fn no_phantom_device() {
        assert_eq!(controller_batteries("[]", 1000).unwrap().len(), 0);
        assert!(controller_batteries("bad", 1000).is_none());
    }
}

// Keep last known readings when a connected device does not deliver a fresh one.
pub fn merge_gamepads(old: &[GamepadStatus], mut fresh: Vec<GamepadStatus>) -> Vec<GamepadStatus> {
    for pad in &mut fresh {
        if pad.value.contains("Нет данных") || pad.stale {
            if let Some(p) = old
                .iter()
                .find(|p| p.key == pad.key && !p.value.contains("Нет данных"))
            {
                pad.percent = p.percent;
                pad.value = if p.value.starts_with('~') {
                    p.value.clone()
                } else {
                    format!("~{}", p.value)
                };
                pad.stale = true;
            }
        }
    }
    fresh // a completed scan that no longer lists a controller removes the disconnected controller
}
pub fn merge_bluetooth(
    old: &[(String, String)],
    fresh: Vec<(String, String)>,
    complete: bool,
) -> Vec<(String, String)> {
    let mut rows = fresh
        .into_iter()
        .map(|(name, value)| {
            let v = if value == "—" {
                old.iter()
                    .find(|(n, v)| n.eq_ignore_ascii_case(&name) && v != "—")
                    .map(|(_, v)| {
                        if v.starts_with('~') {
                            v.clone()
                        } else {
                            format!("~{v}")
                        }
                    })
                    .unwrap_or(value)
            } else {
                value
            };
            (name, v)
        })
        .collect::<Vec<_>>();
    if !complete {
        for (n, v) in old {
            if !rows.iter().any(|(name, _)| name.eq_ignore_ascii_case(n)) {
                rows.push((
                    n.clone(),
                    if v == "—" || v.starts_with('~') {
                        v.clone()
                    } else {
                        format!("~{v}")
                    },
                ));
            }
        }
    }
    rows
}
#[cfg(test)]
mod cache083_tests {
    use super::*;
    #[test]
    fn connected_unknown_keeps_last() {
        let old = GamepadStatus {
            key: "p".into(),
            name: "DualSense".into(),
            via: "Bluetooth".into(),
            value: "~65%".into(),
            percent: Some(65),
            stale: false,
        };
        let mut new = old.clone();
        new.value = "Нет данных".into();
        new.percent = None;
        let merged = merge_gamepads(&[old.clone()], vec![new]);
        assert_eq!(merged[0].percent, Some(65));
        assert_eq!(merged[0].value, "~65%");
        assert!(merged[0].stale);
        assert!(merge_gamepads(&[old], vec![]).is_empty());
    }
    #[test]
    fn bluetooth_cache_and_removal() {
        let old = vec![
            ("Headset".into(), "76%".into()),
            ("Mouse".into(), "35%".into()),
        ];
        assert_eq!(
            merge_bluetooth(&old, vec![("Headset".into(), "—".into())], true),
            vec![("Headset".into(), "~76%".into())]
        );
        assert_eq!(merge_bluetooth(&old, vec![], false).len(), 2);
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectedDevice {
    pub key: String,
    pub kind: usize,
    pub connected: bool,
    pub percent: Option<u32>,
}
pub fn device_kind(name: &str) -> Option<usize> {
    let n = name.to_lowercase();
    if gamepad_name(name) {
        Some(2)
    } else if [
        "headset",
        "headphone",
        "earbud",
        "наушник",
        "logitech g pro x",
        "airpods",
        "pulse",
        "inzone",
    ]
    .iter()
    .any(|x| n.contains(x))
    {
        Some(1)
    } else if ["mouse", "мыш", "atk a9", "lamzu", "superlight"]
        .iter()
        .any(|x| n.contains(x))
    {
        Some(0)
    } else {
        None
    }
}
pub fn connected_devices(json: &str, previous: &[ConnectedDevice]) -> Option<Vec<ConnectedDevice>> {
    let val: serde_json::Value = serde_json::from_str(json).ok()?;
    Some(connected_devices_rows(val.as_array()?, previous))
}
pub fn connected_devices_rows(
    list: &[serde_json::Value],
    previous: &[ConnectedDevice],
) -> Vec<ConnectedDevice> {
    let mut result = Vec::new();
    for v in list.iter().take(128) {
        let name = v.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let kind = match v.get("kind").and_then(|v| v.as_str()).unwrap_or("") {
            "mouse" => Some(0),
            "headset" | "earbuds" => Some(1),
            "gamepad" => Some(2),
            "" => device_kind(name),
            _ => None,
        };
        let Some(kind) = kind else { continue };
        let key = v
            .get("key")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_owned();
        if key.is_empty() {
            continue;
        }
        let connected = v
            .get("connected")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let coarse = v.get("level").and_then(|v| v.as_str()).is_some_and(|v| {
            matches!(
                v.to_lowercase().as_str(),
                "empty" | "low" | "medium" | "full"
            )
        });
        let percent = if !connected || coarse {
            None
        } else {
            v.get("percent")
                .and_then(|v| v.as_i64())
                .filter(|p| (0..=100).contains(p))
                .map(|p| p as u32)
                .or_else(|| {
                    previous
                        .iter()
                        .find(|p| p.key == key && p.connected)
                        .and_then(|p| p.percent)
                })
        };
        result.push(ConnectedDevice {
            key,
            kind,
            connected,
            percent,
        });
    }
    result
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Indicator {
    pub connected: bool,
    pub percent: Option<u32>,
    pub known: bool,
}
pub fn indicators(
    devices: &[ConnectedDevice],
    bluetooth: &[(String, String)],
    known: bool,
) -> [Indicator; 3] {
    let mut a = [Indicator {
        connected: false,
        percent: None,
        known,
    }; 3];
    for d in devices {
        if d.kind < 3 && d.connected {
            let i = &mut a[d.kind];
            i.connected = true;
            i.known = true;
            if let Some(p) = d.percent {
                i.percent = Some(i.percent.map(|v| v.min(p)).unwrap_or(p));
            }
        }
    }
    for (n, v) in bluetooth {
        if let Some(k) = device_kind(n) {
            if !a[k].connected {
                a[k].connected = true;
                a[k].known = true;
                a[k].percent = v
                    .trim_start_matches('~')
                    .strip_suffix('%')
                    .and_then(|p| p.parse::<u32>().ok())
                    .filter(|p| *p <= 100);
            }
        }
    }
    a
}
#[cfg(test)]
mod presence_tests {
    use super::*;
    #[test]
    fn connected_independent_of_charge() {
        let first=connected_devices(r#"[{"key":"m","kind":"mouse","connected":true,"percent":80},{"key":"h","kind":"headset","connected":false,"percent":70},{"key":"p","kind":"gamepad","connected":true,"percent":-1}]"#,&[]).unwrap();
        let i = indicators(&first, &[], true);
        assert_eq!(i[0].percent, Some(80));
        assert!(!i[1].connected);
        assert!(i[2].connected);
        assert_eq!(i[2].percent, None);
        let next = connected_devices(
            r#"[{"key":"m","kind":"mouse","connected":true,"percent":-1}]"#,
            &first,
        )
        .unwrap();
        assert_eq!(next[0].percent, Some(80));
    }
}

#[cfg(test)]
mod integrated_battery_tests {
    use super::*;
    #[test]
    fn cached_windows_percent_is_approximate() {
        let rows = serde_json::json!([{"name":"BT headphones","key":"bt:one","kind":"headset","via":"Bluetooth","connected":true,"percent":44,"measuredAt":null},{"name":"Unverified dongle","kind":"mouse","connected":true,"percent":66,"measuredAt":null}]);
        assert_eq!(
            batteryhub_rows(rows.as_array().unwrap(), 1000),
            vec![("BT headphones".to_owned(), "~44%".to_owned())]
        );
    }
    #[test]
    fn same_in_memory_and_json_conversion() {
        let text = r#"[{"key":"xinput:1:1","kind":"gamepad","name":"Xbox","connected":true,"level":"Medium","percent":60},{"key":"h","kind":"headset","name":"G Pro X 2","connected":true,"percent":91,"measuredAt":1000}]"#;
        let parsed: serde_json::Value = serde_json::from_str(text).unwrap();
        let rows = parsed.as_array().unwrap();
        assert_eq!(
            controller_batteries_rows(rows, 1000),
            controller_batteries(text, 1000).unwrap()
        );
        assert_eq!(
            connected_devices_rows(rows, &[]),
            connected_devices(text, &[]).unwrap()
        );
        assert_eq!(batteryhub_rows(rows, 1000), batteryhub(text, 1000));
    }
}

// Explicit optional label for an ambiguous receiver; never replace a known model
// and never apply one label to several simultaneously detected ambiguous mice.
pub fn apply_lamzu_alias(rows: &mut [serde_json::Value], alias: &str) {
    let a = alias.trim();
    if a.is_empty() {
        return;
    }
    let unclear = |v: &serde_json::Value| {
        v.get("connected").and_then(|v| v.as_bool()) == Some(true)
            && v.get("kind").and_then(|v| v.as_str()) == Some("mouse")
            && v.get("name").and_then(|v| v.as_str()).is_some_and(|n| {
                matches!(
                    n,
                    "LAMZU mouse"
                        | "LAMZU 1K Receiver"
                        | "LAMZU 4K/8K Receiver"
                        | "LAMZU Aurora 1K Receiver"
                        | "LAMZU Aurora 8K Receiver"
                )
            })
    };
    let mut indices = rows
        .iter()
        .enumerate()
        .filter(|(_, v)| unclear(v))
        .map(|(i, _)| i);
    let Some(i) = indices.next() else { return };
    if indices.next().is_some() {
        return;
    }
    let name = if a.to_ascii_lowercase().starts_with("lamzu ") {
        a.to_owned()
    } else {
        format!("LAMZU {a}")
    };
    rows[i]["name"] = serde_json::Value::String(name);
}
#[cfg(test)]
#[test]
fn lamzu_alias_only_ambiguous_single() {
    let mut rows = vec![
        serde_json::json!({"name":"LAMZU 4K/8K Receiver","kind":"mouse","connected":true}),
        serde_json::json!({"name":"LAMZU Maya X V2","kind":"mouse","connected":true}),
    ];
    apply_lamzu_alias(&mut rows, "Atlantis OG V2");
    assert_eq!(rows[0]["name"], "LAMZU Atlantis OG V2");
    assert_eq!(rows[1]["name"], "LAMZU Maya X V2");
    rows[0]["name"] = serde_json::json!("LAMZU 4K/8K Receiver");
    rows[1]["name"] = serde_json::json!("LAMZU Aurora 8K Receiver");
    apply_lamzu_alias(&mut rows, "Atlantis OG V2");
    assert_eq!(rows[0]["name"], "LAMZU 4K/8K Receiver");
}
