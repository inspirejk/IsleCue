// One native Windows notification-area icon, using the same embedded resource
// as Explorer. No helper process and no continuous tray animation.
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    mem::size_of,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
type H = *mut c_void;
const ICON_RESOURCE: usize = 101;
use crate::tray_events::{decode, Event, ICON_ID as ID};
pub const CALLBACK: u32 = 0x8000 + 41;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIM_SETFOCUS: u32 = 3;
const NIM_SETVERSION: u32 = 4;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_SHOWTIP: u32 = 0x80;
const NOTIFYICON_VERSION_4: u32 = 4;
const IMAGE_ICON: u32 = 1;
const LR_DEFAULTSIZE: u32 = 0x40;
const LR_SHARED: u32 = 0x8000;
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct NotifyIconData {
    size: u32,
    window: H,
    id: u32,
    flags: u32,
    callback: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid: [u8; 16],
    balloon: H,
}
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<NotifyIconData>() == 976);
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(message: u32, info: *mut NotifyIconData) -> i32;
}
#[link(name = "user32")]
extern "system" {
    fn LoadImageW(
        instance: H,
        name: *const u16,
        image_type: u32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> H;
    fn DestroyIcon(icon: H) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn ChangeWindowMessageFilterEx(
        window: H,
        message: u32,
        action: u32,
        change: *mut c_void,
    ) -> i32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(menu: H, flags: u32, id: usize, name: *const u16) -> i32;
    fn DestroyMenu(menu: H) -> i32;
    fn TrackPopupMenu(
        menu: H,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        window: H,
        rect: *const c_void,
    ) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn SetForegroundWindow(window: H) -> i32;
    fn PostMessageW(window: H, message: u32, wp: usize, lp: isize) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub unsafe fn window_icon(instance: H) -> H {
    LoadImageW(
        instance,
        ICON_RESOURCE as *const u16,
        IMAGE_ICON,
        0,
        0,
        LR_DEFAULTSIZE | LR_SHARED,
    )
}

struct Tray {
    window: H,
    instance: H,
    icon: H,
    added: bool,
    v4: bool,
    created: u32,
    retry: Instant,
}
thread_local! {
    static TRAY:RefCell<Option<Tray>>=const{RefCell::new(None)};
    static MENU_OPEN:Cell<bool>=const{Cell::new(false)};
}
impl Tray {
    fn data(&self) -> NotifyIconData {
        // All fields are integral, pointers or integer arrays.
        let mut d: NotifyIconData = unsafe { std::mem::zeroed() };
        d.size = size_of::<NotifyIconData>() as u32;
        d.window = self.window;
        d.id = ID;
        d.callback = CALLBACK;
        d.icon = self.icon;
        d.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        for (to, from) in d.tip.iter_mut().zip("IsleCue".encode_utf16()) {
            *to = from;
        }
        d
    }
    unsafe fn install(&mut self, reload: bool) {
        self.retry = Instant::now() + Duration::from_secs(5);
        let old = self.icon;
        if reload || old.is_null() {
            let fresh = LoadImageW(
                self.instance,
                ICON_RESOURCE as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(49).max(16),
                GetSystemMetrics(50).max(16),
                0,
            );
            if !fresh.is_null() {
                self.icon = fresh;
            }
        }
        if self.icon.is_null() {
            return;
        }
        let mut d = self.data();
        // Explorer may already have the icon after a DPI/taskbar broadcast.
        self.added =
            Shell_NotifyIconW(NIM_ADD, &mut d) != 0 || Shell_NotifyIconW(NIM_MODIFY, &mut d) != 0;
        if self.added {
            d.version = NOTIFYICON_VERSION_4;
            self.v4 = Shell_NotifyIconW(NIM_SETVERSION, &mut d) != 0;
            if old != self.icon && !old.is_null() {
                DestroyIcon(old);
            }
        } else if old != self.icon && !old.is_null() {
            // The old icon may still be referenced by Explorer.
            DestroyIcon(self.icon);
            self.icon = old;
        }
    }
    unsafe fn remove(&mut self) {
        let mut d = self.data();
        let _ = Shell_NotifyIconW(NIM_DELETE, &mut d);
        if !self.icon.is_null() {
            DestroyIcon(self.icon);
            self.icon = null_mut();
        }
        self.added = false;
    }
}
pub unsafe fn init(window: H, instance: H) {
    let created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
    // The island uses an elevated process for ETW FPS. Permit only these two
    // shell messages on its window; no process-wide change to UIPI or UAC.
    let _ = ChangeWindowMessageFilterEx(window, CALLBACK, 1, null_mut());
    if created != 0 {
        let _ = ChangeWindowMessageFilterEx(window, created, 1, null_mut());
    }
    TRAY.with(|slot| {
        let mut slot = slot.borrow_mut();
        let mut tray = Tray {
            window,
            instance,
            icon: null_mut(),
            added: false,
            v4: false,
            created,
            retry: Instant::now(),
        };
        tray.install(true);
        *slot = Some(tray);
    });
}
pub unsafe fn retry_if_needed() {
    TRAY.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut() {
            if let Some(tray) = slot.as_mut() {
                if !tray.added && Instant::now() >= tray.retry {
                    tray.install(false);
                }
            }
        }
    });
}
pub unsafe fn shutdown() {
    TRAY.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut() {
            if let Some(mut tray) = slot.take() {
                tray.remove();
            }
        }
    });
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Show,
    Hide,
    Exit,
}

pub unsafe fn handle(
    window: H,
    message: u32,
    wp: usize,
    lp: isize,
    english: bool,
    hidden: bool,
) -> Option<Action> {
    if message != CALLBACK {
        let restore = TRAY.with(|slot| {
            let Ok(mut slot) = slot.try_borrow_mut() else {
                return false;
            };
            let Some(tray) = slot.as_mut() else {
                return false;
            };
            if tray.created != 0 && message == tray.created {
                tray.install(true);
                true
            } else {
                false
            }
        });
        return restore.then_some(Action::None);
    }
    let v4 = TRAY.with(|slot| {
        slot.try_borrow()
            .ok()
            .and_then(|s| s.as_ref().map(|t| t.v4))
    });
    let Some(v4) = v4 else {
        return Some(Action::None);
    };
    match decode(v4, wp, lp) {
        Some(Event::Show) => Some(Action::Show),
        Some(Event::MenuAt(x, y)) => Some(menu(window, x, y, english, hidden)),
        Some(Event::MenuCursor) => {
            let mut p = Point { x: 0, y: 0 };
            if GetCursorPos(&mut p) == 0 {
                return Some(Action::None);
            }
            Some(menu(window, p.x, p.y, english, hidden))
        }
        None => Some(Action::None),
    }
}
unsafe fn menu(window: H, mut x: i32, mut y: i32, english: bool, hidden: bool) -> Action {
    if MENU_OPEN.with(|v| v.replace(true)) {
        return Action::None;
    }
    if x == -1 && y == -1 {
        let mut p = Point { x: 0, y: 0 };
        if GetCursorPos(&mut p) != 0 {
            x = p.x;
            y = p.y;
        }
    }
    let menu = CreatePopupMenu();
    if menu.is_null() {
        MENU_OPEN.with(|v| v.set(false));
        return Action::None;
    }
    let show = if english {
        "Show island"
    } else {
        "Показать островок"
    };
    let hide = if english {
        "Hide island"
    } else {
        "Скрыть островок"
    };
    let exit = if english {
        "Exit IsleCue"
    } else {
        "Выйти из IsleCue"
    };
    let _ = AppendMenuW(menu, 0, 1, wide(show).as_ptr());
    if !hidden {
        let _ = AppendMenuW(menu, 0, 2, wide(hide).as_ptr());
    }
    let _ = AppendMenuW(menu, 0x0800, 0, null());
    let _ = AppendMenuW(menu, 0, 3, wide(exit).as_ptr());
    let _ = SetForegroundWindow(window);
    let command = TrackPopupMenu(menu, 0x0002 | 0x0080 | 0x0100, x, y, 0, window, null());
    let _ = PostMessageW(window, 0, 0, 0);
    DestroyMenu(menu);
    // Restore keyboard focus to the notification area if the menu was dismissed.
    TRAY.with(|s| {
        if let Ok(s) = s.try_borrow() {
            if let Some(t) = s.as_ref() {
                let mut d = t.data();
                let _ = Shell_NotifyIconW(NIM_SETFOCUS, &mut d);
            }
        }
    });
    MENU_OPEN.with(|v| v.set(false));
    match command {
        1 => Action::Show,
        2 => Action::Hide,
        3 => Action::Exit,
        _ => Action::None,
    }
}
