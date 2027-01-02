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
    ZoomIn,
    ZoomOut,
    /// An open hand over what can be moved.
    Grab,
    Grabbing,
    /// Of a table.
    Cell,
    Copy,
    Link,
    /// For text written from top to bottom.
    SideText,
    Columns,
    Rows,
    /// Everything moves with the mouse: to all sides, or only along one line.
    Roll,
    RollSideways,
    RollUpright,
}

/// What is drawn on a shape.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sign {
    Question,
    Plus,
    Minus,
    Link,
}

/// One thing with a common edge.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    /// The shape itself. Waiting has only the curl.
    Body(Shape),
    /// An open ring that gets thinner. It turns around zero.
    Curl,
    Sign(Sign),
    /// Under a sign next to the arrow.
    Coin,
    Bead,
    Dot,
    Ring,
    /// A drop of water, its middle is at zero.
    Drop,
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
    pub const ALL: [Shape; 27] = [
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
        Shape::ZoomIn,
        Shape::ZoomOut,
        Shape::Grab,
        Shape::Grabbing,
        Shape::Cell,
        Shape::Copy,
        Shape::Link,
        Shape::SideText,
        Shape::Columns,
        Shape::Rows,
        Shape::Roll,
        Shape::RollSideways,
        Shape::RollUpright,
    ];

    /// Which way it points, in radians. None for what does not turn.
    pub fn direction(self) -> Option<f32> {
        match self {
            Shape::Arrow | Shape::Busy | Shape::Help | Shape::Copy | Shape::Link => {
                Some((-1.0_f32).atan2(-0.72))
            }
            Shape::Hand | Shape::Up | Shape::Text | Shape::Grab | Shape::Grabbing => {
                Some(-std::f32::consts::FRAC_PI_2)
            }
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

    /// A sign on it and where.
    pub fn sign(self) -> Option<(Sign, Point)> {
        match self {
            Shape::Help => Some((Sign::Question, (12.6, 12.6))),
            Shape::ZoomIn => Some((Sign::Plus, (0.0, 0.0))),
            Shape::ZoomOut => Some((Sign::Minus, (0.0, 0.0))),
            Shape::Copy => Some((Sign::Plus, COIN)),
            Shape::Link => Some((Sign::Link, COIN)),
            _ => None,
        }
    }

    /// Where the coin under the sign is.
    pub fn coin(self) -> Option<Point> {
        matches!(self, Shape::Copy | Shape::Link).then_some(COIN)
    }

    /// What appears beside it goes here.
    pub fn beside(self) -> Point {
        match self {
            Shape::Arrow | Shape::Busy | Shape::Help | Shape::Copy | Shape::Link => (25.0, 6.0),
            Shape::Hand => (22.0, 8.0),
            Shape::Text => (11.0, 0.0),
            _ => (20.0, 0.0),
        }
    }

    /// Where the left end of a badge fits, for shapes that can have one.
    pub fn badge(self) -> Option<Point> {
        match self {
            Shape::Arrow => Some((15.0, 23.0)),
            Shape::Hand => Some((13.0, 27.0)),
            Shape::Text => Some((7.0, 14.0)),
            Shape::Grab | Shape::Grabbing | Shape::ZoomIn | Shape::ZoomOut => Some((12.0, 20.0)),
            _ => None,
        }
    }
}

impl Part {
    /// Half of the width and height of the area that it fits into.
    pub fn reach(self) -> f32 {
        match self {
            Part::Pill(width, height) => width.max(height) as f32 / 20.0 + 6.0,
            Part::Body(_) => 32.0,
            _ => 18.0,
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
            Part::Sign(sign) => signs(sign),
            Part::Coin => vec![dot(5.6)],
            Part::Bead => vec![dot(3.6)],
            Part::Dot => vec![dot(1.0)],
            Part::Ring => vec![ring(10.0, 1.7)],
            Part::Drop => {
                let round = (0..=24).map(|step| {
                    let angle = (-38.0 + step as f32 * 256.0 / 24.0_f32).to_radians();
                    (6.6 * angle.cos(), 2.6 + 6.6 * angle.sin())
                });
                vec![Piece::Polygon(round.chain([(0.0, -9.6)]).collect(), 1.6)]
            }
            Part::Pill(width, height) => {
                let (x, y) = (width as f32 / 20.0, height as f32 / 20.0);
                vec![line(&[(y - x, 0.0), (x - y, 0.0)], 2.0 * y)]
            }
        }
    }
}

/// Where the sign next to the arrow is.
const COIN: Point = (18.5, 19.5);

fn signs(sign: Sign) -> Vec<Piece> {
    match sign {
        Sign::Question => {
            let bow = (0..=14).map(|step| {
                let angle = (-175.0 + step as f32 * 18.0_f32).to_radians();
                (2.5 * angle.cos(), 2.5 * angle.sin() - 1.9)
            });
            vec![
                line(&bow.chain([(0.0, 1.9)]).collect::<Vec<_>>(), 1.7),
                line(&[(0.0, 4.6), (0.0, 4.7)], 2.0),
            ]
        }
        Sign::Plus => vec![
            line(&[(-2.7, 0.0), (2.7, 0.0)], 1.8),
            line(&[(0.0, -2.7), (0.0, 2.7)], 1.8),
        ],
        Sign::Minus => vec![line(&[(-2.9, 0.0), (2.9, 0.0)], 1.8)],
        Sign::Link => vec![
            line(&[(-2.2, 2.2), (2.0, -2.0)], 1.5),
            line(&[(-1.2, -2.2), (2.2, -2.2), (2.2, 1.2)], 1.5),
        ],
    }
}

fn body(shape: Shape) -> Vec<Piece> {
    use Piece::*;
    match shape {
        Shape::Arrow | Shape::Busy | Shape::Copy | Shape::Link => vec![Plump(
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
        Shape::No => vec![ring(8.2, 3.1), line(&[(-5.6, -5.6), (5.6, 5.6)], 2.9)],
        Shape::Help => {
            // A drop: around the question mark and narrow at the tip.
            let (x, y) = (12.6, 12.6);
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
        Shape::ZoomIn | Shape::ZoomOut => {
            vec![dot(8.3), line(&[(5.0, 5.0), (13.2, 13.2)], 4.1)]
        }
        Shape::Grab => vec![
            line(&[(-5.4, 1.0), (-7.0, -6.6)], 3.9),
            line(&[(-1.9, 0.0), (-2.5, -9.3)], 4.0),
            line(&[(1.9, 0.0), (2.2, -9.1)], 4.0),
            line(&[(5.5, 1.0), (6.7, -6.4)], 3.7),
            line(&[(-4.6, 6.4), (-9.9, 1.5)], 3.9),
            Polygon(
                vec![
                    (-7.5, -1.5),
                    (7.6, -1.5),
                    (7.6, 5.0),
                    (5.0, 11.0),
                    (-3.6, 11.0),
                    (-7.4, 5.0),
                ],
                4.0,
            ),
        ],
        Shape::Grabbing => vec![
            line(&[(-5.4, 1.0), (-5.4, -2.3)], 4.0),
            line(&[(-1.7, 0.0), (-1.7, -3.7)], 4.1),
            line(&[(2.1, 0.0), (2.1, -3.4)], 4.1),
            line(&[(5.7, 1.0), (5.7, -2.0)], 3.8),
            line(&[(-4.6, 6.0), (-7.6, 2.5)], 4.1),
            Polygon(
                vec![
                    (-7.4, -1.5),
                    (7.6, -1.5),
                    (7.6, 5.0),
                    (5.0, 10.4),
                    (-3.6, 10.4),
                    (-7.4, 5.0),
                ],
                4.0,
            ),
        ],
        Shape::Cell => vec![
            line(&[(-6.0, 0.0), (6.0, 0.0)], 5.0),
            line(&[(0.0, -6.0), (0.0, 6.0)], 5.0),
        ],
        Shape::SideText => vec![line(&[(-9.5, 0.0), (9.5, 0.0)], 2.5)],
        Shape::Columns | Shape::Rows => {
            let turned = shape == Shape::Rows;
            let turn = |(x, y): Point| if turned { (y, x) } else { (x, y) };
            let mut all = Vec::new();
            for side in [1.0, -1.0] {
                let bar = [(side * 2.4, -8.0), (side * 2.4, 8.0)].map(turn);
                let back = side * 7.3;
                let head = [(back, -3.4), (side * 10.8, 0.0), (back, 3.4)].map(turn);
                let neck = [(side * 2.4, 0.0), (side * 10.8, 0.0)].map(turn);
                all.extend([line(&bar, 2.2), line(&head, 2.2), line(&neck, 2.2)]);
            }
            all
        }
        Shape::Roll | Shape::RollSideways | Shape::RollUpright => {
            let mut all = vec![dot(2.6)];
            for quarter in 0..4 {
                let sideways = quarter % 2 == 0;
                if shape == Shape::RollSideways && !sideways
                    || shape == Shape::RollUpright && sideways
                {
                    continue;
                }
                let (sin, cos) = (quarter as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
                let head = [(7.2, -3.6), (10.8, 0.0), (7.2, 3.6)];
                let head = head.map(|(x, y)| (x * cos - y * sin, x * sin + y * cos));
                all.push(line(&head, 2.6));
            }
            all
        }
    }
}

fn line(points: &[Point], width: f32) -> Piece {
    Piece::Line(points.iter().map(|point| (*point, width)).collect())
}

fn dot(radius: f32) -> Piece {
    line(&[(0.0, 0.0), (0.0, 0.0)], 2.0 * radius)
}

fn ring(radius: f32, width: f32) -> Piece {
    let points = (0..=48).map(|step| {
        let (sin, cos) = (step as f32 * 7.5_f32).to_radians().sin_cos();
        (radius * cos, radius * sin)
    });
    line(&points.collect::<Vec<_>>(), width)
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
