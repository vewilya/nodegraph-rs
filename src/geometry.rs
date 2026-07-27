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

#[cfg(test)]
mod tests {
    use super::*;

    fn node(x: f32, y: f32, w: f32, h: f32) -> Node {
        Node {
            id: "n".to_string(),
            title: "N".to_string(),
            subtitle: None,
            color: None,
            dx: 0.0,
            dy: 0.0,
            comment_left: None,
            comment_right: None,
            x,
            y,
            w,
            h,
            rank: 0,
        }
    }

    #[test]
    fn right_connects_source_east_edge_to_target_west_edge() {
        let a = node(0.0, 0.0, 100.0, 40.0);
        let b = node(200.0, 10.0, 100.0, 20.0);
        assert_eq!(edge_points(&a, &b, Direction::Right), (100.0, 20.0, 200.0, 20.0));
    }

    #[test]
    fn left_connects_source_west_edge_to_target_east_edge() {
        let a = node(200.0, 0.0, 100.0, 40.0);
        let b = node(0.0, 10.0, 100.0, 20.0);
        assert_eq!(edge_points(&a, &b, Direction::Left), (200.0, 20.0, 100.0, 20.0));
    }

    #[test]
    fn down_connects_source_south_edge_to_target_north_edge() {
        let a = node(0.0, 0.0, 40.0, 100.0);
        let b = node(10.0, 200.0, 20.0, 100.0);
        assert_eq!(edge_points(&a, &b, Direction::Down), (20.0, 100.0, 20.0, 200.0));
    }

    #[test]
    fn up_connects_source_north_edge_to_target_south_edge() {
        let a = node(0.0, 200.0, 40.0, 100.0);
        let b = node(10.0, 0.0, 20.0, 100.0);
        assert_eq!(edge_points(&a, &b, Direction::Up), (20.0, 200.0, 20.0, 100.0));
    }
}
