// Compact antialiasing pass for static side-tab frames only. Work over BGRA
// pixels in 2x2 blocks. The compositor owns the final window alpha.
pub fn half_rgb(source: &[u32], target: &mut [u32], w: usize, h: usize) {
    assert_eq!(source.len(), w * h * 4);
    assert_eq!(target.len(), w * h);
    let stride = w * 2;
    for (dst, rows) in target
        .chunks_exact_mut(w)
        .zip(source.chunks_exact(stride * 2))
    {
        let (top, bottom) = rows.split_at(stride);
        for ((out, a), b) in dst
            .iter_mut()
            .zip(top.chunks_exact(2))
            .zip(bottom.chunks_exact(2))
        {
            *out = average(a[0], a[1], b[0], b[1]);
        }
    }
}

fn average(a: u32, b: u32, c: u32, d: u32) -> u32 {
    let rb = |v: u32| v & 0x00ff00ff;
    let g = |v: u32| (v >> 8) & 255;
    (((rb(a) + rb(b) + rb(c) + rb(d) + 0x00020002) >> 2) & 0x00ff00ff)
        | (((g(a) + g(b) + g(c) + g(d) + 2) >> 2) << 8)
}

pub fn side_label(size: i32, render_scale: f32) -> i32 {
    if render_scale <= 0. || !(0. ..15.5).contains(&(size as f32 / render_scale)) {
        return size;
    }
    (size as f32 + render_scale * 1.25).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn averages_edge_and_preserves_flat_fill() {
        let hi = [
            0x00000000, 0xffffffff, 0x00336699, 0x00336699, 0, 0, 0x00336699, 0x00336699,
        ];
        let mut lo = [0; 2];
        half_rgb(&hi, &mut lo, 2, 1);
        assert_eq!(lo, [0x00404040, 0x00336699]);
        assert_eq!(
            average(0x00ff0000, 0x0000ff00, 0x000000ff, 0x00ffffff),
            0x00808080
        );
        assert_eq!(
            average(0x00ffffff, 0x00ffffff, 0x00ffffff, 0x00ffffff),
            0x00ffffff
        );
    }
    #[test]
    fn boosts_small_labels_only() {
        assert_eq!(side_label(20, 2.), 23);
        assert_eq!(side_label(32, 2.), 32);
        assert_eq!(side_label(10, 0.), 10);
    }
}
