//! Shapes of the pointer, drawn by us. They are in DIPs and the place that
//! they point with is at zero.

use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Interface, PCWSTR, Result};
use windows_numerics::Vector2;

type Point = (f32, f32);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Shape {
    Arrow,
    Hand,
    Text,
    Wait,
    /// An arrow with the ring for waiting.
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

/// Parts of a shape. They lie over each other and have one common edge.
enum Piece {
    /// With rounded corners.
    Polygon(Vec<Point>, f32),
    /// A line of this width with round ends.
    Line(Vec<Point>, f32),
    /// Middle, radius and width of the line.
    Ring(Point, f32, f32),
}

impl Shape {
    pub const ALL: [(Shape, PCWSTR); 14] = [
        (Shape::Arrow, IDC_ARROW),
        (Shape::Hand, IDC_HAND),
        (Shape::Text, IDC_IBEAM),
        (Shape::Wait, IDC_WAIT),
        (Shape::Busy, IDC_APPSTARTING),
        (Shape::Cross, IDC_CROSS),
        (Shape::Horizontal, IDC_SIZEWE),
        (Shape::Vertical, IDC_SIZENS),
        (Shape::Falling, IDC_SIZENWSE),
        (Shape::Rising, IDC_SIZENESW),
        (Shape::Move, IDC_SIZEALL),
        (Shape::No, IDC_NO),
        (Shape::Help, IDC_HELP),
        (Shape::Up, IDC_UPARROW),
    ];

    /// Which way the body goes from the place that it points with. Zero for
    /// what must not bend.
    pub fn body(self) -> Point {
        const ASLANT: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Shape::Arrow | Shape::Busy | Shape::Help => (ASLANT, ASLANT),
            Shape::Hand | Shape::Up => (0.0, 1.0),
            _ => (0.0, 0.0),
        }
    }

    /// Where the light falls from and to.
    pub fn light(self) -> (Point, Point) {
        match self {
            Shape::Arrow | Shape::Busy | Shape::Help => ((1.0, 1.0), (13.0, 13.0)),
            Shape::Hand => ((-3.0, 2.0), (10.0, 22.0)),
            Shape::Up => ((-3.0, 0.0), (3.0, 20.0)),
            _ => ((-8.0, -8.0), (8.0, 8.0)),
        }
    }

    /// Where the ring for waiting is.
    pub fn ring(self) -> Option<Point> {
        match self {
            Shape::Wait => Some((0.0, 0.0)),
            Shape::Busy => Some((19.0, 19.0)),
            _ => None,
        }
    }

    /// Where a small badge fits, for shapes that can have one.
    pub fn badge(self) -> Option<Point> {
        match self {
            Shape::Arrow => Some((18.5, 18.5)),
            Shape::Hand => Some((14.0, 22.0)),
            Shape::Text => Some((10.0, 12.0)),
            _ => None,
        }
    }

    fn pieces(self) -> Vec<Piece> {
        use Piece::*;
        match self {
            Shape::Arrow | Shape::Busy => vec![arrow()],
            Shape::Hand => vec![
                Line(vec![(0.0, 2.0), (0.0, 13.0)], 4.2),
                Line(vec![(4.0, 9.2), (4.0, 14.0)], 4.2),
                Line(vec![(7.8, 10.2), (7.8, 14.0)], 4.0),
                Line(vec![(11.2, 11.6), (11.2, 15.0)], 3.6),
                Line(vec![(-4.6, 12.6), (-0.4, 17.4)], 4.0),
                Polygon(
                    vec![
                        (-2.1, 11.0),
                        (13.0, 12.5),
                        (13.0, 18.0),
                        (10.4, 23.0),
                        (1.6, 23.0),
                        (-3.4, 16.5),
                    ],
                    2.4,
                ),
            ],
            Shape::Text => vec![
                Line(vec![(0.0, -7.5), (0.0, 7.5)], 1.7),
                Line(vec![(-3.2, -9.4), (-1.2, -9.0), (0.0, -7.5)], 1.7),
                Line(vec![(3.2, -9.4), (1.2, -9.0), (0.0, -7.5)], 1.7),
                Line(vec![(-3.2, 9.4), (-1.2, 9.0), (0.0, 7.5)], 1.7),
                Line(vec![(3.2, 9.4), (1.2, 9.0), (0.0, 7.5)], 1.7),
            ],
            Shape::Wait => Vec::new(),
            Shape::Cross => vec![
                Line(vec![(-9.5, 0.0), (9.5, 0.0)], 1.7),
                Line(vec![(0.0, -9.5), (0.0, 9.5)], 1.7),
            ],
            Shape::Horizontal => vec![both_ways(0.0, 5.2)],
            Shape::Vertical => vec![both_ways(90.0, 5.2)],
            Shape::Falling => vec![both_ways(45.0, 5.2)],
            Shape::Rising => vec![both_ways(-45.0, 5.2)],
            Shape::Move => vec![both_ways(0.0, 3.9), both_ways(90.0, 3.9)],
            Shape::No => vec![
                Ring((0.0, 0.0), 8.0, 3.0),
                Line(vec![(-5.4, -5.4), (5.4, 5.4)], 2.8),
            ],
            Shape::Help => {
                let (x, y) = (20.0, 14.0);
                let bow = (0..=10).map(|step| {
                    let angle = (-170.0 + step as f32 * 23.5_f32).to_radians();
                    (x + 3.0 * angle.cos(), y + 3.0 * angle.sin())
                });
                vec![
                    arrow(),
                    Line(bow.chain([(x, y + 5.6)]).collect(), 2.0),
                    Line(vec![(x, y + 9.2), (x, y + 9.3)], 2.3),
                ]
            }
            Shape::Up => vec![Polygon(
                vec![
                    (0.0, -0.5),
                    (7.0, 8.0),
                    (2.0, 8.0),
                    (2.0, 20.0),
                    (-2.0, 20.0),
                    (-2.0, 8.0),
                    (-7.0, 8.0),
                ],
                1.4,
            )],
        }
    }

    pub fn outlines(self, factory: &ID2D1Factory) -> Result<Vec<Outline>> {
        let pieces = self.pieces().into_iter();
        pieces.map(|piece| piece.outline(factory)).collect()
    }
}

fn arrow() -> Piece {
    let wings = vec![(-0.6, -0.6), (17.2, 6.6), (9.0, 9.0), (6.6, 17.2)];
    Piece::Polygon(wings, 2.2)
}

/// An arrow with a head of this size at both ends, turned by these degrees.
fn both_ways(degrees: f32, head: f32) -> Piece {
    let neck = head - 10.8;
    let half = [
        (-11.0, 0.0),
        (neck, -head),
        (neck, -1.5),
        (-neck, -1.5),
        (-neck, -head),
    ];
    let other = half.map(|(x, y): Point| (-x, -y));
    let (sin, cos) = degrees.to_radians().sin_cos();
    let points = half.into_iter().chain(other);
    let turned = points.map(|(x, y)| (x * cos - y * sin, x * sin + y * cos));
    Piece::Polygon(turned.collect(), 1.2)
}

/// What is drawn of one piece: a filled shape, or a line of this width.
pub struct Outline {
    pub path: ID2D1Geometry,
    pub width: Option<f32>,
}

impl Piece {
    fn outline(&self, factory: &ID2D1Factory) -> Result<Outline> {
        let (path, width) = match self {
            Piece::Polygon(points, radius) => (polygon(factory, points, *radius)?, None),
            Piece::Line(points, width) => (line(factory, points)?, Some(*width)),
            Piece::Ring(middle, radius, width) => {
                let circle = D2D1_ELLIPSE {
                    point: vector(*middle),
                    radiusX: *radius,
                    radiusY: *radius,
                };
                let circle = unsafe { factory.CreateEllipseGeometry(&circle)? };
                (circle.cast()?, Some(*width))
            }
        };
        Ok(Outline { path, width })
    }
}

fn line(factory: &ID2D1Factory, points: &[Point]) -> Result<ID2D1Geometry> {
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(vector(points[0]), D2D1_FIGURE_BEGIN_HOLLOW);
        let rest = points[1..].iter();
        rest.for_each(|point| sink.AddLine(vector(*point)));
        sink.EndFigure(D2D1_FIGURE_END_OPEN);
        sink.Close()?;
        path.cast()
    }
}

/// Corners are cut at this distance and replaced by a curve.
fn polygon(factory: &ID2D1Factory, points: &[Point], radius: f32) -> Result<ID2D1Geometry> {
    let towards = |from: Point, to: Point| {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let length = x.hypot(y);
        let part = (radius / length).min(0.5);
        (from.0 + x * part, from.1 + y * part)
    };
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        let count = points.len();
        for (index, &corner) in points.iter().enumerate() {
            let before = towards(corner, points[(index + count - 1) % count]);
            let after = towards(corner, points[(index + 1) % count]);
            if index == 0 {
                sink.BeginFigure(vector(before), D2D1_FIGURE_BEGIN_FILLED);
            } else {
                sink.AddLine(vector(before));
            }
            sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                point1: vector(corner),
                point2: vector(after),
            });
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        path.cast()
    }
}

/// Lines with round ends and corners.
pub fn round(factory: &ID2D1Factory) -> Result<ID2D1StrokeStyle> {
    let style = D2D1_STROKE_STYLE_PROPERTIES {
        startCap: D2D1_CAP_STYLE_ROUND,
        endCap: D2D1_CAP_STYLE_ROUND,
        lineJoin: D2D1_LINE_JOIN_ROUND,
        ..Default::default()
    };
    unsafe { factory.CreateStrokeStyle(&style, None) }
}

pub fn vector((x, y): Point) -> Vector2 {
    Vector2 { x, y }
}
