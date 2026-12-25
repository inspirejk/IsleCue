// User preferences only: no credentials, clipboard text, track history, or active playback/timer state.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiPrefs {
    pub tab: usize,
    pub dnd: bool,
    pub source: String,
    pub timer: String,
    pub language: String,
    pub order: [usize; 7],
    pub games: Vec<String>,
    pub zoom: u16,
    pub clock12: bool,
    pub fahrenheit: bool,
    pub compact_devices: [bool; 3],
}
impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            tab: 0,
            dnd: false,
            source: "en".into(),
            timer: String::new(),
            language: "ru".into(),
            order: DEFAULT_ORDER,
            games: Vec::new(),
            zoom: crate::layout_settings::NORMAL_ZOOM,
            clock12: false,
            fahrenheit: false,
            compact_devices: [true; 3],
        }
    }
}
impl UiPrefs {
    pub fn decode(text: &str) -> Self {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
            return Self::default();
        };
        let tab = v
            .get("tab")
            .and_then(|v| v.as_u64())
            .filter(|v| *v <= 6)
            .unwrap_or(0) as usize;
        let dnd = v.get("dnd").and_then(|v| v.as_bool()).unwrap_or(false);
        let source = if v.get("source").and_then(|v| v.as_str()) == Some("ru") {
            "ru"
        } else {
            "en"
        }
        .to_owned();
        let timer = v
            .get("timer")
            .and_then(|v| v.as_str())
            .filter(|v| v.len() <= 12 && (v.is_empty() || crate::personal::duration(v).is_some()))
            .unwrap_or("")
            .to_owned();
        let language = if v.get("language").and_then(|v| v.as_str()) == Some("en") {
            "en"
        } else {
            "ru"
        }
        .to_owned();
        let order = v
            .get("order")
            .and_then(|v| v.as_array())
            .and_then(|v| {
                let a = v
                    .iter()
                    .map(|n| n.as_u64().map(|v| v as usize))
                    .collect::<Option<Vec<_>>>()?;
                let a: [usize; 7] = a.try_into().ok()?;
                valid_order(&a).then_some(a)
            })
            .unwrap_or(DEFAULT_ORDER);
        let mut games = Vec::new();
        if let Some(items) = v.get("games").and_then(|v| v.as_array()) {
            for v in items.iter().take(32) {
                if let Some(name) = v.as_str().and_then(game_exe) {
                    if !games.contains(&name) {
                        games.push(name);
                    }
                }
            }
        }
        let zoom = v
            .get("zoom")
            .and_then(|n| n.as_i64())
            .map(|n| crate::layout_settings::clamp_zoom(n.clamp(0, 1000) as i32))
            .unwrap_or(crate::layout_settings::NORMAL_ZOOM);
        let clock12 = v.get("clock12").and_then(|n| n.as_bool()).unwrap_or(false);
        let fahrenheit = v
            .get("fahrenheit")
            .and_then(|n| n.as_bool())
            .unwrap_or(false);
        let compact_devices = v
            .get("compact_devices")
            .and_then(|n| serde_json::from_value::<[bool; 3]>(n.clone()).ok())
            .unwrap_or([true; 3]);
        Self {
            tab,
            dnd,
            source,
            timer,
            language,
            order,
            games,
            zoom,
            clock12,
            fahrenheit,
            compact_devices,
        }
    }
    pub fn encode(&self) -> String {
        serde_json::json!({"tab":self.tab,"dnd":self.dnd,"source":self.source,"timer":self.timer,"language":self.language,"order":self.order,"games":self.games,"zoom":self.zoom,"clock12":self.clock12,"fahrenheit":self.fahrenheit,"compact_devices":self.compact_devices}).to_string()
    }
}
pub const DEFAULT_ORDER: [usize; 7] = [0, 1, 2, 3, 4, 5, 6];
pub fn valid_order(a: &[usize; 7]) -> bool {
    let mut seen = [false; 7];
    for &id in a {
        if id >= 7 || seen[id] {
            return false;
        }
        seen[id] = true;
    }
    true
}
pub const BUILTIN_GAMES: &[&str] = &[
    "dota2.exe",
    "r5apex.exe",
    "r5apex_dx12.exe",
    "fortniteclient-win64-shipping.exe",
    "cs2.exe",
    "valorant-win64-shipping.exe",
    "overwatch.exe",
    "worldoftanks.exe",
    "worldoftanks64.exe",
    "gta5.exe",
    "gta5_enhanced.exe",
    "eldenring.exe",
    "liesofp-win64-shipping.exe",
    "hades2.exe",
    "hollow knight silksong.exe",
    "cyberpunk2077.exe",
    "rocketleague.exe",
    "destiny2.exe",
    "cod.exe",
    "helldivers2.exe",
    "marvel-win64-shipping.exe",
    "re4.exe",
    "sekiro.exe",
    "darksoulsiii.exe",
    "rustclient.exe",
    "deadbydaylight-win64-shipping.exe",
];
pub fn game_exe(n: &str) -> Option<String> {
    let s = n.trim().to_lowercase();
    if s.is_empty()
        || s.len() > 100
        || !s.ends_with(".exe")
        || s.contains(['\\', '/', ':'])
        || s.chars().any(|c| c.is_control())
    {
        return None;
    }
    if [
        "launcher",
        "bootstrap",
        "updater",
        "installer",
        "browser",
        "webhelper",
        "setup",
        "crashreport",
        "anticheat",
        "easyanticheat",
        "battleye",
    ]
    .iter()
    .any(|v| s.contains(v))
        || [
            "steam.exe",
            "epicgames.exe",
            "riotclientservices.exe",
            "riotclientux.exe",
            "discord.exe",
            "chrome.exe",
            "msedge.exe",
            "firefox.exe",
            "opera.exe",
            "brave.exe",
            "explorer.exe",
            "searchhost.exe",
            "shellexperiencehost.exe",
            "applicationframehost.exe",
            "taskmgr.exe",
            "yandexmusic.exe",
            "spotify.exe",
            "telegram.exe",
            "java.exe",
            "javaw.exe",
            "rustisland.exe",
            "smartisland.exe",
            "smart-island.exe",
            "islecue.exe",
            "isle-cue.exe",
            "gamebar.exe",
            "gamebarftserver.exe",
            "lesta.exe",
            "wgc.exe",
            "battle.net.exe",
            "origin.exe",
            "ea.exe",
            "eadesktop.exe",
            "ubisoftconnect.exe",
        ]
        .contains(&s.as_str())
    {
        return None;
    }
    Some(s)
}
pub fn is_game(exe: &str, configured: &str, custom: &[String]) -> bool {
    let Some(name) = game_exe(exe) else {
        return false;
    };
    BUILTIN_GAMES.contains(&name.as_str())
        || game_exe(configured).is_some_and(|s| s == name)
        || custom.iter().any(|s| s == &name)
}
pub fn config_path(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join(name)))
        .unwrap_or_else(|| name.into())
}
pub fn replace_file(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}
pub fn load_ui() -> UiPrefs {
    std::fs::read_to_string(config_path("island-preferences.json"))
        .ok()
        .map(|s| UiPrefs::decode(&s))
        .unwrap_or_default()
}
pub fn save_ui(v: &UiPrefs) -> bool {
    replace_file(&config_path("island-preferences.json"), &v.encode()).is_ok()
}
#[derive(Default)]
pub struct VolumePrefs {
    values: HashMap<String, u8>,
}
impl VolumePrefs {
    fn key(source: &str, target: &str) -> String {
        format!("{}\0{}", source.to_lowercase(), target.to_lowercase())
    }
    pub fn from_text(text: &str) -> Self {
        let values: HashMap<String, u8> = serde_json::from_str(text).unwrap_or_default();
        Self {
            values: values
                .into_iter()
                .filter(|(k, v)| k.contains('\0') && k.len() <= 1024 && *v <= 100)
                .take(256)
                .collect(),
        }
    }
    pub fn encode(&self) -> String {
        serde_json::to_string_pretty(&self.values).unwrap_or_else(|_| "{}".into())
    }
    pub fn get(&self, source: &str, target: &str) -> Option<u8> {
        if source.is_empty() || target.is_empty() {
            return None;
        }
        self.values.get(&Self::key(source, target)).copied()
    }
    pub fn set(&mut self, source: &str, target: &str, value: u8) -> bool {
        if source.is_empty() || target.is_empty() || value > 100 {
            return false;
        }
        let key = Self::key(source, target);
        if key.len() > 1024
            || self.values.len() >= 256 && !self.values.contains_key(&key)
            || self.values.get(&key) == Some(&value)
        {
            return false;
        }
        self.values.insert(key, value);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_roundtrip() {
        let a = UiPrefs {
            tab: 5,
            dnd: true,
            source: "ru".into(),
            timer: "0:25".into(),
            language: "en".into(),
            order: [6, 5, 4, 3, 2, 1, 0],
            games: vec!["customgame.exe".into()],
            zoom: 118,
            clock12: true,
            fahrenheit: true,
            compact_devices: [false, true, false],
        };
        assert_eq!(UiPrefs::decode(&a.encode()), a);
        assert_eq!(
            UiPrefs::decode(r#"{"tab":99,"source":"de","timer":"bad"}"#),
            UiPrefs::default()
        );
    }
    #[test]
    fn volume_isolated() {
        let mut v = VolumePrefs::default();
        assert!(v.set("Spotify", "spotify.exe", 5));
        assert!(v.set("Yandex", "yandexmusic.exe", 30));
        assert!(!v.set("Spotify", "spotify.exe", 5));
        assert_eq!(v.get("Spotify", "spotify.exe"), Some(5));
        assert_eq!(v.get("Spotify", "discord.exe"), None);
        let v = VolumePrefs::from_text(&v.encode());
        assert_eq!(v.get("yandex", "YandexMusic.exe"), Some(30));
        assert_eq!(v.get("spotify", "spotify.exe"), Some(5));
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn strict_games() {
        assert!(is_game("r5apex.exe", "", &[]));
        assert!(is_game("dota2.exe", "", &[]));
        assert!(!is_game("chrome.exe", "chrome.exe", &[]));
        assert!(!is_game(
            "EpicGamesLauncher.exe",
            "EpicGamesLauncher.exe",
            &[]
        ));
        assert!(!is_game("unknown.exe", "", &[]));
        assert!(!is_game("IsleCue.exe", "IsleCue.exe", &[]));
        assert!(!is_game("RustIsland.exe", "RustIsland.exe", &[]));
        assert!(!is_game("SmartIsland.exe", "SmartIsland.exe", &[]));
        assert!(is_game("mygame.exe", "", &["mygame.exe".into()]));
    }
    #[test]
    fn order_validation() {
        assert!(!valid_order(&[0, 0, 1, 2, 3, 4, 5]));
        assert_eq!(
            UiPrefs::decode(r#"{"order":[6,5,4,3,2,1,0],"language":"en"}"#).order,
            [6, 5, 4, 3, 2, 1, 0]
        );
        assert_eq!(
            UiPrefs::decode(r#"{"order":[6,6,4,3,2,1,0]}"#).order,
            DEFAULT_ORDER
        );
    }
}

#[cfg(test)]
#[test]
fn compact_devices_migrate() {
    assert_eq!(UiPrefs::decode("{}").compact_devices, [true; 3]);
    assert_eq!(
        UiPrefs::decode(r#"{"compact_devices":[false,true,false]}"#).compact_devices,
        [false, true, false]
    );
    assert_eq!(
        UiPrefs::decode(r#"{"compact_devices":[false]}"#).compact_devices,
        [true; 3]
    );
}
