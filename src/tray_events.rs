// Notification callbacks use the Windows Vista+ packed parameters, with
// a compatibility path for Shell versions that reject NOTIFYICON_VERSION_4.
pub const ICON_ID: u32 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Show,
    MenuAt(i32, i32),
    MenuCursor,
}
pub fn decode(v4: bool, wp: usize, lp: isize) -> Option<Event> {
    let event = if v4 {
        if (lp as u32 >> 16) != ICON_ID {
            return None;
        }
        lp as u32 & 0xffff
    } else {
        if wp as u32 != ICON_ID {
            return None;
        }
        lp as u32
    };
    match event {
        0x0400 | 0x0401 if v4 => Some(Event::Show),
        0x0202 => Some(Event::Show),
        0x007b if v4 => Some(Event::MenuAt(
            wp as u16 as i16 as i32,
            (wp >> 16) as u16 as i16 as i32,
        )),
        0x0205 if !v4 => Some(Event::MenuCursor),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version4_select_and_coordinates() {
        let params = |event: u32| ((ICON_ID << 16) | event) as isize;
        assert_eq!(decode(true, 0, params(0x0400)), Some(Event::Show));
        assert_eq!(decode(true, 0, params(0x0401)), Some(Event::Show));
        let xy = (((-18i16 as u16) as usize) << 16) | (-300i16 as u16) as usize;
        assert_eq!(
            decode(true, xy, params(0x007b)),
            Some(Event::MenuAt(-300, -18))
        );
        assert_eq!(decode(true, 0, params(0x0200)), None);
        assert_eq!(decode(true, 0, (2 << 16) | 0x0400), None);
    }
    #[test]
    fn legacy_and_other_icons() {
        assert_eq!(decode(false, 1, 0x0202), Some(Event::Show));
        assert_eq!(decode(false, 1, 0x0205), Some(Event::MenuCursor));
        assert_eq!(decode(false, 2, 0x0202), None);
        assert_eq!(decode(false, 1, 0x0200), None);
    }
}
