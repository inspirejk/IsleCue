// Text viewport calculations are independent of the window renderer.
use crate::personal::VisualLine;

pub fn text_ratio(zoom: u16) -> f32 {
    100.0 / f32::from(zoom.max(100))
}

pub fn grid(width: i32, height: i32, cell: f32, step: i32) -> (usize, usize) {
    (
        (width as f32 / cell.max(1.0)).floor().max(1.0) as usize,
        (height.max(1) / step.max(1)).max(1) as usize,
    )
}

pub fn clamp_first(first: usize, total: usize, rows: usize) -> usize {
    first.min(total.saturating_sub(rows.max(1)))
}

pub fn scroll(first: usize, delta: i32, total: usize, rows: usize) -> usize {
    let first = clamp_first(first, total, rows);
    clamp_first(first.saturating_add_signed(delta as isize), total, rows)
}

pub fn scrollbar(total: usize, rows: usize, first: usize, height: i32) -> Option<(i32, i32)> {
    if total <= rows || height <= 0 {
        return None;
    }
    let length =
        ((height as f64 * rows as f64 / total as f64).round() as i32).clamp(8.min(height), height);
    let start = ((height - length) as f64 * clamp_first(first, total, rows) as f64
        / (total - rows) as f64)
        .round() as i32;
    Some((start, length))
}

pub fn scroll_at(total: usize, rows: usize, height: i32, y: i32) -> usize {
    let Some((_, length)) = scrollbar(total, rows, 0, height) else {
        return 0;
    };
    let travel = (height - length).max(1);
    let center = (y - length / 2).clamp(0, travel);
    ((total.saturating_sub(rows) as f64 * center as f64 / travel as f64).round()) as usize
}

// Explicit newlines (including consecutive empty lines) are preserved. Long
// paragraphs wrap at whitespace where possible, and long words wrap safely.
pub fn wrapped_lines(text: &str, cols: usize) -> Vec<VisualLine> {
    let cols = cols.max(1);
    let mut lines = Vec::new();
    let mut base = 0;
    for paragraph in text.split('\n') {
        let end = base + paragraph.len();
        let mut start = base;
        if start == end {
            lines.push(VisualLine { start, end });
        }
        while start < end {
            let remaining = &text[start..end];
            let boundary = remaining
                .char_indices()
                .nth(cols)
                .map_or(end, |(i, _)| start + i);
            let split = if boundary < end {
                text[start..boundary]
                    .char_indices()
                    .rev()
                    .find(|(_, c)| c.is_whitespace())
                    .map(|(i, c)| start + i + c.len_utf8())
                    .filter(|&p| p > start)
                    .unwrap_or(boundary)
            } else {
                end
            };
            lines.push(VisualLine { start, end: split });
            start = split;
        }
        base = end.saturating_add(1);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn columns_and_blank_lines_are_preserved() {
        let s = "один\nдва\n\nfour\n";
        let lines = wrapped_lines(s, 30);
        assert_eq!(
            lines.iter().map(|l| &s[l.start..l.end]).collect::<Vec<_>>(),
            ["один", "два", "", "four", ""]
        );
    }
    #[test]
    fn wrap_keeps_every_character_and_utf8_boundary() {
        let s = "Привет мир abcdefghi 🦀 конец";
        let lines = wrapped_lines(s, 6);
        assert!(lines.iter().all(|l| s[l.start..l.end].chars().count() <= 6));
        assert_eq!(
            lines.iter().map(|l| &s[l.start..l.end]).collect::<String>(),
            s
        );
    }
    #[test]
    fn scrolling_reaches_last_full_page() {
        assert_eq!(scroll(0, 3, 10, 4), 3);
        assert_eq!(scroll(6, 3, 10, 4), 6);
        assert_eq!(scroll(6, -3, 10, 4), 3);
        assert_eq!(scroll(100, -3, 4, 4), 0);
        assert_eq!(scroll_at(30, 4, 50, 50), 26);
        assert_eq!(scroll_at(30, 4, 50, 0), 0);
    }
    #[test]
    fn higher_zoom_shows_more_rows_and_columns() {
        let normal = grid(
            460,
            55,
            8.0 * text_ratio(100),
            (18.0 * text_ratio(100)).round() as i32,
        );
        let large = grid(
            460,
            55,
            8.0 * text_ratio(150),
            (18.0 * text_ratio(150)).round() as i32,
        );
        assert!(large.0 > normal.0 && large.1 > normal.1);
        assert_eq!(text_ratio(75), 1.);
    }
}
