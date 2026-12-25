// Names are display-only. The provider key, device kind and measured charge
// never depend on the custom text. No new hardware polling is necessary.
use std::collections::BTreeMap;
pub const MAX_NAMES: usize = 256;
pub const MAX_CHARS: usize = 60;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceReading {
    pub key: String,
    pub name: String,
    pub value: String,
    pub via: String,
    pub connected: bool,
}
impl DeviceReading {
    pub fn stale(mut self) -> Self {
        if self.value != "—" && !self.value.starts_with('~') {
            self.value = format!("~{}", self.value);
        }
        self
    }
    pub fn has_value(&self) -> bool {
        !self.value.is_empty() && self.value != "—" && self.value != "Нет данных"
    }
}
fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 512 && !key.chars().any(char::is_control)
}
fn clean_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_CHARS || name.chars().any(char::is_control) {
        None
    } else {
        Some(name.to_owned())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceNames {
    values: BTreeMap<String, String>,
}
impl DeviceNames {
    pub fn decode(text: &str) -> Self {
        let raw: BTreeMap<String, String> = serde_json::from_str(text).unwrap_or_default();
        Self {
            values: raw
                .into_iter()
                .filter_map(|(k, v)| {
                    if valid_key(&k) {
                        clean_name(&v).map(|n| (k, n))
                    } else {
                        None
                    }
                })
                .take(MAX_NAMES)
                .collect(),
        }
    }
    pub fn encode(&self) -> String {
        serde_json::to_string_pretty(&self.values).unwrap_or_else(|_| "{}".into())
    }
    pub fn load() -> Self {
        std::fs::read_to_string(crate::preferences::config_path("device-names.json"))
            .ok()
            .map(|s| Self::decode(&s))
            .unwrap_or_default()
    }
    pub fn custom(&self, key: &str) -> Option<&str> {
        self.values.get(key).map(String::as_str)
    }
    pub fn display<'a>(&'a self, row: &'a DeviceReading) -> &'a str {
        self.custom(&row.key).unwrap_or(&row.name)
    }
    pub fn display_ui<'a>(&'a self, row: &'a DeviceReading) -> std::borrow::Cow<'a, str> {
        match self.custom(&row.key) {
            Some(name) => std::borrow::Cow::Borrowed(name),
            None => crate::locale::device_label(&row.name),
        }
    }
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        if !valid_key(key) || (!self.values.contains_key(key) && self.values.len() >= MAX_NAMES) {
            return false;
        }
        let Some(value) = clean_name(value) else {
            return false;
        };
        self.values.insert(key.to_owned(), value);
        true
    }
    pub fn reset(&mut self, key: &str) {
        self.values.remove(key);
    }
    pub fn save(&self) -> bool {
        crate::preferences::replace_file(
            &crate::preferences::config_path("device-names.json"),
            &self.encode(),
        )
        .is_ok()
    }
}
// Stable source keys preserve charge through model-name changes; identical
// displayed names never merge different provider identities.
pub fn merge(
    old: &[DeviceReading],
    fresh: Vec<DeviceReading>,
    keep_missing: bool,
) -> Vec<DeviceReading> {
    let mut out: Vec<DeviceReading> = Vec::new();
    for mut d in fresh.into_iter().take(128) {
        if !d.has_value() {
            if let Some(prev) = old
                .iter()
                .find(|o| !d.key.is_empty() && o.key == d.key && o.has_value())
            {
                d.value = prev.clone().stale().value;
            }
        }
        if !d.connected {
            d = d.stale();
        }
        if d.key.is_empty() || !out.iter().any(|o| o.key == d.key) {
            out.push(d)
        }
    }
    if keep_missing {
        for d in old.iter().filter(|d| d.has_value()) {
            if !out.iter().any(|o| o.key == d.key) {
                let mut d = d.clone().stale();
                d.connected = false;
                out.push(d)
            }
        }
    }
    out.truncate(128);
    out
}
pub fn bluetooth_key(id: &str) -> String {
    use sha2::{Digest, Sha256};
    if id.is_empty() {
        return String::new();
    }
    let normalized = id.to_ascii_lowercase();
    // Windows can expose a dual-mode device through both Bluetooth and BLE.
    // If the documented string contains a trailing remote MAC, key by that MAC;
    // otherwise use the full opaque Windows device ID, never a display name.
    let remote = normalized.rsplit_once('-').map(|(_, s)| s).filter(|s| {
        (normalized.starts_with("bluetooth#") || normalized.starts_with("bluetoothle#"))
            && s.len() == 17
            && s.bytes().enumerate().all(|(i, b)| {
                if i % 3 == 2 {
                    b == b':'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
    });
    let identity = remote.map(|v| format!("remote:{v}")).unwrap_or(normalized);
    format!("bt:{:x}", Sha256::digest(identity.as_bytes()))
}
pub fn vendor_readings(
    rows: &[serde_json::Value],
    now: u64,
    atk_alias: &str,
) -> Vec<DeviceReading> {
    rows.iter()
        .filter_map(|v| {
            let key = v["key"].as_str()?;
            let mut name = v["name"].as_str()?.to_owned();
            if key.is_empty()
                || name.is_empty()
                || v["kind"].as_str() == Some("gamepad")
                || key.starts_with("airpods:")
            {
                return None;
            }
            let connected = v["connected"].as_bool() == Some(true);
            let value = crate::metrics::batteryhub_rows(std::slice::from_ref(v), now)
                .into_iter()
                .next()
                .map(|(_, v)| v)
                .unwrap_or_else(|| "—".into());
            if !connected && value == "—" {
                return None;
            }
            if name.eq_ignore_ascii_case("ATK Mouse") && !atk_alias.is_empty() {
                name = atk_alias.to_owned();
            }
            Some(DeviceReading {
                key: format!("bh:{key}"),
                name,
                value,
                via: String::new(),
                connected,
            })
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn item(key: &str, name: &str, level: &str) -> DeviceReading {
        DeviceReading {
            key: key.into(),
            name: name.into(),
            value: level.into(),
            via: String::new(),
            connected: true,
        }
    }
    #[test]
    fn per_identity_and_persistence() {
        let mut n = DeviceNames::default();
        let a = item("bh:a", "LAMZU mouse", "79%");
        let b = item("bh:b", "LAMZU mouse", "22%");
        assert!(n.set(&a.key, "Atlantis OG V2"));
        assert_eq!(n.display(&a), "Atlantis OG V2");
        assert_eq!(n.display(&b), "LAMZU mouse");
        assert_eq!(a.value, "79%");
        assert_eq!(b.value, "22%");
        let mut n = DeviceNames::decode(&n.encode());
        assert_eq!(n.display(&a), "Atlantis OG V2");
        n.reset(&a.key);
        assert_eq!(n.display(&a), "LAMZU mouse");
    }
    #[test]
    fn invalid_aliases_and_distinct_bluetooth() {
        let mut n = DeviceNames::default();
        assert!(!n.set("", "X"));
        assert!(!n.set("a", " "));
        assert!(!n.set("a", "abc\nxyz"));
        assert!(!n.set("a", &"z".repeat(61)));
        assert_ne!(bluetooth_key("ID-1"), bluetooth_key("ID-2"));
        assert!(bluetooth_key("").is_empty());
        assert_eq!(
            bluetooth_key("Bluetooth#Bluetooth12:34:56:78:90:ab-10:20:30:40:50:60"),
            bluetooth_key("BluetoothLE#BluetoothLE12:34:56:78:90:ab-10:20:30:40:50:60")
        );
        assert_eq!(
            DeviceNames::decode(r#"{"key":"  My mouse  "}"#).custom("key"),
            Some("My mouse")
        );
    }
    #[test]
    fn readings_do_not_reassign_or_lose_charge() {
        let a = item("bh:a", "Receiver", "76%");
        let b = item("bh:b", "Receiver", "23%");
        let fresh = vec![
            item("bh:a", "LAMZU Maya", "—"),
            item("bh:b", "Receiver", "22%"),
        ];
        let v = merge(&[a, b], fresh, true);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "LAMZU Maya");
        assert_eq!(v[0].value, "~76%");
        assert_eq!(v[1].value, "22%");
        assert!(merge(&v, vec![], false).is_empty());
        assert_eq!(merge(&v, vec![], true).len(), 2);
    }
    #[test]
    fn vendor_rows_keep_both_same_model_keys() {
        let raw = serde_json::json!([{"key":"a","name":"LAMZU mouse","kind":"mouse","connected":true,"percent":85,"measuredAt":1000},{"key":"b","name":"LAMZU mouse","kind":"mouse","connected":true,"percent":20,"measuredAt":1000}]);
        let v = vendor_readings(raw.as_array().unwrap(), 1000, "");
        assert_eq!(v.len(), 2);
        assert_ne!(v[0].key, v[1].key);
        assert_eq!(v[0].value, "85%");
        assert_eq!(v[1].value, "20%");
    }
}

#[cfg(test)]
#[test]
fn custom_names_are_not_translated() {
    let reading = DeviceReading {
        key: "bt:test".into(),
        name: "Мышь".into(),
        ..Default::default()
    };
    let mut names = DeviceNames::default();
    crate::locale::set("en");
    assert_eq!(names.display_ui(&reading), "Mouse");
    assert!(names.set(&reading.key, "Мышь"));
    assert_eq!(names.display_ui(&reading), "Мышь");
    crate::locale::set("ru");
}
