//! Who can reach whom. On the canvas a wire is a line. Here it is the right to talk.

use crate::{Id, Wire, YOU};
use std::collections::{HashMap, VecDeque};

/// The way from one to another, both ends included. `None` when no wires lead there.
/// Nothing is passed on through the person.
pub fn route(wires: &[Wire], from: &str, to: &str) -> Option<Vec<Id>> {
    let mut came: HashMap<&str, &str> = HashMap::from([(from, from)]);
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut way = vec![at.to_string()];
            let mut here = at;
            while here != from {
                here = came[here];
                way.push(here.to_string());
            }
            way.reverse();
            return Some(way);
        }
        if at == YOU && from != YOU {
            continue;
        }
        for wire in wires {
            let other = if wire.a == at { wire.b.as_str() } else if wire.b == at { wire.a.as_str() } else { continue };
            if !came.contains_key(other) {
                came.insert(other, at);
                queue.push_back(other);
            }
        }
    }
    None
}

/// Everybody who can be reached from here, nearest first, without the person.
pub fn near(wires: &[Wire], from: &str) -> Vec<Id> {
    let mut seen = vec![from.to_string()];
    let mut at = 0;
    while at < seen.len() {
        let here = seen[at].clone();
        at += 1;
        for wire in wires {
            let other = if wire.a == here { &wire.b } else if wire.b == here { &wire.a } else { continue };
            if other != YOU && !seen.contains(other) {
                seen.push(other.clone());
            }
        }
    }
    seen.remove(0);
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wires(pairs: &[(&str, &str)]) -> Vec<Wire> {
        pairs.iter().map(|(a, b)| Wire { id: format!("{a}-{b}"), a: (*a).into(), b: (*b).into() }).collect()
    }

    #[test]
    fn goes_the_shortest_way() {
        let wires = wires(&[("a", "b"), ("b", "c"), ("c", "d"), ("a", "c")]);
        assert_eq!(route(&wires, "a", "d").unwrap(), ["a", "c", "d"]);
        assert_eq!(route(&wires, "d", "a").unwrap(), ["d", "c", "a"]);
    }

    #[test]
    fn never_through_the_person() {
        let wires = wires(&[("a", YOU), (YOU, "b")]);
        assert_eq!(route(&wires, "a", "b"), None);
        assert!(route(&wires, "a", YOU).is_some());
        assert!(route(&wires, YOU, "b").is_some());
        assert!(near(&wires, "a").is_empty());
    }

    #[test]
    fn nearest_first() {
        let wires = wires(&[("a", "b"), ("b", "c"), (YOU, "a")]);
        assert_eq!(near(&wires, "a"), ["b", "c"]);
    }
}
