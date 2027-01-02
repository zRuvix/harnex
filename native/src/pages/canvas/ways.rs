//! What lies on a canvas, and the way a wire takes from one thing to another.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Something on the canvas. What Harnex does not know about it is kept as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}
impl Node {
    pub fn all(value: &Value) -> Vec<Self> {
        value.as_array().into_iter().flatten().filter_map(|each| serde_json::from_value(each.clone()).ok()).collect()
    }
    /// The person has a place on it, but is not drawn.
    pub fn shows(&self) -> bool { self.id != harnex_core::YOU }
    pub fn is(&self, what: &str) -> bool { self.rest.get(what).and_then(Value::as_bool).unwrap_or_default() }
    /// How much higher than it has to be.
    pub fn more(&self) -> f32 { self.rest.get("more").and_then(Value::as_f64).unwrap_or_default() as f32 }
    pub fn text(&self) -> &str { self.rest.get("text").and_then(Value::as_str).unwrap_or_default() }
    /// Of a task or a file, the number it has.
    pub fn number(&self) -> Option<i64> { self.id.rsplit_once('-')?.1.parse().ok() }
    /// Where wires come out, and whether they go across there.
    pub fn ports(&self) -> [([f32; 2], bool); 4] { [(port(self, Side::Left), true), (port(self, Side::Right), true), (port(self, Side::Top), false), (port(self, Side::Bottom), false)] }
    pub fn middle(&self) -> [f32; 2] { [self.x + self.w / 2.0, self.y + self.h / 2.0] }
}
#[derive(Clone, Copy, PartialEq)]
enum Side { Left, Right, Top, Bottom }

fn port(node: &Node, side: Side) -> [f32; 2] {
    let [x, y] = node.middle();
    match side { Side::Left => [node.x, y], Side::Right => [node.x + node.w, y], Side::Top => [x, node.y], Side::Bottom => [x, node.y + node.h] }
}
/// The sides that face each other.
fn sides(a: &Node, b: &Node) -> (Side, Side) {
    let across = (b.x - (a.x + a.w)).max(a.x - (b.x + b.w));
    let down = (b.y - (a.y + a.h)).max(a.y - (b.y + b.h));
    let ([ax, ay], [bx, by]) = (a.middle(), b.middle());
    if across >= down { if bx >= ax { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) } } else if by >= ay { (Side::Bottom, Side::Top) } else { (Side::Top, Side::Bottom) }
}
pub fn way(a: &Node, b: &Node, style: &str) -> Vec<[f32; 2]> {
    let (one, two) = sides(a, b);
    between(port(a, one), matches!(one, Side::Left | Side::Right), port(b, two), style)
}
pub fn between(from: [f32; 2], flat: bool, to: [f32; 2], style: &str) -> Vec<[f32; 2]> {
    let ([fx, fy], [tx, ty]) = (from, to);
    match style {
        "straight" => vec![from, to],
        "curve" => {
            let pull = 40f32.max(if flat { (tx - fx).abs() } else { (ty - fy).abs() } * 0.5);
            let ahead = if flat { [if tx < fx { -pull } else { pull }, 0.0] } else { [0.0, if ty < fy { -pull } else { pull }] };
            (0..=28).map(|i| {
                let t = i as f32 / 28.0;
                let u = 1.0 - t;
                let at = |f: f32, a: f32, to: f32| u.powi(3) * f + 3.0 * u * u * t * (f + a) + 3.0 * u * t * t * (to - a) + t.powi(3) * to;
                [at(fx, ahead[0], tx), at(fy, ahead[1], ty)]
            }).collect()
        }
        _ if flat && (fy - ty).abs() < 1.0 || !flat && (fx - tx).abs() < 1.0 => vec![from, to],
        _ if flat => { let x = ((fx + tx) / 2.0).round(); vec![from, [x, fy], [x, ty], to] }
        _ => { let y = ((fy + ty) / 2.0).round(); vec![from, [fx, y], [tx, y], to] }
    }
}
/// The point this far along.
pub fn along(points: &[[f32; 2]], far: f32) -> [f32; 2] {
    let mut left = far;
    for pair in points.windows(2) {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        let long = (bx - ax).hypot(by - ay);
        if left <= long { let t = if long > 0.0 { left / long } else { 0.0 }; return [ax + (bx - ax) * t, ay + (by - ay) * t] }
        left -= long;
    }
    points.last().copied().unwrap_or_default()
}
pub fn length(points: &[[f32; 2]]) -> f32 {
    points.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum()
}
pub fn distance(points: &[[f32; 2]], x: f32, y: f32) -> f32 {
    points.windows(2).map(|pair| {
        let ([ax, ay], [bx, by]) = (pair[0], pair[1]);
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
        (x - ax - dx * t).hypot(y - ay - dy * t)
    }).fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(x: f32, y: f32) -> Node { Node { x, y, w: 100.0, h: 50.0, ..Node::default() } }

    #[test]
    fn a_wire_leaves_where_the_other_one_is() {
        assert_eq!(way(&node(0.0, 0.0), &node(200.0, 0.0), "step"), [[100.0, 25.0], [200.0, 25.0]]);
        assert_eq!(way(&node(0.0, 0.0), &node(200.0, 100.0), "step"), [[100.0, 25.0], [150.0, 25.0], [150.0, 125.0], [200.0, 125.0]]);
        assert_eq!(way(&node(0.0, 0.0), &node(0.0, 200.0), "straight"), [[50.0, 50.0], [50.0, 200.0]]);
    }
    #[test]
    fn half_the_way_is_in_the_middle() {
        let points = way(&node(0.0, 0.0), &node(200.0, 0.0), "step");
        assert_eq!(along(&points, length(&points) / 2.0), [150.0, 25.0]);
        assert_eq!(distance(&points, 150.0, 35.0), 10.0);
    }
    #[test]
    fn what_harnex_does_not_know_is_kept() {
        let was = serde_json::json!([{ "id": "n", "kind": "note", "x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0, "text": "Hi", "fold": true }]);
        assert_eq!(serde_json::to_value(Node::all(&was)).unwrap(), was);
    }
}
