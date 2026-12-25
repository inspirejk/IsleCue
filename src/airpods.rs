// Public Apple proximity-pairing BLE advertisements: company 0x004c, type 0x07.
// No pairing, connection, proprietary driver or encrypted payload decoding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub model: u16,
    pub levels: [Option<u8>; 3],
    pub charging: [bool; 3],
}
pub fn name(id: u16) -> Option<&'static str> {
    Some(match id {
        0x0220 => "AirPods 1",
        0x0f20 => "AirPods 2",
        0x1320 => "AirPods 3",
        0x1920 => "AirPods 4",
        0x1b20 => "AirPods 4 ANC",
        0x3620 | 0x3720 => "AirPods 5",
        0x3020 | 0x3220 => "AirPods 5 Wireless",
        0x0e20 => "AirPods Pro",
        0x1420 => "AirPods Pro 2",
        0x2420 => "AirPods Pro 2 USB-C",
        0x2720 => "AirPods Pro 3",
        0x0a20 => "AirPods Max",
        0x1f20 => "AirPods Max USB-C",
        0x2d20 => "AirPods Max 2",
        _ => return None,
    })
}
fn percent(n: u8) -> Option<u8> {
    (n <= 10).then_some(n * 10)
}
pub fn parse(b: &[u8]) -> Option<Reading> {
    if b.len() != 27 || b[0] != 7 || b[1] != 25 || b[2] == 0 {
        return None;
    }
    let model = u16::from_be_bytes([b[3], b[4]]);
    name(model)?;
    let swap = b[5] & 32 != 0;
    let hi = b[6] >> 4;
    let lo = b[6] & 15;
    let (left, right) = if swap { (lo, hi) } else { (hi, lo) };
    let mut result = Reading {
        model,
        levels: [percent(left), percent(right), percent(b[7] & 15)],
        charging: [
            b[7] & (if swap { 16 } else { 32 }) != 0,
            b[7] & (if swap { 32 } else { 16 }) != 0,
            b[7] & 64 != 0,
        ],
    };
    if matches!(model, 0x0a20 | 0x1f20 | 0x2d20) {
        result.levels = [percent(lo), None, None];
        result.charging = [b[7] & 16 != 0, false, false];
    }
    result.levels.iter().any(Option::is_some).then_some(result)
}
impl Reading {
    pub fn minimum(&self) -> Option<u32> {
        self.levels[..2]
            .iter()
            .flatten()
            .min()
            .map(|v| u32::from(*v))
    }
    pub fn label(&self) -> String {
        let level = |i: usize| {
            self.levels[i]
                .map(|v| format!("{v}%{}", if self.charging[i] { "⚡" } else { "" }))
                .unwrap_or("—".into())
        };
        if matches!(self.model, 0x0a20 | 0x1f20 | 0x2d20) {
            format!("~{}", level(0))
        } else {
            format!("~L{} R{} C{}", level(0), level(1), level(2))
        }
    }
}
#[cfg(windows)]
mod monitor {
    use super::*;
    use crate::native::Stats;
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
        time::{Duration, Instant},
    };
    use windows::{
        Devices::Bluetooth::Advertisement::*,
        Foundation::TypedEventHandler,
        Storage::Streams::{Buffer, DataReader},
        Win32::Devices::Bluetooth::*,
        Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
    };
    // Classic connected devices are queried from cached Windows state, never initiating inquiry.
    fn connected() -> Vec<(u64, String)> {
        unsafe {
            let q = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnConnected: true.into(),
                ..Default::default()
            };
            let mut item = BLUETOOTH_DEVICE_INFO {
                dwSize: std::mem::size_of::<BLUETOOTH_DEVICE_INFO>() as u32,
                ..Default::default()
            };
            let Ok(h) = BluetoothFindFirstDevice(&q, &mut item) else {
                return vec![];
            };
            let mut rows = vec![];
            loop {
                if item.fConnected.as_bool() {
                    let n = item
                        .szName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(item.szName.len());
                    let name = String::from_utf16_lossy(&item.szName[..n]);
                    if name.to_lowercase().contains("airpods") {
                        rows.push((item.Address.Anonymous.ullLong, name));
                    }
                }
                if BluetoothFindNextDevice(h, &mut item).is_err() {
                    break;
                }
            }
            let _ = BluetoothFindDeviceClose(h);
            rows
        }
    }
    pub fn start(stats: Arc<Mutex<Stats>>) {
        std::thread::spawn(move || {
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let seen = Arc::new(Mutex::new(HashMap::<u64, (Reading, Instant)>::new()));
            loop {
                let mut paired = connected();
                if let Ok(mut a) = stats.lock() {
                    a.airpods_connected = paired.iter().map(|(_, n)| n.clone()).collect();
                }
                if paired.is_empty() {
                    if let Ok(mut a) = stats.lock() {
                        a.airpods.clear();
                    }
                    if let Ok(mut d) = seen.lock() {
                        d.clear();
                    }
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
                let Ok(w) = BluetoothLEAdvertisementWatcher::new() else {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                };
                let Ok(filter) = w.AdvertisementFilter() else {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                };
                let Ok(ad) = filter.Advertisement() else {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                };
                let Ok(md) = BluetoothLEManufacturerData::new() else {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                };
                let _ = md.SetCompanyId(0x004c);
                if let Ok(buf) = Buffer::Create(0) {
                    let _ = md.SetData(&buf);
                }
                if ad.ManufacturerData().and_then(|x| x.Append(&md)).is_err() {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                }
                let _ = w.SetScanningMode(BluetoothLEScanningMode::Passive);
                let data = seen.clone();
                let event = TypedEventHandler::<
                    BluetoothLEAdvertisementWatcher,
                    BluetoothLEAdvertisementReceivedEventArgs,
                >::new(move |_, args| {
                    if let Some(args) = args {
                        if args.RawSignalStrengthInDBm().unwrap_or(-127) < -75 {
                            return Ok(());
                        }
                        if let (Ok(addr), Ok(ad)) = (args.BluetoothAddress(), args.Advertisement())
                        {
                            if let Ok(list) = ad.GetManufacturerDataByCompanyId(0x004c) {
                                for i in 0..list.Size().unwrap_or(0).min(8) {
                                    if let Some(r) = (|| {
                                        let buf = list.GetAt(i).ok()?.Data().ok()?;
                                        if buf.Length().ok()? != 27 {
                                            return None;
                                        }
                                        let rd = DataReader::FromBuffer(&buf).ok()?;
                                        let mut bytes = [0; 27];
                                        rd.ReadBytes(&mut bytes).ok()?;
                                        parse(&bytes)
                                    })() {
                                        if let Ok(mut d) = data.lock() {
                                            if d.len() < 64 || d.contains_key(&addr) {
                                                d.insert(addr, (r, Instant::now()));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Ok(())
                });
                let Ok(token) = w.Received(&event) else {
                    std::thread::sleep(Duration::from_secs(15));
                    continue;
                };
                if w.Start().is_ok() {
                    loop {
                        std::thread::sleep(Duration::from_secs(5));
                        paired = connected();
                        if paired.is_empty() {
                            break;
                        }
                        if w.Status().ok() != Some(BluetoothLEAdvertisementWatcherStatus::Started) {
                            break;
                        }
                        if let Ok(mut d) = seen.lock() {
                            d.retain(|addr, (_, t)| {
                                paired.iter().any(|(a, _)| a == addr)
                                    || t.elapsed() < Duration::from_secs(120)
                            });
                            let mut rows = Vec::new();
                            // Only address equality proves association. Randomized advertisements are shown
                            // separately as nearby estimates, never used to claim a connected device's battery.
                            for (addr, n) in &paired {
                                if let Some((r, _)) = d.get(addr) {
                                    rows.push((n.clone(), r.label(), r.minimum(), true));
                                }
                            }
                            let mut nearby = d
                                .iter()
                                .filter(|(addr, _)| !paired.iter().any(|(a, _)| a == *addr))
                                .collect::<Vec<_>>();
                            nearby.sort_by_key(|(_, (_, t))| std::cmp::Reverse(*t));
                            for (_, (r, _)) in nearby.into_iter().take(3) {
                                let n = format!("{} (BLE)", name(r.model).unwrap_or("AirPods"));
                                if !rows.iter().any(|(old, _, _, _)| old == &n) {
                                    rows.push((n, r.label(), None, false));
                                }
                            }
                            if let Ok(mut a) = stats.lock() {
                                a.airpods = rows;
                                a.airpods_connected =
                                    paired.iter().map(|(_, n)| n.clone()).collect();
                            }
                        }
                    }
                }
                let _ = w.Stop();
                let _ = w.RemoveReceived(token);
                std::thread::sleep(Duration::from_secs(1));
            }
        });
    }
}
#[cfg(windows)]
pub use monitor::start;
#[cfg(test)]
mod tests {
    use super::*;
    fn packet(id: u16) -> [u8; 27] {
        let mut p = [0; 27];
        p[..8].copy_from_slice(&[7, 25, 1, (id >> 8) as u8, id as u8, 32, 0x87, 0x59]);
        p
    }
    #[test]
    fn buds() {
        for id in [
            0x1320, 0x1920, 0x1b20, 0x0e20, 0x1420, 0x2420, 0x2720, 0x3620, 0x3720, 0x3020, 0x3220,
        ] {
            let r = parse(&packet(id)).unwrap();
            assert_eq!(r.levels, [Some(70), Some(80), Some(90)]);
            assert_eq!(r.minimum(), Some(70));
            assert_eq!(r.charging, [true, false, true]);
        }
    }
    #[test]
    fn max_single() {
        for id in [0x0a20, 0x1f20, 0x2d20] {
            let r = parse(&packet(id)).unwrap();
            assert_eq!(r.levels, [Some(70), None, None]);
            assert_eq!(r.minimum(), Some(70));
        }
    }
    #[test]
    fn invalid() {
        let mut p = packet(0x2720);
        p[6] = 255;
        p[7] = 255;
        assert!(parse(&p).is_none());
        assert!(parse(&packet(0x9999)).is_none());
        assert!(parse(&p[..20]).is_none());
        p = packet(0x2720);
        p[2] = 0;
        assert!(parse(&p).is_none());
    }
}
