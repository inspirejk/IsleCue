// Native replacement for bridge.ps1. Only connected Bluetooth devices; no
// discovery inquiry, pairing, driver install, or changes to firmware/settings.
use crate::native::Stats;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{RuntimeType, HSTRING},
    Devices::{
        Bluetooth::{
            BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice,
            GenericAttributeProfile::{
                GattCharacteristicUuids, GattCommunicationStatus, GattServiceUuids,
            },
        },
        Enumeration::DeviceInformation,
    },
    Foundation::{AsyncStatus, IAsyncOperation},
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};
fn bounded<T: RuntimeType + 'static>(op: IAsyncOperation<T>, limit: Duration) -> Option<T> {
    let start = Instant::now();
    loop {
        match op.Status().ok()? {
            AsyncStatus::Completed => return op.GetResults().ok(),
            AsyncStatus::Started if start.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(25))
            }
            AsyncStatus::Started => {
                let _ = op.Cancel();
                return None;
            }
            _ => return None,
        }
    }
}
const TIMEOUT: Duration = Duration::from_millis(3500);
fn gatt(id: &HSTRING) -> Option<u8> {
    let dev = bounded(BluetoothLEDevice::FromIdAsync(id).ok()?, TIMEOUT)?;
    let value = (|| {
        if dev.ConnectionStatus().ok()? != BluetoothConnectionStatus::Connected {
            return None;
        }
        let r = bounded(
            dev.GetGattServicesForUuidWithCacheModeAsync(
                GattServiceUuids::Battery().ok()?,
                BluetoothCacheMode::Cached,
            )
            .ok()?,
            TIMEOUT,
        )?;
        if r.Status().ok()? != GattCommunicationStatus::Success {
            return None;
        }
        let svc = r.Services().ok()?.GetAt(0).ok()?;
        let value = (|| {
            let r = bounded(
                svc.GetCharacteristicsForUuidWithCacheModeAsync(
                    GattCharacteristicUuids::BatteryLevel().ok()?,
                    BluetoothCacheMode::Cached,
                )
                .ok()?,
                TIMEOUT,
            )?;
            if r.Status().ok()? != GattCommunicationStatus::Success {
                return None;
            }
            let ch = r.Characteristics().ok()?.GetAt(0).ok()?;
            let r = bounded(
                ch.ReadValueWithCacheModeAsync(BluetoothCacheMode::Cached)
                    .ok()?,
                TIMEOUT,
            )?;
            if r.Status().ok()? != GattCommunicationStatus::Success {
                return None;
            }
            let value = DataReader::FromBuffer(&r.Value().ok()?)
                .ok()?
                .ReadByte()
                .ok()?;
            (value <= 100).then_some(value)
        })();
        let _ = svc.Close();
        value
    })();
    let _ = dev.Close();
    value
}
fn scan() -> (Vec<(String, String, Option<HSTRING>)>, bool) {
    let mut rows: Vec<(String, String, Option<HSTRING>)> = vec![];
    let mut complete = true;
    for le in [true, false] {
        let result = (|| {
            let status = BluetoothConnectionStatus::Connected;
            let selector = if le {
                BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(status)
            } else {
                BluetoothDevice::GetDeviceSelectorFromConnectionStatus(status)
            }
            .ok()?;
            let list = bounded(
                DeviceInformation::FindAllAsyncAqsFilter(&selector).ok()?,
                TIMEOUT,
            )?;
            let n = list.Size().ok()?.min(32);
            for i in 0..n {
                let Ok(d) = list.GetAt(i) else { continue };
                let name = d.Name().map(|v| v.to_string_lossy()).unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let id = d.Id().ok();
                let key = id
                    .as_ref()
                    .map(|id| crate::device_names::bluetooth_key(&id.to_string_lossy()))
                    .unwrap_or_default();
                if rows.iter().any(|(n, k, _)| {
                    (!key.is_empty() && k == &key)
                        || (key.is_empty() && n.eq_ignore_ascii_case(&name))
                }) {
                    continue;
                }
                rows.push((name, key, if le { id } else { None }));
            }
            Some(())
        })();
        if result.is_none() {
            complete = false;
        }
    }
    (rows, complete)
}
pub fn start(stats: Arc<Mutex<Stats>>, vendor_enabled: bool) {
    std::thread::spawn(move || {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        let mut last_gatt = None;
        loop {
            let begin = Instant::now();
            let (devices, complete) = scan();
            // Publish presence immediately; the optional GATT read is slower and must not
            // cause unrelated devices to disappear.
            let mut names: Vec<(String, String)> = Vec::new();
            for (n, _, _) in &devices {
                if !names.iter().any(|(x, _)| x.eq_ignore_ascii_case(n)) {
                    names.push((n.clone(), "—".into()));
                }
            }
            let keyed = devices
                .iter()
                .map(|(n, k, _)| crate::device_names::DeviceReading {
                    key: k.clone(),
                    name: n.clone(),
                    value: "—".into(),
                    via: String::new(),
                    connected: true,
                })
                .collect();
            if let Ok(mut s) = stats.lock() {
                s.bluetooth = crate::metrics::merge_bluetooth(&s.bluetooth, names, complete);
                s.bluetooth_named =
                    crate::device_names::merge(&s.bluetooth_named, keyed, !complete);
            }
            if !vendor_enabled
                && last_gatt.is_none_or(|t: Instant| t.elapsed() >= Duration::from_secs(30))
            {
                last_gatt = Some(begin);
                for (name, key, id) in devices.iter().filter(|(_, _, id)| id.is_some()).take(12) {
                    if let Some(p) = id.as_ref().and_then(gatt) {
                        if let Ok(mut s) = stats.lock() {
                            if let Some(row) = s
                                .bluetooth
                                .iter_mut()
                                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                            {
                                row.1 = format!("{p}%");
                            }
                            if let Some(row) = s.bluetooth_named.iter_mut().find(|r| r.key == *key)
                            {
                                row.value = format!("{p}%");
                            }
                        }
                    }
                }
            }
            std::thread::sleep(
                Duration::from_secs(5)
                    .saturating_sub(begin.elapsed())
                    .max(Duration::from_millis(500)),
            );
        }
    });
}
