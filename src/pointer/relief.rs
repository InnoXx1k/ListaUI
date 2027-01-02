//! Gives a flat part its volume. It is counted once for each part, and the
//! pictures are then only painted from it.

use super::shapes::Part;

/// Places in one DIP.
const FINE: f32 = 3.0;
/// How far from the edge the surface still rises, in DIPs.
const SLOPE: f32 = 5.5;
/// How far from the edge its shadow is seen.
const SHADOW: f32 = 4.5;

/// One place of the surface.
#[derive(Clone, Copy, Default)]
pub struct Place {
    /// From the edge in DIPs, below zero inside.
    pub distance: f32,
    /// How steep the surface is to the right and down.
    pub steep: (f32, f32),
}

pub struct Relief {
    places: Vec<Place>,
    side: usize,
    reach: f32,
    /// What is drawn with its shadow: left, top, right and bottom in DIPs.
    pub area: [f32; 4],
}

impl Relief {
    pub fn new(part: Part) -> Self {
        let reach = part.reach();
        let side = (2.0 * reach * FINE) as usize + 1;
        let distance = part.distance();
        let at = |index: usize| index as f32 / FINE - reach;
        let distances: Vec<f32> = (0..side * side)
            .map(|index| distance((at(index % side), at(index / side))))
            .collect();

        let mut area = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (index, distance) in distances.iter().enumerate() {
            if *distance < SHADOW {
                let (x, y) = (at(index % side), at(index / side));
                let [left, top, right, bottom] = area;
                area = [left.min(x), top.min(y), right.max(x), bottom.max(y)];
            }
        }

        // Thin parts are round as well.
        let deepest = distances.iter().fold(0.0_f32, |deep, one| deep.max(-one));
        let slope = deepest.clamp(0.5, SLOPE);
        let mut height: Vec<f32> = distances
            .iter()
            .map(|distance| {
                let rest = 1.0 - (-distance / slope).clamp(0.0, 1.0);
                slope * (1.0 - rest * rest).sqrt()
            })
            .collect();
        // Without this there would be sharp ridges in the middle.
        let soft = (slope * 0.3 * FINE).round() as usize;
        for _ in 0..3 {
            height = blurred(&height, side, soft);
        }

        let places = (0..side * side).map(|index| {
            let (x, y) = (index % side, index / side);
            let inner = 1..side - 1;
            let steep = if inner.contains(&x) && inner.contains(&y) {
                let between = |a: usize, b: usize| (height[a] - height[b]) * FINE / 2.0;
                (
                    between(index + 1, index - 1),
                    between(index + side, index - side),
                )
            } else {
                (0.0, 0.0)
            };
            Place {
                distance: distances[index],
                steep,
            }
        });
        Self {
            places: places.collect(),
            side,
            reach,
            area,
        }
    }

    /// The surface at this place, which is far away outside of the area.
    pub fn at(&self, (x, y): (f32, f32)) -> Place {
        let (x, y) = ((x + self.reach) * FINE, (y + self.reach) * FINE);
        let last = (self.side - 1) as f32;
        if x < 0.0 || y < 0.0 || x >= last || y >= last {
            return Place {
                distance: f32::MAX,
                ..Place::default()
            };
        }
        let index = y as usize * self.side + x as usize;
        let (x, y) = (x.fract(), y.fract());
        let near = [
            (index, (1.0 - x) * (1.0 - y)),
            (index + 1, x * (1.0 - y)),
            (index + self.side, (1.0 - x) * y),
            (index + self.side + 1, x * y),
        ];
        near.iter().fold(Place::default(), |sum, (index, part)| {
            let one = self.places[*index];
            Place {
                distance: sum.distance + one.distance * part,
                steep: (
                    sum.steep.0 + one.steep.0 * part,
                    sum.steep.1 + one.steep.1 * part,
                ),
            }
        })
    }
}

/// Every place becomes the average of this many on all sides.
fn blurred(from: &[f32], side: usize, soft: usize) -> Vec<f32> {
    let average = |from: &[f32], step: usize, along: fn(usize, usize) -> usize| {
        (0..side * side)
            .map(|index| {
                let here = along(index, side);
                let (before, after) = (soft.min(here), soft.min(side - 1 - here));
                let all = index - before * step..=index + after * step;
                let count = (before + after + 1) as f32;
                all.step_by(step).map(|one| from[one]).sum::<f32>() / count
            })
            .collect::<Vec<f32>>()
    };
    let rows = average(from, 1, |index, side| index % side);
    average(&rows, side, |index, side| index / side)
}
