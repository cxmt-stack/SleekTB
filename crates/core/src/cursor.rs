//! A white set of pointers, drawn here from shapes rather than kept as pictures, so that every size is sharp.
//! Each one is a white body with a dark rim and a soft shadow, the way the bar is drawn.

/// The pointers Windows has, by the number it gives them, with where each one points.
pub const ALL: [(u32, Shape); 16] = [
    (32512, Shape::Arrow),
    (32513, Shape::Beam),
    (32514, Shape::Wait),
    (32515, Shape::Cross),
    (32516, Shape::Up),
    (32642, Shape::Size(-45.0)),
    (32643, Shape::Size(45.0)),
    (32644, Shape::Size(0.0)),
    (32645, Shape::Size(90.0)),
    (32646, Shape::Move),
    (32648, Shape::No),
    (32649, Shape::Hand),
    (32650, Shape::Busy),
    (32651, Shape::Help),
    (32671, Shape::Pin),
    (32672, Shape::Person),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Arrow,
    Beam,
    Wait,
    Cross,
    Up,
    /// A double arrow at this many degrees from level.
    Size(f32),
    Move,
    No,
    Hand,
    /// An arrow that waits for something to start.
    Busy,
    Help,
    Pin,
    Person,
}

/// Parts in a box of 32 units; the distance from a point to their edge, negative inside.
#[derive(Clone, Debug)]
enum Part {
    Poly(Vec<(f32, f32)>),
    Round(f32, f32, f32, f32, f32),
    Ring(f32, f32, f32, f32),
    Disc(f32, f32, f32),
}
impl Part {
    fn dist(&self, x: f32, y: f32) -> f32 {
        match self {
            Part::Poly(p) => poly(p, x, y),
            Part::Round(l, t, r, b, k) => {
                let (cx, cy, hx, hy) = ((l + r) / 2.0, (t + b) / 2.0, (r - l) / 2.0 - k, (b - t) / 2.0 - k);
                let (qx, qy) = ((x - cx).abs() - hx, (y - cy).abs() - hy);
                (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - k
            }
            Part::Ring(cx, cy, r, w) => ((x - cx).hypot(y - cy) - r).abs() - w / 2.0,
            Part::Disc(cx, cy, r) => (x - cx).hypot(y - cy) - r,
        }
    }
}
fn poly(p: &[(f32, f32)], x: f32, y: f32) -> f32 {
    let mut d = f32::MAX;
    let mut inside = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let (wx, wy) = (x - a.0, y - a.1);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
        d = d.min((wx - ex * t).hypot(wy - ey * t));
        if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) * ex / ey {
            inside = !inside;
        }
    }
    if inside {
        -d
    } else {
        d
    }
}
fn turn(p: Vec<(f32, f32)>, deg: f32) -> Vec<(f32, f32)> {
    let (s, c) = deg.to_radians().sin_cos();
    p.into_iter().map(|(x, y)| (16.0 + (x - 16.0) * c - (y - 16.0) * s, 16.0 + (x - 16.0) * s + (y - 16.0) * c)).collect()
}
const ARROW: [(f32, f32); 7] = [(3.0, 2.0), (3.0, 24.5), (8.5, 19.5), (12.5, 28.0), (16.5, 26.2), (12.6, 17.8), (20.0, 17.8)];
fn double() -> Vec<(f32, f32)> {
    vec![(3.0, 16.0), (9.5, 9.5), (9.5, 13.8), (22.5, 13.8), (22.5, 9.5), (29.0, 16.0), (22.5, 22.5), (22.5, 18.2), (9.5, 18.2), (9.5, 22.5)]
}

fn parts(s: Shape) -> (Vec<Part>, (f32, f32)) {
    let arrow = || Part::Poly(ARROW.to_vec());
    match s {
        Shape::Arrow => (vec![arrow()], (3.0, 2.0)),
        Shape::Beam => (vec![Part::Round(14.8, 4.0, 17.2, 28.0, 1.0), Part::Round(10.5, 3.0, 21.5, 5.6, 1.3), Part::Round(10.5, 26.4, 21.5, 29.0, 1.3)], (16.0, 16.0)),
        Shape::Wait => (vec![Part::Ring(16.0, 16.0, 10.0, 4.2)], (16.0, 16.0)),
        Shape::Cross => (vec![Part::Round(14.8, 3.0, 17.2, 29.0, 1.0), Part::Round(3.0, 14.8, 29.0, 17.2, 1.0)], (16.0, 16.0)),
        Shape::Up => (vec![Part::Poly(turn(vec![(3.0, 16.0), (12.0, 7.0), (12.0, 13.6), (29.0, 13.6), (29.0, 18.4), (12.0, 18.4), (12.0, 25.0)], 90.0))], (16.0, 3.0)),
        Shape::Size(deg) => (vec![Part::Poly(turn(double(), deg))], (16.0, 16.0)),
        Shape::Move => (vec![Part::Poly(double()), Part::Poly(turn(double(), 90.0))], (16.0, 16.0)),
        Shape::No => (vec![Part::Ring(16.0, 16.0, 10.5, 4.0), Part::Poly(turn(vec![(6.0, 14.2), (26.0, 14.2), (26.0, 17.8), (6.0, 17.8)], 45.0))], (16.0, 16.0)),
        Shape::Hand => (
            // The index finger up beside the thumb, the others curled.
            vec![
                Part::Round(8.6, 2.0, 13.8, 18.0, 2.6),
                Part::Round(8.0, 13.5, 25.5, 29.5, 5.0),
                Part::Round(13.4, 11.0, 17.8, 18.0, 2.2),
                Part::Round(17.4, 12.2, 21.6, 18.5, 2.1),
                Part::Round(21.2, 13.6, 25.4, 19.5, 2.1),
                Part::Round(3.5, 15.5, 9.8, 22.5, 2.8),
            ],
            (11.2, 2.0),
        ),
        Shape::Busy => (vec![arrow(), Part::Ring(24.0, 24.0, 4.8, 2.8)], (3.0, 2.0)),
        Shape::Help => (vec![arrow(), Part::Ring(24.5, 19.5, 3.6, 2.6), Part::Disc(24.5, 27.5, 1.7)], (3.0, 2.0)),
        Shape::Pin => (vec![arrow(), Part::Ring(24.5, 22.5, 3.6, 2.6), Part::Poly(vec![(21.6, 24.5), (27.4, 24.5), (24.5, 30.0)])], (3.0, 2.0)),
        Shape::Person => (vec![arrow(), Part::Disc(24.5, 20.0, 3.0), Part::Round(19.5, 24.0, 29.5, 30.0, 3.0)], (3.0, 2.0)),
    }
}

/// A pointer of `px`×`px` pixels, as premultiplied BGRA rows from the top, and its hot spot in pixels.
pub fn draw(s: Shape, px: u32) -> (Vec<u8>, (u32, u32)) {
    let (list, hot) = parts(s);
    let k = 32.0 / px as f32;
    // In pixels: the rim, and how far the shadow falls and spreads.
    let rim = 1.25;
    let (sx, sy, blur) = (0.6, 1.1, 1.8);
    let mut out = vec![0u8; (px * px * 4) as usize];
    let d = |x: f32, y: f32| list.iter().map(|p| p.dist(x, y)).fold(f32::MAX, f32::min) / k;
    for j in 0..px {
        for i in 0..px {
            let (x, y) = ((i as f32 + 0.5) * k, (j as f32 + 0.5) * k);
            let here = d(x, y);
            let body = (0.5 - here).clamp(0.0, 1.0);
            let edge = (0.5 - (here - rim)).clamp(0.0, 1.0);
            let shadow = (1.0 - ((d(x - sx * k, y - sy * k) - rim) / blur).clamp(0.0, 1.0)) * 0.32;
            // Shadow, then the dark rim over it, then the white body over that.
            let mut a = shadow;
            let mut c = 0.0;
            a = edge + a * (1.0 - edge);
            c = 0.08 * edge + c * (1.0 - edge);
            let c = body + c * (1.0 - body);
            let a = body + a * (1.0 - body);
            let v = (c * 255.0).round() as u8;
            let o = ((j * px + i) * 4) as usize;
            out[o..o + 4].copy_from_slice(&[v, v, v, (a * 255.0).round() as u8]);
        }
    }
    let hot = (((hot.0 / k).round() as u32).min(px - 1), ((hot.1 / k).round() as u32).min(px - 1));
    (out, hot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_pointer_is_drawn() {
        for (id, s) in ALL {
            let (px, hot) = draw(s, 32);
            assert_eq!(px.len(), 32 * 32 * 4);
            let seen = px.chunks(4).filter(|p| p[3] > 200).count();
            assert!(seen > 30, "{id} {s:?}: {seen}");
            // Premultiplied: never brighter than it is opaque.
            assert!(px.chunks(4).all(|p| p[0] <= p[3]), "{s:?}");
            assert!(hot.0 < 32 && hot.1 < 32);
        }
        let (arrow, hot) = draw(Shape::Arrow, 48);
        assert_eq!(hot, (5, 3));
        // White inside, transparent far away.
        let at = |x: usize, y: usize| &arrow[(y * 48 + x) * 4..(y * 48 + x) * 4 + 4];
        assert_eq!(at(7, 15), [255, 255, 255, 255]);
        assert_eq!(at(46, 2)[3], 0);
    }
}
#[cfg(test)]
#[test]
#[ignore]
fn dump() {
    let dir = std::env::var("CUR_OUT").unwrap();
    for (id, s) in ALL {
        let (px, _) = draw(s, 48);
        std::fs::write(format!("{dir}/{id}.raw"), px).unwrap();
    }
}
