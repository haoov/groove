//! A line between two points.

use crate::{Color, Frame, Rect, Shape};

impl Frame {
    /// A line `width` wide from `from` to `to`, its ends round.
    pub fn segment(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        let pad = width / 2.0 + 1.0;
        let (x, y) = (from.0.min(to.0) - pad, from.1.min(to.1) - pad);
        let rect = Rect::new(
            x,
            y,
            (from.0 - to.0).abs() + 2.0 * pad,
            (from.1 - to.1).abs() + 2.0 * pad,
        );
        let (cx, cy) = (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0);
        let shape = Shape {
            stroke: width,
            segment: [from.0 - cx, from.1 - cy, to.0 - cx, to.1 - cy],
            ..Shape::default()
        };
        self.shaped(rect, color, shape);
    }
}
