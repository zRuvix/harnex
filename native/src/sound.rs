//! The sounds of Harnex. All of them are made here, note by note, so there are no files to load.

use crate::state::{Sounds, State};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

const RATE: u32 = 44_100;

/// Each note is how many half steps it is over the A in the middle, when it begins, and how loud it is.
fn tune(name: &str) -> &'static [(f32, f32, f32)] {
    match name {
        "ask" => &[(7.0, 0.0, 0.8), (12.0, 0.13, 1.0), (7.0, 0.42, 0.55), (12.0, 0.55, 0.7)],
        "done" => &[(3.0, 0.0, 0.75), (7.0, 0.1, 0.8), (15.0, 0.2, 1.0)],
        "fail" => &[(3.0, 0.0, 1.0), (-2.0, 0.17, 1.0)],
        "sent" => &[(15.0, 0.0, 0.5), (19.0, 0.05, 0.4)],
        "team" => &[(19.0, 0.0, 0.35)],
        "canvas" => &[(-2.0, 0.0, 0.6), (5.0, 0.07, 0.6)],
        _ => &[(5.0, 0.0, 0.6), (-2.0, 0.07, 0.6)],
    }
}

/// How loud a wave is after a time: it rises at once and fades away.
fn fades(time: f32, seconds: f32, rise: f32) -> f32 {
    if time < rise { time / rise } else if time > rise + seconds { 0.0 } else { (-(time - rise) / (seconds / 5.0)).exp() }
}
/// One note at a moment of it. They are all about as loud as each other.
fn voice(style: &str, pitch: f32, at: f32) -> f32 {
    let wave = |times: f32| (TAU * pitch * times * at).sin();
    match style {
        // A bell: one wave shakes the pitch of another, and calms down faster than it.
        "glass" => wave(2.0) * fades(at, 1.1, 0.003) * 0.34 + (TAU * pitch * at + wave(3.5) * 0.457 * fades(at, 0.5, 0.002)).sin() * fades(at, 0.9, 0.003) * 0.2,
        "wood" => wave(1.0) * fades(at, 0.26, 0.002) * 0.62 + wave(3.93) * fades(at, 0.07, 0.001) * 0.26 + (wave(0.5).asin() / std::f32::consts::FRAC_PI_2) * fades(at, 0.12, 0.002) * 0.2,
        // The first few waves of a square one. The rest would only be sharp.
        "retro" => [1.0, 3.0, 5.0].iter().map(|times| wave(*times) / times).sum::<f32>() * 1.27 * fades(at, 0.24, 0.002) * 0.42,
        _ => wave(1.0) * fades(at, 0.55, 0.014) * 0.5 + wave(2.0) * fades(at, 0.3, 0.014) * 0.09,
    }
}
/// A whole tune, as the sound card wants it.
fn made(name: &str, style: &str, volume: u8) -> Vec<f32> {
    let notes = tune(name);
    let whole = notes.last().map_or(0.0, |note| note.1) + 1.3;
    // Ears hear loudness by its square.
    let loud = (f32::from(volume) / 100.0).powi(2) * 0.9;
    (0..(whole * RATE as f32) as usize).map(|i| {
        let time = i as f32 / RATE as f32;
        notes.iter().filter(|note| time >= note.1).map(|&(step, at, much)| voice(style, 440.0 * 2f32.powf(step / 12.0), time - at) * much).sum::<f32>() * loud
    }).map(|sample| sample.clamp(-1.0, 1.0)).collect()
}

/// Plays one, whatever is switched off. A computer without a sound card stays quiet.
pub fn play(sounds: &Sounds, name: &str) {
    if sounds.volume == 0 || cfg!(test) { return }
    let (name, style, volume) = (name.to_string(), sounds.style.clone(), sounds.volume);
    std::thread::spawn(move || {
        let samples = made(&name, &style, volume);
        let long = Duration::from_secs_f32(samples.len() as f32 / RATE as f32 + 0.1);
        // The card is let go again after it, so that it can sleep.
        let Ok(mut card) = rodio::OutputStreamBuilder::open_default_stream() else { return };
        card.log_on_drop(false);
        card.mixer().add(rodio::buffer::SamplesBuffer::new(1, RATE, samples));
        std::thread::sleep(long);
    });
}

thread_local! { static LAST: RefCell<HashMap<&'static str, Instant>> = RefCell::default(); }
/// Something happened. The same twice at once is heard once: an answer and the task it ends, or many agents together.
pub fn heard(state: &State, name: &'static str) {
    let sounds = &state.prefs.sounds;
    let news = matches!(name, "ask" | "done" | "fail");
    if !sounds.on || !sounds.each.get(name).copied().unwrap_or(false) || (news && sounds.away && !state.away) { return }
    let apart = Duration::from_millis(match name { "sent" | "canvas" => 100, "team" => 250, _ => 1500 });
    let again = LAST.with_borrow_mut(|last| { let again = last.get(name).is_some_and(|at| at.elapsed() < apart); if !again { last.insert(name, Instant::now()); } again });
    if !again { play(sounds, name) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tune_is_heard_and_none_is_too_loud() {
        for style in ["soft", "glass", "wood", "retro"] {
            for name in ["ask", "done", "fail", "sent", "team", "canvas"] {
                let samples = made(name, style, 100);
                let most = samples.iter().fold(0f32, |most, sample| most.max(sample.abs()));
                assert!((0.05..=1.0).contains(&most), "{style} {name} {most}");
                assert!(samples.last().unwrap().abs() < 0.01, "{style} {name} breaks off");
            }
        }
    }
}
