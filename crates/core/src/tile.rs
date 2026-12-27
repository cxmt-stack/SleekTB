//! Windows that tile themselves: where each of `n` windows goes in the free part of a screen.
use crate::{rect, Rect};

/// Places for `n` windows, in the order given, `gap` apart and from the edges.
///
/// One fills the screen, two share it side by side, three are one large on the left and two on the right,
/// and more make a grid whose last row is stretched so that no hole is left.
pub fn grid(area: Rect, n: usize, gap: f32) -> Vec<Rect> {
    if n == 0 {
        return vec![];
    }
    let a = area.inset(gap, gap);
    if n == 3 {
        let w = (a.w - gap) / 2.0;
        let h = (a.h - gap) / 2.0;
        return vec![rect(a.x, a.y, w, a.h), rect(a.x + w + gap, a.y, w, h), rect(a.x + w + gap, a.y + h + gap, w, h)];
    }
    // As many columns as it takes to keep windows wider than tall on a wide screen.
    let cols = (n as f32).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols);
    let h = (a.h - gap * (rows - 1) as f32) / rows as f32;
    let mut out = Vec::with_capacity(n);
    for r in 0..rows {
        let here = if r == rows - 1 { n - cols * (rows - 1) } else { cols };
        let w = (a.w - gap * (here - 1) as f32) / here as f32;
        for c in 0..here {
            out.push(rect(a.x + c as f32 * (w + gap), a.y + r as f32 * (h + gap), w, h));
        }
    }
    out
}

/// The order windows keep on a screen: those that were tiled before stay where they were, new ones go at the end.
pub fn order(before: &[isize], now: &[isize]) -> Vec<isize> {
    let mut v: Vec<isize> = before.iter().copied().filter(|h| now.contains(h)).collect();
    v.extend(now.iter().copied().filter(|h| !before.contains(h)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_keep_their_places() {
        assert_eq!(order(&[1, 2, 3], &[3, 4, 1]), vec![1, 3, 4]);
        assert_eq!(order(&[], &[5, 6]), vec![5, 6]);
        assert_eq!(order(&[1], &[]), Vec::<isize>::new());
    }
    #[test]
    fn fills_the_screen_without_holes() {
        let area = rect(0.0, 0.0, 1000.0, 600.0);
        assert_eq!(grid(area, 0, 8.0), vec![]);
        assert_eq!(grid(area, 1, 0.0), vec![area]);
        assert_eq!(grid(area, 2, 0.0), vec![rect(0.0, 0.0, 500.0, 600.0), rect(500.0, 0.0, 500.0, 600.0)]);
        let three = grid(area, 3, 0.0);
        assert_eq!(three[0], rect(0.0, 0.0, 500.0, 600.0));
        assert_eq!(three[2], rect(500.0, 300.0, 500.0, 300.0));
        let four = grid(area, 4, 0.0);
        assert_eq!(four[3], rect(500.0, 300.0, 500.0, 300.0));
        for n in 1..=12 {
            let v = grid(area, n, 10.0);
            assert_eq!(v.len(), n);
            let covered: f32 = v.iter().map(|r| r.w * r.h).sum();
            for (i, a) in v.iter().enumerate() {
                assert!(a.x >= 10.0 && a.y >= 10.0 && a.right() <= 990.01 && a.bottom() <= 590.01, "{n}: {a:?}");
                for b in &v[i + 1..] {
                    let overlap = a.x < b.right() - 0.01 && b.x < a.right() - 0.01 && a.y < b.bottom() - 0.01 && b.y < a.bottom() - 0.01;
                    assert!(!overlap, "{n}: {a:?} {b:?}");
                }
            }
            // Only the gaps are left over.
            assert!(covered > 980.0 * 580.0 * 0.9, "{n}");
        }
    }
}
