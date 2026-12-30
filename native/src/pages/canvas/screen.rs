//! What an agent is doing, on a small screen of dots.

use super::mood;
use crate::state::State;
use crate::ui::*;
use harnex_core::Mood;
use rune::{El, Shape, el};

const ROWS: usize = 7;
const PITCH: f32 = 6.0;

pub fn screen(state: &State, id: &str, wide: f32) -> El {
    let columns = (wide / PITCH) as usize;
    let mood = mood(state, id);
    let beat = if state.prefs.look.calm { 40 } else { state.board.beat as usize };
    let ink = hex(match mood { None => 0x9a9a9a, Some(_) => state.agent(id).map_or(INK, |agent| tint(&agent.color)) });
    let mut shape = Shape::with_capacity(columns * ROWS);
    for i in 0..columns { for j in 0..ROWS {
        let on = lit(mood, i, j, columns, beat);
        shape = super::circle(shape, [(i as f32 + 0.5) * PITCH, (j as f32 + 0.5) * PITCH], if on { PITCH * 0.367 } else { PITCH * 0.183 }, if on { ink } else { hex(0x4a4a4a) });
    } }
    el().size(columns as f32 * PITCH, ROWS as f32 * PITCH).shape(shape)
}
/// Numbers that look like chance, and are the same each time.
fn chance(of: usize) -> usize { let x = (of as u32).wrapping_mul(2_654_435_761); ((x ^ (x >> 13)).wrapping_mul(1_597_334_677) >> 16) as usize }
fn lit(mood: Option<Mood>, i: usize, j: usize, columns: usize, beat: usize) -> bool {
    let middle = columns / 2;
    match mood {
        None => (1..6).contains(&j) && [middle.wrapping_sub(3), middle.wrapping_sub(2), middle + 1, middle + 2].contains(&i),
        // The bars go on to the left, one column with every beat.
        Some(Mood::Work) => ROWS - 1 - j < 1 + (chance((i + beat) / 3) % 4 + chance(i + beat) % 4).min(ROWS - 1),
        Some(Mood::Talk) => { let high = ((i as f32 * 0.33 + beat as f32 * 0.8).sin().abs() * 0.6 + (chance(i * 31 + beat) % 100) as f32 / 250.0) * ROWS as f32; (j as f32 - 3.0).abs() <= high / 2.0 - 0.5 }
        Some(Mood::Ask) => (i + j + beat) % 8 < 3,
        Some(Mood::Done) => true,
        Some(Mood::Waking) => (i * 37 + j * 91 + beat) % 23 < 8,
        _ => j == 3 && i == (columns / 3).max(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn work_goes_on_to_the_left() {
        for (i, j) in [(3, 2), (10, 5), (20, 6)] { assert_eq!(lit(Some(Mood::Work), i + 1, j, 40, 7), lit(Some(Mood::Work), i, j, 40, 8)) }
        assert!((0..40).all(|i| lit(Some(Mood::Work), i, ROWS - 1, 40, 3)));
    }
}
