use crate::native::Stats;
use batteryhub::{DeviceKind, DeviceStatus};
use serde_json::{json, Value};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
fn kind(k: DeviceKind) -> &'static str {
    match k {
        DeviceKind::Mouse => "mouse",
        DeviceKind::Headset | DeviceKind::Earbuds => "headset",
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Gamepad => "gamepad",
        DeviceKind::Phone => "phone",
        _ => "other",
    }
}
fn row(d: &DeviceStatus) -> Value {
    json!({"key":d.key,"name":d.name,"via":d.via,"kind":kind(d.kind),"percent":d.percent,"level":d.level_text,"asleep":d.asleep,"charging":d.charging,"connected":d.connected,"measuredAt":d.measured_at})
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn publish(
    stats: &Arc<Mutex<Stats>>,
    alias: &str,
    lamzu_alias: &str,
    devices: Vec<DeviceStatus>,
    names: &mut std::collections::HashMap<String, String>,
) {
    let mut rows: Vec<_> = devices.iter().map(row).collect();
    crate::metrics::apply_lamzu_alias(&mut rows, lamzu_alias);
    // If a receiver's identity is clarified, retire only its previous label,
    // not the cached charge from a different still-present mouse.
    let mut retired = Vec::new();
    for v in &rows {
        let (Some(key), Some(name)) = (v["key"].as_str(), v["name"].as_str()) else {
            continue;
        };
        if !name.starts_with("LAMZU ") || v["connected"].as_bool() != Some(true) {
            continue;
        }
        if let Some(old) = names.insert(key.to_owned(), name.to_owned()) {
            if old != name {
                retired.push(old);
            }
        }
    }
    if names.len() > 256 {
        names.clear();
    }
    retired.retain(|old| {
        !rows
            .iter()
            .any(|v| v["name"].as_str() == Some(old.as_str()))
    });

    let t = now();
    let pads = crate::metrics::controller_batteries_rows(&rows, t);
    let mut charges = crate::metrics::batteryhub_rows(&rows, t);
    let mut named = crate::device_names::vendor_readings(&rows, t, alias);
    // The upstream AirPods driver matches connected Apple devices by product ID and
    // proximity. BLE reports estimates, not exact individual-device measurements.
    let mut pods = Vec::new();
    let mut pod_names = Vec::new();
    for d in &devices {
        if !d.connected || !d.key.starts_with("airpods:") {
            continue;
        }
        let valid = (0..=100).contains(&d.percent);
        let uncertain = d
            .key
            .split(':')
            .nth(1)
            .is_none_or(|id| id == "0000" || id == "0");
        let matched = !uncertain;
        if matched {
            pod_names.push(d.name.clone());
        }
        if d.detail.is_empty() && !valid {
            continue;
        }
        let text = if !d.detail.is_empty() {
            format!("~{}", d.detail.replace("case ", "C "))
        } else {
            format!("~{}%{}", d.percent, if d.charging { " ⚡" } else { "" })
        };
        if matched {
            named.push(crate::device_names::DeviceReading {
                key: format!("bh:{}", d.key),
                name: d.name.clone(),
                value: text.clone(),
                via: String::new(),
                connected: true,
            });
        }
        pods.push((
            if matched {
                d.name.clone()
            } else {
                format!("{} (BLE)", d.name)
            },
            text,
            if valid && matched {
                Some(d.percent as u32)
            } else {
                None
            },
            matched,
        ));
        charges.retain(|(n, _)| !n.eq_ignore_ascii_case(&d.name));
    }
    if let Ok(mut s) = stats.lock() {
        let mut presence = crate::metrics::connected_devices_rows(&rows, &s.connected_devices);
        // Ambiguous Apple BLE broadcasts must not populate the compact charge ring.
        for d in &mut presence {
            if d.key.starts_with("airpods:0000:") {
                d.percent = None;
            }
        }
        s.connected_devices = presence;
        s.presence_known = true;
        s.peripherals.retain(|(n, _)| !retired.contains(n));
        s.peripherals = crate::metrics::merge_batteries(&s.peripherals, charges, alias);
        s.named_peripherals = crate::device_names::merge(&s.named_peripherals, named, true);
        s.gamepads = crate::metrics::merge_gamepads(&s.gamepads, pads);
        // Keep last known paired breakdown when the next poll has no new reading,
        // only while the native Windows enumeration still shows the connection.
        for (n, v, p, matched) in &s.airpods {
            if *matched
                && s.bluetooth
                    .iter()
                    .any(|(name, _)| name.eq_ignore_ascii_case(n))
                && !pods
                    .iter()
                    .any(|(name, _, _, _)| name.eq_ignore_ascii_case(n))
            {
                pods.push((n.clone(), v.clone(), *p, true));
                pod_names.push(n.clone());
            }
        }
        s.airpods = pods;
        s.airpods_connected = pod_names;
        s.battery_status.clear();
        s.battery_poll_at = Some(Instant::now());
    }
}
fn mark_stale(s: &mut Stats, alias: &str) {
    s.peripherals = crate::metrics::merge_batteries(&s.peripherals, vec![], alias);
    s.named_peripherals = crate::device_names::merge(&s.named_peripherals, vec![], true);
    for p in &mut s.gamepads {
        p.stale = true;
        if !p.value.starts_with('~') {
            p.value = format!("~{}", p.value);
        }
    }
    s.battery_status = "Модуль заряда: нет новых данных".into();
}
fn stale(stats: &Arc<Mutex<Stats>>, alias: &str) {
    if let Ok(mut s) = stats.lock() {
        mark_stale(&mut s, alias);
    }
}
pub fn check_health(stats: &Arc<Mutex<Stats>>) {
    if let Ok(mut s) = stats.lock() {
        if s.battery_poll_at
            .is_some_and(|t| t.elapsed() > Duration::from_secs(45))
            && s.battery_status.is_empty()
        {
            mark_stale(&mut s, "");
        }
    }
}
pub fn start(stats: Arc<Mutex<Stats>>, alias: String, lamzu_alias: String) {
    if let Ok(mut s) = stats.lock() {
        s.battery_poll_at = Some(Instant::now());
    }
    std::thread::spawn(move || {
        // Same low-priority behavior as the former external provider.
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn SetThreadPriority(thread: *mut std::ffi::c_void, priority: i32) -> i32;
        }
        unsafe {
            SetThreadPriority(GetCurrentThread(), -1);
        }
        batteryhub::i18n::set_language("en");
        let mut last_rescan = None;
        let mut names = std::collections::HashMap::new();
        loop {
            let start = Instant::now();
            // Keep vendor caches in the same thread and never overlap device polls.
            let rescan =
                last_rescan.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(60));
            if rescan {
                last_rescan = Some(start);
            }
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // Cached HID collections are re-enumerated automatically when interface paths change.
                // Refresh paired Bluetooth nodes every poll even when HID paths are unchanged.
                batteryhub::drivers::bluetooth::forget_paired();
                batteryhub::device::poll_devices(rescan)
            }));
            match result {
                Ok(devices) => publish(&stats, &alias, &lamzu_alias, devices, &mut names),
                Err(_) => {
                    let _ = std::panic::catch_unwind(batteryhub::ble::stop_watcher);
                    stale(&stats, &alias);
                }
            }
            std::thread::sleep(
                Duration::from_secs(5)
                    .saturating_sub(start.elapsed())
                    .max(Duration::from_millis(500)),
            );
        }
    });
}
