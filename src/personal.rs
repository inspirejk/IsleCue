// Local timer durations, editable fields and backward-compatible note records.
pub const MAX_SECONDS: u32 = 7 * 24 * 3600;
pub const MAX_NOTES: usize = 200;
pub fn duration(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let v = s
        .split(':')
        .map(|p| {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                None
            } else {
                p.parse::<u32>().ok()
            }
        })
        .collect::<Option<Vec<_>>>()?;
    let n = match v.as_slice() {
        [minutes] => minutes.checked_mul(60)?,
        [m, s] if *s < 60 => m.checked_mul(60)?.checked_add(*s)?,
        [h, m, s] if *m < 60 && *s < 60 => {
            h.checked_mul(3600)?.checked_add(m * 60)?.checked_add(*s)?
        }
        _ => return None,
    };
    (n > 0 && n <= MAX_SECONDS).then_some(n)
}
pub fn display_duration(n: u32) -> String {
    if n >= 3600 {
        format!("{:02}:{:02}:{:02}", n / 3600, n / 60 % 60, n % 60)
    } else {
        format!("{:02}:{:02}", n / 60, n % 60)
    }
}
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub done: bool,
    pub text: String,
    pub due: Option<u64>,
}
pub fn clean_text(v: &str) -> String {
    v.replace(['\r', '\n', '\t'], " ")
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect()
}
pub fn decode_notes(text: &str) -> Vec<Note> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.splitn(3, '\t');
            let done = it.next()? == "1";
            let text = clean_text(it.next()?);
            if text.trim().is_empty() {
                return None;
            }
            let due = it
                .next()
                .and_then(|t| t.parse::<u64>().ok())
                .filter(|v| *v > 0 && !done);
            Some(Note { done, text, due })
        })
        .take(MAX_NOTES)
        .collect()
}
pub fn encode_notes(notes: &[Note]) -> String {
    notes
        .iter()
        .map(|n| {
            format!(
                "{}\t{}\t{}",
                if n.done { 1 } else { 0 },
                clean_text(&n.text),
                n.due.unwrap_or(0)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn due_notes(notes: &mut [Note], now: u64) -> Vec<String> {
    let mut result = vec![];
    for note in notes {
        if !note.done && note.due.is_some_and(|t| t <= now) {
            note.due = None;
            result.push(note.text.clone());
        }
    }
    result
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Timer,
    Note,
    Delay,
    TranslateText,
    GameExe,
    DeviceName,
}
#[derive(Default)]
pub struct Editor {
    pub text: String,
    cursor: usize,
    anchor: Option<usize>,
    pub select_all: bool,
}
#[derive(Clone, Debug)]
pub struct VisualLine {
    pub start: usize,
    pub end: usize,
}
fn boundary(text: &str, offset: usize, col: usize, end: usize) -> usize {
    text[offset..end]
        .char_indices()
        .nth(col)
        .map(|(i, _)| offset + i)
        .unwrap_or(end)
}
impl Editor {
    pub fn set(&mut self, s: &str) {
        self.text = s.to_owned();
        self.cursor = self.text.len();
        self.anchor = None;
        self.select_all = false;
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn selected(&self) -> Option<(usize, usize)> {
        if self.select_all && !self.text.is_empty() {
            return Some((0, self.text.len()));
        }
        let a = self.anchor?;
        if a == self.cursor {
            None
        } else {
            Some((a.min(self.cursor), a.max(self.cursor)))
        }
    }
    pub fn selection_text(&self) -> Option<&str> {
        let (a, b) = self.selected()?;
        Some(&self.text[a..b])
    }
    pub fn select_everything(&mut self) {
        self.anchor = Some(0);
        self.cursor = self.text.len();
        self.select_all = true;
    }
    pub fn clear_selection(&mut self) {
        self.anchor = None;
        self.select_all = false;
    }
    pub fn move_to(&mut self, to: usize, extend: bool) {
        let mut to = to.min(self.text.len());
        while !self.text.is_char_boundary(to) {
            to -= 1;
        }
        if extend {
            if self.anchor.is_none() {
                self.anchor = Some(self.cursor);
            }
            self.select_all = false;
        } else {
            self.clear_selection();
        }
        self.cursor = to;
    }
    pub fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selected() {
            self.text.replace_range(a..b, "");
            self.cursor = a;
            self.clear_selection();
            true
        } else {
            self.clear_selection();
            false
        }
    }
    pub fn insert(&mut self, s: &str, max: usize, numeric: bool) {
        self.delete_selection();
        let n = self.text.chars().count();
        let add = s
            .chars()
            .filter(|c| {
                if numeric {
                    c.is_ascii_digit() || *c == ':'
                } else {
                    !c.is_control()
                }
            })
            .take(max.saturating_sub(n))
            .collect::<String>();
        self.text.insert_str(self.cursor, &add);
        self.cursor += add.len();
    }
    pub fn insert_multiline(&mut self, s: &str, max: usize) {
        self.delete_selection();
        let n = self.text.chars().count();
        let normalized = s
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .replace('\t', " ");
        let add = normalized
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .take(max.saturating_sub(n))
            .collect::<String>();
        self.text.insert_str(self.cursor, &add);
        self.cursor += add.len();
    }
    pub fn backspace(&mut self) {
        if self.delete_selection() {
            return;
        }
        if self.cursor > 0 {
            let i = self.text[..self.cursor]
                .char_indices()
                .last()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.text.replace_range(i..self.cursor, "");
            self.cursor = i;
        }
    }
    pub fn delete(&mut self) {
        if self.delete_selection() {
            return;
        }
        if let Some(c) = self.text[self.cursor..].chars().next() {
            self.text
                .replace_range(self.cursor..self.cursor + c.len_utf8(), "");
        }
    }
    pub fn left(&mut self) {
        self.left_select(false);
    }
    pub fn right(&mut self) {
        self.right_select(false);
    }
    pub fn left_select(&mut self, extend: bool) {
        if !extend {
            if let Some((a, _)) = self.selected() {
                self.move_to(a, false);
                return;
            }
        }
        let i = self.text[..self.cursor]
            .char_indices()
            .last()
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.move_to(i, extend);
    }
    pub fn right_select(&mut self, extend: bool) {
        if !extend {
            if let Some((_, b)) = self.selected() {
                self.move_to(b, false);
                return;
            }
        }
        let i = self.cursor
            + self.text[self.cursor..]
                .chars()
                .next()
                .map(char::len_utf8)
                .unwrap_or(0);
        self.move_to(i, extend);
    }
    // Up/Down jump to the document edge. Shift selects the whole document in that direction.
    pub fn document_edge(&mut self, end: bool, select: bool) {
        let target = if end { self.text.len() } else { 0 };
        if select {
            let opposite = if end { 0 } else { self.text.len() };
            self.move_to(opposite, false);
            self.move_to(target, true);
        } else {
            self.move_to(target, false);
        }
    }
    pub fn home(&mut self) {
        self.move_to(0, false);
    }
    pub fn end(&mut self) {
        self.move_to(self.text.len(), false);
    }
    pub fn all_lines(&self, cols: usize) -> Vec<VisualLine> {
        let cols = cols.max(1);
        let mut v = Vec::new();
        let mut start = 0;
        let mut count = 0;
        for (i, c) in self.text.char_indices() {
            if c == '\n' {
                v.push(VisualLine { start, end: i });
                start = i + c.len_utf8();
                count = 0;
                continue;
            }
            if count >= cols {
                v.push(VisualLine { start, end: i });
                start = i;
                count = 0;
            }
            count += 1;
        }
        v.push(VisualLine {
            start,
            end: self.text.len(),
        });
        v
    }
    fn line_index(&self, lines: &[VisualLine]) -> usize {
        lines
            .iter()
            .rposition(|l| l.start <= self.cursor)
            .unwrap_or(0)
    }
    pub fn visible_lines(
        &self,
        cols: usize,
        rows: usize,
        multi: bool,
        active: bool,
    ) -> Vec<VisualLine> {
        let cols = cols.max(1);
        if !multi {
            let cursor_col = self.text[..self.cursor].chars().count();
            let skip = if active {
                cursor_col.saturating_sub(cols.saturating_sub(1))
            } else {
                0
            };
            let start = boundary(&self.text, 0, skip, self.text.len());
            let end = boundary(&self.text, start, cols, self.text.len());
            return vec![VisualLine { start, end }];
        }
        let lines = self.all_lines(cols);
        let row = if active { self.line_index(&lines) } else { 0 };
        let first = row.saturating_sub(rows.saturating_sub(1));
        lines.into_iter().skip(first).take(rows.max(1)).collect()
    }
    pub fn hit(&self, lines: &[VisualLine], row: usize, col: usize) -> usize {
        let l = &lines[row.min(lines.len().saturating_sub(1))];
        boundary(&self.text, l.start, col, l.end)
    }
    pub fn vertical(&mut self, cols: usize, delta: i32, extend: bool) {
        let lines = self.all_lines(cols);
        let row = self.line_index(&lines);
        let l = &lines[row];
        let col = self.text[l.start..self.cursor.min(l.end)].chars().count();
        let dest = (row as i32 + delta).clamp(0, lines.len() as i32 - 1) as usize;
        let pos = self.hit(&lines, dest, col);
        self.move_to(pos, extend);
    }
    pub fn view(&self, max: usize, active: bool) -> String {
        let l = self.visible_lines(max, 1, false, active);
        self.text[l[0].start..l[0].end].to_owned()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durations() {
        for (t, v) in [
            ("25", 1500),
            ("0:20", 20),
            ("1:10:00", 4200),
            ("0:00:01", 1),
            ("168:00:00", MAX_SECONDS),
        ] {
            assert_eq!(duration(t), Some(v))
        }
        for t in [
            "",
            "0",
            "-1",
            "1:60",
            "1:99:01",
            "abc",
            "999999999",
            "169:00:00",
        ] {
            assert_eq!(duration(t), None)
        }
        assert_eq!(display_duration(3601), "01:00:01");
    }
    #[test]
    fn migrate_and_persist() {
        let mut notes = decode_notes("0\tПривет\n1\tготово");
        notes[0].due = Some(150);
        assert_eq!(decode_notes(&encode_notes(&notes)), notes);
        assert_eq!(due_notes(&mut notes, 149), Vec::<String>::new());
        assert_eq!(due_notes(&mut notes, 150), vec!["Привет"]);
        assert!(due_notes(&mut notes, 151).is_empty());
    }
    #[test]
    fn select_and_replace() {
        let mut e = Editor::default();
        e.set("Привет мир");
        e.move_to(0, false);
        e.right_select(true);
        e.right_select(true);
        assert_eq!(e.selection_text(), Some("Пр"));
        e.insert("Х", 300, false);
        assert_eq!(e.text, "Хивет мир");
        e.select_everything();
        e.backspace();
        assert_eq!(e.text, "");
    }
    #[test]
    fn layout_and_shift() {
        let mut e = Editor::default();
        e.set("abcдe\nxyz");
        let l = e.visible_lines(3, 3, true, false);
        assert_eq!(e.hit(&l, 1, 1), 5);
        e.move_to(0, false);
        e.vertical(3, 1, true);
        assert_eq!(e.selection_text(), Some("abc"));
        e.delete();
        assert_eq!(e.text, "дe\nxyz");
    }
    #[test]
    fn document_arrows() {
        let mut e = Editor::default();
        let t = "Привет мир\nhello 🙂";
        e.set(t);
        e.move_to("Привет".len(), false);
        e.document_edge(false, true);
        assert_eq!(e.selection_text(), Some(t));
        assert_eq!(e.cursor(), 0);
        e.document_edge(true, true);
        assert_eq!(e.selection_text(), Some(t));
        assert_eq!(e.cursor(), t.len());
        e.document_edge(false, false);
        assert_eq!(e.cursor(), 0);
        assert_eq!(e.selected(), None);
        e.document_edge(true, false);
        assert_eq!(e.cursor(), t.len());
        assert_eq!(e.selected(), None);
        e.document_edge(false, true);
        e.backspace();
        assert!(e.text.is_empty());
        e.document_edge(true, true);
        assert_eq!(e.cursor(), 0);
    }
    #[test]
    fn spaces_and_caret() {
        let mut e = Editor::default();
        e.insert_multiline("как же ты ", 4000);
        assert_eq!(e.cursor(), e.text.len());
        e.insert("т", 4000, false);
        e.left();
        e.insert(" ", 4000, false);
        assert_eq!(e.text, "как же ты  т");
        e.backspace();
        assert_eq!(e.text, "как же ты т");
        let l = e.visible_lines(80, 3, true, true);
        assert_eq!(e.hit(&l, 0, 10), e.cursor());
    }
    #[test]
    fn unicode_edit() {
        let mut e = Editor::default();
        e.insert("Привет🙂", 300, false);
        e.backspace();
        e.left();
        e.insert("!", 300, false);
        assert_eq!(e.text, "Приве!т");
        e.select_all = true;
        e.insert("42:05", 12, true);
        assert_eq!(e.text, "42:05");
    }
}

pub fn hms(secs: u64) -> String {
    format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}
pub fn stopwatch_parts(d: std::time::Duration) -> (String, String) {
    (hms(d.as_secs()), format!(".{:06}", d.subsec_micros()))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeWheel {
    pub values: [u32; 3],
}
impl TimeWheel {
    pub fn from_secs(n: u32) -> Self {
        let n = n.min(MAX_SECONDS);
        Self {
            values: [n / 3600, n / 60 % 60, n % 60],
        }
    }
    pub fn adjacent(&self, col: usize, delta: i32) -> u32 {
        let count = if col == 0 { 169 } else { 60 };
        (self.values[col] as i64 + i64::from(delta)).rem_euclid(count) as u32
    }
    pub fn adjust(&mut self, col: usize, delta: i32) {
        if col < 3 {
            self.values[col] = self.adjacent(col, delta);
        }
    }
    pub fn seconds(&self) -> Option<u32> {
        let n = self.values[0] * 3600 + self.values[1] * 60 + self.values[2];
        (n > 0 && n <= MAX_SECONDS).then_some(n)
    }
}
pub fn wheel_column(x: i32, y: i32) -> Option<usize> {
    if (25..259).contains(&x) && (120..195).contains(&y) {
        Some(((x - 25) / 78) as usize)
    } else {
        None
    }
}
#[cfg(test)]
mod wheel_tests {
    use super::*;
    #[test]
    fn wheel_values() {
        let mut w = TimeWheel::from_secs(60);
        assert_eq!(w.values, [0, 1, 0]);
        w.adjust(2, -1);
        assert_eq!(w.values, [0, 1, 59]);
        w.adjust(2, 1);
        assert_eq!(w.seconds(), Some(60));
        w.adjust(0, -1);
        assert_eq!(w.values[0], 168);
        assert_eq!(w.seconds(), None);
        assert_eq!(
            TimeWheel::from_secs(MAX_SECONDS).seconds(),
            Some(MAX_SECONDS)
        );
        assert_eq!(TimeWheel::from_secs(0).seconds(), None);
    }
    #[test]
    fn wheel_columns() {
        assert_eq!(wheel_column(25, 120), Some(0));
        assert_eq!(wheel_column(103, 145), Some(1));
        assert_eq!(wheel_column(181, 194), Some(2));
        assert_eq!(wheel_column(259, 194), None);
        assert_eq!(wheel_column(70, 199), None);
    }
    #[test]
    fn precise_stopwatch() {
        assert_eq!(hms(1), "00:00:01");
        assert_eq!(
            stopwatch_parts(std::time::Duration::from_micros(3_661_123_456)),
            ("01:01:01".to_owned(), ".123456".to_owned())
        );
        assert_eq!(stopwatch_parts(std::time::Duration::ZERO).1, ".000000");
    }
}

pub const GAME_CLOCK_WIDTH: i32 = 80;
pub const IDLE_DOT_X: i32 = 13;
pub const IDLE_DOT_DIAMETER: i32 = 8;
pub const IDLE_DOT_GAP: i32 = 15;
const PERIPHERAL_INSET: i32 = 4;
pub const IDLE_WIDTH: i32 =
    GAME_CLOCK_WIDTH + IDLE_DOT_X + IDLE_DOT_DIAMETER + IDLE_DOT_GAP - PERIPHERAL_INSET;
pub fn peripheral_left(base: i32) -> i32 {
    base - GAME_CLOCK_WIDTH + PERIPHERAL_INSET
}
pub const HUD_WIDTH: i32 = 354;
pub const HUD_COLUMNS: [i32; 4] = [59, 61, 61, 83];
pub fn compact_width(timer: bool, stopwatch: bool, alert: bool, game: bool, media: bool) -> i32 {
    if alert {
        420
    } else if timer && stopwatch {
        510
    } else if stopwatch {
        360
    } else if timer {
        320
    } else if game {
        HUD_WIDTH
    } else if media {
        320
    } else {
        IDLE_WIDTH
    }
}
pub fn wheel_detents(remainder: &mut i32, delta: i32) -> i32 {
    *remainder = remainder.saturating_add(delta);
    let steps = *remainder / 120;
    *remainder %= 120;
    -steps
}
#[derive(Clone, Copy)]
pub struct WheelRoll {
    from: f64,
    to: f64,
    start: std::time::Instant,
}
impl WheelRoll {
    pub fn new(n: u32, now: std::time::Instant) -> Self {
        Self {
            from: n as f64,
            to: n as f64,
            start: now,
        }
    }
    pub fn moving(&self, now: std::time::Instant) -> bool {
        self.from != self.to
            && now.saturating_duration_since(self.start) < std::time::Duration::from_millis(160)
    }
    pub fn position(&self, now: std::time::Instant) -> f64 {
        if self.from == self.to {
            return self.to;
        }
        let t = (now.saturating_duration_since(self.start).as_secs_f64() / 0.16).clamp(0., 1.);
        self.from + (self.to - self.from) * (1. - (1. - t).powi(3))
    }
    pub fn advance(&mut self, delta: i32, now: std::time::Instant) {
        if delta != 0 {
            self.from = self.position(now);
            self.to += delta as f64;
            self.start = now;
        }
    }
}
pub fn wheel_number(column: usize, index: i64) -> u32 {
    index.rem_euclid(if column == 0 { 169 } else { 60 }) as u32
}
#[cfg(test)]
mod compact_tests {
    use super::*;
    use std::time::{Duration, Instant};
    #[test]
    fn compact_expands() {
        assert_eq!(compact_width(false, false, false, false, false), 112);
        assert_eq!(compact_width(true, false, false, false, false), 320);
        assert_eq!(compact_width(false, true, false, false, false), 360);
        assert_eq!(compact_width(true, true, false, false, false), 510);
        assert_eq!(compact_width(true, true, true, false, false), 420);
    }
    #[test]
    fn wheel_direction() {
        let mut r = 0;
        assert_eq!(wheel_detents(&mut r, -120), 1);
        assert_eq!(wheel_detents(&mut r, 120), -1);
        assert_eq!(wheel_detents(&mut r, -60), 0);
        assert_eq!(wheel_detents(&mut r, -60), 1);
    }
    #[test]
    fn continuous_roll() {
        let n = Instant::now();
        let mut w = WheelRoll::new(59, n);
        w.advance(1, n);
        assert_eq!(w.position(n), 59.);
        let mid = n + Duration::from_millis(80);
        let p = w.position(mid);
        assert!(p > 59. && p < 60.);
        w.advance(1, mid);
        assert_eq!(w.position(mid), p);
        assert_eq!(w.position(mid + Duration::from_millis(160)), 61.);
        assert_eq!(wheel_number(2, 60), 0);
        assert_eq!(wheel_number(0, -1), 168);
    }
}

#[cfg(test)]
#[test]
fn game_indicators_fit_before_clock() {
    assert_eq!(compact_width(false, false, false, true, false), HUD_WIDTH);
    assert!(HUD_COLUMNS.iter().sum::<i32>() + 5 <= HUD_WIDTH - 80);
}

#[cfg(test)]
#[test]
fn idle_dot_has_room_before_device_icons() {
    let base = compact_width(false, false, false, false, false);
    assert_eq!(
        peripheral_left(base) - (IDLE_DOT_X + IDLE_DOT_DIAMETER),
        IDLE_DOT_GAP
    );
    assert!(base < 130);
    assert!(compact_width(false, false, false, false, true) > IDLE_WIDTH);
}
