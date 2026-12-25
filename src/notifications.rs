// Opt-in Windows notification listener. No token, no message history on disk.
use crate::native::Stats;
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use windows::{
    core::HSTRING,
    Foundation::{AsyncStatus, IAsyncOperation},
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
    UI::Notifications::{Management::*, NotificationKinds},
};
static ENABLED: AtomicBool = AtomicBool::new(false);
thread_local! {static REQUEST:RefCell<Option<IAsyncOperation<UserNotificationListenerAccessStatus>>>=const{RefCell::new(None)};}
pub fn request(stats: &Arc<Mutex<Stats>>) {
    if ENABLED.swap(true, Ordering::AcqRel) {
        ENABLED.store(false, Ordering::Release);
        if let Ok(mut a) = stats.lock() {
            a.notifications.clear();
            a.notify_status = "Уведомления отключены".into();
        }
        REQUEST.with(|r| {
            r.borrow_mut().take();
        });
        return;
    }
    match UserNotificationListener::Current().and_then(|l| l.RequestAccessAsync()) {
        Ok(op) => {
            REQUEST.with(|r| *r.borrow_mut() = Some(op));
            if let Ok(mut a) = stats.lock() {
                a.notify_status = "Ожидается разрешение Windows…".into();
            }
        }
        Err(_) => {
            ENABLED.store(false, Ordering::Release);
            if let Ok(mut a) = stats.lock() {
                a.notify_status = "Windows требует регистрацию/пакет MSIX".into();
            }
        }
    }
}
pub fn tick(stats: &Arc<Mutex<Stats>>) {
    REQUEST.with(|r| {
        let mut r = r.borrow_mut();
        if let Some(op) = r.as_ref() {
            if op.Status().ok() == Some(AsyncStatus::Started) {
                return;
            }
            let allowed =
                op.GetResults().ok() == Some(UserNotificationListenerAccessStatus::Allowed);
            *r = None;
            if !allowed {
                ENABLED.store(false, Ordering::Release);
                if let Ok(mut a) = stats.lock() {
                    a.notifications.clear();
                    a.notify_status = "Нет разрешения Windows / требуется MSIX".into();
                }
            }
        }
    });
}
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Acquire)
}
pub fn start(stats: Arc<Mutex<Stats>>) {
    std::thread::spawn(move || {
        if unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_err() {
            return;
        }
        loop {
            if enabled() {
                let listener = UserNotificationListener::Current();
                if let Ok(l) = listener {
                    if l.GetAccessStatus().ok()
                        == Some(UserNotificationListenerAccessStatus::Allowed)
                    {
                        let res = l
                            .GetNotificationsAsync(NotificationKinds::Toast)
                            .and_then(|o| o.get());
                        if let Ok(list) = res {
                            let mut rows = Vec::new();
                            for n in list {
                                let Ok(app) = n.AppInfo() else { continue };
                                let id = app
                                    .AppUserModelId()
                                    .map(|s| s.to_string_lossy().to_ascii_lowercase())
                                    .unwrap_or_default();
                                let display = app
                                    .DisplayInfo()
                                    .and_then(|i| i.DisplayName())
                                    .map(|s| s.to_string_lossy())
                                    .unwrap_or_default();
                                let Some(name) = crate::metrics::notification_app(&display, &id)
                                else {
                                    continue;
                                };
                                let result = n
                                    .Notification()
                                    .and_then(|x| x.Visual())
                                    .and_then(|v| v.GetBinding(&HSTRING::from("ToastGeneric")))
                                    .and_then(|b| b.GetTextElements());
                                if let Ok(texts) = result {
                                    let msg = texts
                                        .into_iter()
                                        .filter_map(|t| t.Text().ok())
                                        .map(|t| t.to_string_lossy())
                                        .collect::<Vec<_>>()
                                        .join(" · ");
                                    if !msg.is_empty() {
                                        rows.push((
                                            n.CreationTime().map(|t| t.UniversalTime).unwrap_or(0),
                                            name.to_owned(),
                                            msg.chars().take(220).collect::<String>(),
                                        ));
                                    }
                                }
                            }
                            rows.sort_by_key(|r| std::cmp::Reverse(r.0));
                            rows.truncate(3);
                            if enabled() {
                                if let Ok(mut a) = stats.lock() {
                                    a.notifications =
                                        rows.into_iter().map(|(_, n, t)| (n, t)).collect();
                                    a.notify_status = "Уведомления Windows подключены".into();
                                }
                            }
                        } else if let Ok(mut a) = stats.lock() {
                            a.notifications.clear();
                            a.notify_status = "Ошибка чтения уведомлений Windows".into();
                        }
                    } else if let Ok(mut a) = stats.lock() {
                        a.notifications.clear();
                        a.notify_status = "Нет разрешения Windows / требуется MSIX".into();
                    }
                } else if let Ok(mut a) = stats.lock() {
                    a.notifications.clear();
                    a.notify_status = "Нет идентификатора пакета Windows".into();
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
