//! Computes the connection points for an edge between two node boxes,
//! based on the diagram's flow direction.

use crate::model::{Direction, Node};

pub fn edge_points(source: &Node, target: &Node, direction: Direction) -> (f32, f32, f32, f32) {
    match direction {
        Direction::Right => (
            source.x + source.w,
            source.y + source.h / 2.0,
            target.x,
            target.y + target.h / 2.0,
        ),
        Direction::Left => (
            source.x,
            source.y + source.h / 2.0,
            target.x + target.w,
            target.y + target.h / 2.0,
        ),
        Direction::Down => (
            source.x + source.w / 2.0,
            source.y + source.h,
            target.x + target.w / 2.0,
            target.y,
        ),
        Direction::Up => (
            source.x + source.w / 2.0,
            source.y,
            target.x + target.w / 2.0,
            target.y + target.h,
        ),
    }
}
