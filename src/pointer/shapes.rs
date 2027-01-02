//! Shapes of the pointer, drawn by us. They are in DIPs and the place that
//! they point with is at zero. A shape is described by the distance from its
//! edge, which is below zero inside.

type Point = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Arrow,
    Hand,
    Text,
    Wait,
    /// An arrow with a small curl for waiting.
    Busy,
    Cross,
    Horizontal,
    Vertical,
    /// From the left upper corner to the right lower one.
    Falling,
    Rising,
    Move,
    No,
    Help,
    Up,
}

/// One thing with a common edge.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    /// The shape itself. Waiting has only the curl.
    Body(Shape),
    /// An open ring that gets thinner. It turns around zero.
    Curl,
    /// The question mark of the help.
    Question,
    /// Under a badge this wide and high, in tenths of a DIP. Its middle is
    /// at zero.
    Pill(i32, i32),
}

/// What a part is put together from.
enum Piece {
    /// With corners rounded from this distance.
    Polygon(Vec<Point>, f32),
    /// The same, but this much larger on all sides.
    Plump(Vec<Point>, f32, f32),
    /// A line with round ends, with its width at each point.
    Line(Vec<(Point, f32)>),
}

impl Shape {
    pub const ALL: [Shape; 14] = [
        Shape::Arrow,
        Shape::Hand,
        Shape::Text,
        Shape::Wait,
        Shape::Busy,
        Shape::Cross,
        Shape::Horizontal,
        Shape::Vertical,
        Shape::Falling,
        Shape::Rising,
        Shape::Move,
        Shape::No,
        Shape::Help,
        Shape::Up,
    ];

    /// Which way it points, in radians. None for what does not turn.
    pub fn direction(self) -> Option<f32> {
        match self {
            Shape::Arrow | Shape::Busy | Shape::Help => Some((-1.0_f32).atan2(-0.72)),
            Shape::Hand | Shape::Up | Shape::Text => Some(-std::f32::consts::FRAC_PI_2),
            _ => None,
        }
    }

    /// Where the curl for waiting is and how large.
    pub fn curl(self) -> Option<(Point, f32)> {
        match self {
            Shape::Wait => Some(((0.0, 0.0), 1.0)),
            Shape::Busy => Some(((18.5, 19.5), 0.56)),
            _ => None,
        }
    }

    /// Where the left end of a badge fits, for shapes that can have one.
    pub fn badge(self) -> Option<Point> {
        match self {
            Shape::Arrow => Some((15.0, 23.0)),
            Shape::Hand => Some((13.0, 27.0)),
            Shape::Text => Some((7.0, 14.0)),
            _ => None,
        }
    }
}

impl Part {
    /// Half of the width and height of the area that it fits into.
    pub fn reach(self) -> f32 {
        match self {
            Part::Pill(width, height) => width.max(height) as f32 / 20.0 + 6.0,
            _ => 32.0,
        }
    }

    /// How far each point is from the edge.
    pub fn distance(self) -> impl Fn(Point) -> f32 {
        /// Pieces flow into each other this far.
        const FLOW: f32 = 0.9;
        let pieces: Vec<Flat> = self.pieces().into_iter().map(Piece::flat).collect();
        move |at| {
            let all = pieces.iter().map(|piece| piece.distance(at));
            all.reduce(|a, b| {
                let near = (1.0 - (a - b).abs() / FLOW).max(0.0);
                a.min(b) - near * near * FLOW / 4.0
            })
            .unwrap_or(f32::MAX)
        }
    }

    fn pieces(self) -> Vec<Piece> {
        match self {
            Part::Body(shape) => body(shape),
            Part::Curl => {
                const STEPS: i32 = 40;
                let points = (0..=STEPS).map(|step| {
                    let part = step as f32 / STEPS as f32;
                    let (sin, cos) = (part * 285.0_f32).to_radians().sin_cos();
                    ((8.2 * cos, 8.2 * sin), 1.0 + 3.6 * part)
                });
                vec![Piece::Line(points.collect())]
            }
            Part::Question => {
                let (x, y) = QUESTION;
                let bow = (0..=14).map(|step| {
                    let angle = (-175.0 + step as f32 * 18.0_f32).to_radians();
                    (x + 2.5 * angle.cos(), y - 1.9 + 2.5 * angle.sin())
                });
                vec![
                    line(&bow.chain([(x, y + 1.9)]).collect::<Vec<_>>(), 1.7),
                    line(&[(x, y + 4.6), (x, y + 4.7)], 2.0),
                ]
            }
            Part::Pill(width, height) => {
                let (x, y) = (width as f32 / 20.0, height as f32 / 20.0);
                vec![line(&[(y - x, 0.0), (x - y, 0.0)], 2.0 * y)]
            }
        }
    }
}

/// The middle of the question mark.
const QUESTION: Point = (12.6, 12.6);

fn body(shape: Shape) -> Vec<Piece> {
    use Piece::*;
    match shape {
        Shape::Arrow | Shape::Busy => vec![Plump(
            vec![(0.9, 0.1), (19.2, 14.9), (8.9, 15.6), (3.3, 23.4)],
            3.4,
            1.6,
        )],
        Shape::Hand => vec![
            line(&[(0.3, 2.2), (0.3, 14.0)], 4.3),
            line(&[(4.5, 10.3), (4.5, 15.0)], 4.3),
            line(&[(8.4, 11.1), (8.4, 15.0)], 4.1),
            line(&[(11.9, 12.5), (11.9, 16.5)], 3.7),
            line(&[(-4.6, 13.9), (-0.6, 18.4)], 4.1),
            Polygon(
                vec![
                    (-1.9, 11.0),
                    (13.8, 12.6),
                    (13.8, 18.6),
                    (12.2, 25.0),
                    (0.4, 25.0),
                    (-3.6, 16.6),
                ],
                4.6,
            ),
        ],
        Shape::Text => vec![line(&[(0.0, -9.5), (0.0, 9.5)], 2.5)],
        Shape::Wait => Vec::new(),
        Shape::Cross => vec![
            line(&[(-10.0, 0.0), (10.0, 0.0)], 2.3),
            line(&[(0.0, -10.0), (0.0, 10.0)], 2.3),
        ],
        Shape::Horizontal => both_ways(0.0, 11.0),
        Shape::Vertical => both_ways(90.0, 11.0),
        Shape::Falling => both_ways(45.0, 11.0),
        Shape::Rising => both_ways(-45.0, 11.0),
        Shape::Move => {
            let mut all = both_ways(0.0, 12.0);
            all.append(&mut both_ways(90.0, 12.0));
            all
        }
        Shape::No => {
            let ring = (0..=48).map(|step| {
                let (sin, cos) = (step as f32 * 7.5_f32).to_radians().sin_cos();
                (8.2 * cos, 8.2 * sin)
            });
            vec![
                line(&ring.collect::<Vec<_>>(), 3.1),
                line(&[(-5.6, -5.6), (5.6, 5.6)], 2.9),
            ]
        }
        Shape::Help => {
            // A drop: around the question mark and narrow at the tip.
            let (x, y) = QUESTION;
            let round = (0..=24).map(|step| {
                let angle = (-65.0 + step as f32 * 11.667_f32 * 0.786).to_radians();
                (x + 9.4 * angle.cos(), y + 9.4 * angle.sin())
            });
            vec![Polygon(round.chain([(-1.1, -1.1)]).collect(), 2.4)]
        }
        Shape::Up => vec![
            line(&[(0.0, 1.4), (0.0, 20.0)], 2.7),
            line(&[(-5.4, 6.9), (0.0, 1.4), (5.4, 6.9)], 2.7),
        ],
    }
}

fn line(points: &[Point], width: f32) -> Piece {
    Piece::Line(points.iter().map(|point| (*point, width)).collect())
}

/// An arrow with two small heads, turned by these degrees.
fn both_ways(degrees: f32, half: f32) -> Vec<Piece> {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let turned = |points: &[Point], width| {
        let turn = |(x, y): &Point| (x * cos - y * sin, x * sin + y * cos);
        line(&points.iter().map(turn).collect::<Vec<_>>(), width)
    };
    let head = |side: f32| {
        let (end, back) = (side * half, side * (half - 3.7));
        turned(&[(back, -3.7), (end, 0.0), (back, 3.7)], 2.4)
    };
    vec![
        turned(&[(-half, 0.0), (half, 0.0)], 2.4),
        head(1.0),
        head(-1.0),
    ]
}

/// A piece made only of straight lines.
enum Flat {
    /// Its points, and how much larger it is.
    Polygon(Vec<Point>, f32),
    Line(Vec<(Point, f32)>),
}

impl Piece {
    fn flat(self) -> Flat {
        match self {
            Piece::Polygon(points, radius) => Flat::Polygon(rounded(&points, radius), 0.0),
            Piece::Plump(points, radius, grow) => Flat::Polygon(rounded(&points, radius), grow),
            Piece::Line(points) => Flat::Line(points),
        }
    }
}

/// Corners are cut at this distance and replaced by a curve.
fn rounded(points: &[Point], radius: f32) -> Vec<Point> {
    const STEPS: i32 = 10;
    let between =
        |a: Point, b: Point, part: f32| (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part);
    let towards = |from: Point, to: Point| {
        let length = (to.0 - from.0).hypot(to.1 - from.1);
        between(from, to, (radius / length).min(0.5))
    };
    let count = points.len();
    let corners = points.iter().enumerate();
    corners
        .flat_map(|(index, &corner)| {
            let before = towards(corner, points[(index + count - 1) % count]);
            let after = towards(corner, points[(index + 1) % count]);
            (0..=STEPS).map(move |step| {
                let part = step as f32 / STEPS as f32;
                let (a, b) = (between(before, corner, part), between(corner, after, part));
                between(a, b, part)
            })
        })
        .collect()
}

impl Flat {
    fn distance(&self, at: Point) -> f32 {
        match self {
            Flat::Polygon(points, grow) => {
                let mut inside = false;
                let mut nearest = f32::MAX;
                let ends = points.iter().zip(points.iter().cycle().skip(1));
                for (&a, &b) in ends.take(points.len()) {
                    nearest = nearest.min(from_line(at, a, b).0);
                    let crosses = (a.1 > at.1) != (b.1 > at.1);
                    if crosses && at.0 < a.0 + (at.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                        inside = !inside;
                    }
                }
                (if inside { -nearest } else { nearest }) - grow
            }
            Flat::Line(points) => points
                .windows(2)
                .map(|ends| {
                    let [(a, from), (b, to)] = [ends[0], ends[1]];
                    let (distance, part) = from_line(at, a, b);
                    distance - (from + (to - from) * part) / 2.0
                })
                .fold(f32::MAX, f32::min),
        }
    }
}

/// How far the place is from the line, and at what part of it.
fn from_line(at: Point, a: Point, b: Point) -> (f32, f32) {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let (to_x, to_y) = (at.0 - a.0, at.1 - a.1);
    let length = x * x + y * y;
    let part = if length > 0.0 {
        ((to_x * x + to_y * y) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((to_x - x * part).hypot(to_y - y * part), part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shape_covers_the_place_that_it_points_with() {
        for shape in [Shape::Arrow, Shape::Hand, Shape::Help, Shape::Up] {
            let distance = Part::Body(shape).distance();
            assert!(distance((0.0, 0.0)).abs() < 1.0, "{shape:?}");
            assert!(distance((-4.0, -4.0)) > 2.0, "{shape:?}");
        }
    }
}
