//! Where shapes go on the slide, through the groups that hold them.

use crate::deck::{Frame, Rect};
use crate::fill::Turn;

pub(crate) const EMU_PER_POINT: f64 = 12700.0;

/// A rectangle in points on the slide.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Place {
    /// Where this place shows once a group at `group` is turned: its centre
    /// moves about the group's, and its size stays.
    pub fn turned(self, turn: Turn, group: Place) -> Place {
        let [cx, cy] = group.centre();
        let [x, y] = self.centre();
        let [flip_x, flip_y] = turn.flip.map(|f| if f { -1.0 } else { 1.0 });
        let [dx, dy] = [(x - cx) * flip_x, (y - cy) * flip_y];
        let (sin, cos) = turn.rotation.to_radians().sin_cos();
        Place {
            x: cx + dx * cos - dy * sin - self.width / 2.0,
            y: cy + dx * sin + dy * cos - self.height / 2.0,
            ..self
        }
    }

    fn centre(self) -> [f64; 2] {
        [self.x + self.width / 2.0, self.y + self.height / 2.0]
    }
}

/// Where a space's shapes go on the slide: slide EMU are the space's EMU
/// times `scale`, plus `offset`.
#[derive(Clone, Copy)]
pub(crate) struct Space {
    scale: [f64; 2],
    offset: [f64; 2],
}

impl Space {
    pub fn slide() -> Space {
        Space {
            scale: [1.0; 2],
            offset: [0.0; 2],
        }
    }

    /// A frame on the slide, in points.
    pub fn place(&self, frame: &Frame) -> Place {
        let [x, y] = self.emu([frame.x, frame.y]);
        Place {
            x: x / EMU_PER_POINT,
            y: y / EMU_PER_POINT,
            width: frame.width as f64 * self.scale[0] / EMU_PER_POINT,
            height: frame.height as f64 * self.scale[1] / EMU_PER_POINT,
        }
    }

    fn emu(&self, [x, y]: [i64; 2]) -> [f64; 2] {
        [
            self.offset[0] + x as f64 * self.scale[0],
            self.offset[1] + y as f64 * self.scale[1],
        ]
    }

    /// The space a group places its shapes in: the child space's rectangle
    /// is stretched over the group's frame.
    pub fn within(&self, frame: &Frame, child: Option<Rect>) -> Space {
        let [x, y] = self.emu([frame.x, frame.y]);
        let child = child.unwrap_or(Rect {
            x: frame.x,
            y: frame.y,
            width: frame.width,
            height: frame.height,
        });
        // A child space with no extent places nothing, so it keeps the
        // scale of the space around it.
        let scale = |outer: i64, child: i64, around: f64| match child {
            0 => around,
            _ => outer as f64 * around / child as f64,
        };
        let scale = [
            scale(frame.width, child.width, self.scale[0]),
            scale(frame.height, child.height, self.scale[1]),
        ];
        Space {
            offset: [x - child.x as f64 * scale[0], y - child.y as f64 * scale[1]],
            scale,
        }
    }
}

/// A number in CSS, to a thousandth.
pub(crate) fn css(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    format!("{}", rounded + 0.0)
}
