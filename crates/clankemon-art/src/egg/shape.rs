//! The outline of a shell, and the places on it where something can sit.

use super::Shape;

pub type Point = (f32, f32);

/// The point on the ground that every egg stands on.
pub const FOOT: Point = (100.0, 240.0);

/// A closed line, around [`FOOT`].
pub struct Outline {
    start: Point,
    curves: Vec<[Point; 3]>,
    /// The same line as many short steps.
    dots: Vec<Point>,
}

/// The right half, from the top to the ground, and how far the top leans to the right.
fn half(shape: Shape) -> (Point, &'static [[Point; 3]], f32) {
    match shape {
        Shape::Egg => (
            (0.0, -146.0),
            &[[(34.0, -146.0), (59.0, -94.0), (59.0, -57.0)], [(59.0, -20.0), (34.0, 0.0), (0.0, 0.0)]],
            0.0,
        ),
        Shape::Tall => (
            (0.0, -166.0),
            &[[(27.0, -166.0), (49.0, -114.0), (49.0, -68.0)], [(49.0, -22.0), (30.0, 0.0), (0.0, 0.0)]],
            0.0,
        ),
        Shape::Round => (
            (0.0, -124.0),
            &[[(36.0, -124.0), (64.0, -97.0), (64.0, -62.0)], [(64.0, -26.0), (36.0, 0.0), (0.0, 0.0)]],
            0.0,
        ),
        Shape::Low => (
            (0.0, -98.0),
            &[[(42.0, -98.0), (73.0, -68.0), (73.0, -38.0)], [(73.0, -11.0), (44.0, 0.0), (0.0, 0.0)]],
            0.0,
        ),
        Shape::Drop => (
            (0.0, -164.0),
            &[[(6.0, -132.0), (61.0, -106.0), (61.0, -55.0)], [(61.0, -20.0), (36.0, 0.0), (0.0, 0.0)]],
            9.0,
        ),
        Shape::Pear => (
            (0.0, -150.0),
            &[
                [(22.0, -150.0), (36.0, -134.0), (38.0, -112.0)],
                [(40.0, -88.0), (65.0, -78.0), (65.0, -44.0)],
                [(65.0, -14.0), (38.0, 0.0), (0.0, 0.0)],
            ],
            0.0,
        ),
        Shape::Block => (
            (0.0, -124.0),
            &[
                [(38.0, -124.0), (52.0, -122.0), (55.0, -106.0)],
                [(60.0, -84.0), (61.0, -40.0), (57.0, -18.0)],
                [(54.0, -2.0), (40.0, 0.0), (0.0, 0.0)],
            ],
            0.0,
        ),
        Shape::Gem => (
            (0.0, -146.0),
            &[
                [(8.0, -146.0), (16.0, -146.0), (24.0, -146.0)],
                [(35.0, -132.0), (46.0, -117.0), (57.0, -102.0)],
                [(59.0, -84.0), (61.0, -66.0), (63.0, -48.0)],
                [(54.0, -32.0), (45.0, -16.0), (36.0, 0.0)],
                [(24.0, 0.0), (12.0, 0.0), (0.0, 0.0)],
            ],
            0.0,
        ),
        Shape::Turned => (
            (0.0, -142.0),
            &[[(42.0, -142.0), (66.0, -118.0), (66.0, -88.0)], [(66.0, -48.0), (30.0, 0.0), (0.0, 0.0)]],
            0.0,
        ),
        Shape::Bean => (
            (0.0, -130.0),
            &[[(38.0, -130.0), (56.0, -104.0), (58.0, -62.0)], [(60.0, -22.0), (40.0, 0.0), (0.0, 0.0)]],
            26.0,
        ),
    }
}

impl Outline {
    pub fn new(shape: Shape, scale: f32) -> Self {
        let (top, right, lean) = half(shape);
        let height = -top.1;
        let place = |(x, y): Point| {
            let up = -y / height;
            (FOOT.0 + (x + lean * (up * up - 0.3 * up)) * scale, FOOT.1 + y * scale)
        };
        let mirror = |(x, y): Point| (-x, y);
        let starts: Vec<Point> = std::iter::once(top).chain(right.iter().map(|c| c[2])).collect();
        let left =
            right.iter().zip(&starts).rev().map(|(c, from)| [mirror(c[1]), mirror(c[0]), mirror(*from)]);
        let curves: Vec<[Point; 3]> = right.iter().copied().chain(left).map(|c| c.map(place)).collect();
        let start = place(top);
        let mut dots = Vec::new();
        let mut from = start;
        for [a, b, to] in &curves {
            dots.extend((0..16).map(|i| on_curve(from, *a, *b, *to, i as f32 / 16.0)));
            from = *to;
        }
        Self { start, curves, dots }
    }

    pub fn dots(&self) -> &[Point] {
        &self.dots
    }

    /// The line for an SVG, with each point moved.
    pub fn path(&self, moved: &dyn Fn(Point) -> Point) -> String {
        let point = |p| {
            let (x, y) = moved(p);
            format!("{x:.1} {y:.1}")
        };
        let mut d = format!("M{}", point(self.start));
        for [a, b, to] in &self.curves {
            d += &format!("C{} {} {}", point(*a), point(*b), point(*to));
        }
        d + "Z"
    }

    /// The line with a tuft at every few steps, as long as `long`. `digits` is how exact it is.
    pub fn tufted(&self, long: f32, digits: usize, moved: &dyn Fn(Point) -> Point) -> String {
        let point = |p| {
            let (x, y) = moved(p);
            format!("{x:.digits$} {y:.digits$}")
        };
        let mut roots = vec![self.dots[0]];
        for dot in &self.dots[1..] {
            let last = roots[roots.len() - 1];
            // Some are wider than others.
            let step = long * if roots.len() % 3 == 0 { 1.3 } else { 2.0 };
            if (last.0 - dot.0).hypot(last.1 - dot.1) >= step.max(5.0) {
                roots.push(*dot);
            }
        }
        let mut d = format!("M{}", point(roots[0]));
        for i in 0..roots.len() {
            let (a, b) = (roots[i], roots[(i + 1) % roots.len()]);
            let (x, y) = (b.0 - a.0, b.1 - a.1);
            let far = x.hypot(y).max(0.1);
            // The way out of the shell. Fur hangs down, and there's none where it stands.
            let (out, off_ground) = ((y / far, -x / far), ((FOOT.1 - a.1.max(b.1)) / 14.0).clamp(0.0, 1.0));
            let long = long * off_ground * if i % 3 == 2 { 0.6 } else { 1.0 };
            if off_ground < 0.2 {
                d += &format!("L{}", point(b));
                continue;
            }
            // One side of a tuft is round, and the other one goes straight back in.
            let at = |along: f32, up: f32| {
                let (from, back) = if y >= 0.0 { (a, 1.0) } else { (b, -1.0) };
                (from.0 + back * x * along + out.0 * long * up, from.1 + back * y * along + out.1 * long * up)
            };
            let (round, tip, inner) = (at(0.55, 1.0), at(1.15, 0.85), at(0.95, 0.3));
            let (first, second) = if y >= 0.0 { (round, inner) } else { (inner, round) };
            d += &format!("Q{} {}Q{} {}", point(first), point(tip), point(second), point(b));
        }
        d + "Z"
    }

    /// Left, top, right and bottom.
    pub fn bounds(&self) -> [f32; 4] {
        bounds(self.dots.iter().copied())
    }

    pub fn center(&self) -> Point {
        let [l, t, r, b] = self.bounds();
        ((l + r) / 2.0, (t + b) / 2.0)
    }

    /// How far it goes to the left and to the right at one height.
    pub fn sides_at(&self, y: f32) -> (f32, f32) {
        let near = |p: &&Point| (p.1 - y).abs() < 5.0;
        let xs = || self.dots.iter().filter(near).map(|p| p.0);
        let (left, right) = (xs().fold(f32::MAX, f32::min), xs().fold(f32::MIN, f32::max));
        if left > right { (self.center().0, self.center().0) } else { (left, right) }
    }

    /// Where the line is in one direction from the middle of its lower half. 0 is up, and 90 is right.
    pub fn edge(&self, degrees: f32) -> Point {
        let from = self.hub();
        let turn = |p: &Point| {
            let own = (p.0 - from.0).atan2(from.1 - p.1).to_degrees();
            (own - degrees + 540.0).rem_euclid(360.0) - 180.0
        };
        let n = self.dots.len();
        for i in 0..n {
            let (a, b) = (self.dots[i], self.dots[(i + 1) % n]);
            let (ta, tb) = (turn(&a), turn(&b));
            if ta <= 0.0 && tb > 0.0 && tb - ta < 180.0 {
                let u = -ta / (tb - ta);
                return (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u);
            }
        }
        self.start
    }

    /// The middle of its lower half, a bit like where a creature sits.
    pub fn hub(&self) -> Point {
        let [_, top, _, bottom] = self.bounds();
        (self.center().0, bottom - (bottom - top) * 0.45)
    }

    /// If a point is on the shell, or closer to it than `gap`.
    pub fn touches(&self, (x, y): Point, gap: f32) -> bool {
        let mut inside = false;
        let n = self.dots.len();
        for i in 0..n {
            let (a, b) = (self.dots[i], self.dots[(i + 1) % n]);
            if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                inside = !inside;
            }
        }
        inside || self.dots.iter().any(|p| (p.0 - x).hypot(p.1 - y) < gap)
    }
}

fn on_curve(from: Point, a: Point, b: Point, to: Point, t: f32) -> Point {
    let u = 1.0 - t;
    let at = |p: fn(Point) -> f32| {
        u * u * u * p(from) + 3.0 * u * u * t * p(a) + 3.0 * u * t * t * p(b) + t * t * t * p(to)
    };
    (at(|p| p.0), at(|p| p.1))
}

pub fn bounds(points: impl Iterator<Item = Point>) -> [f32; 4] {
    points.fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |[l, t, r, b], (x, y)| {
        [l.min(x), t.min(y), r.max(x), b.max(y)]
    })
}
