//! The page an agent has open, live. It is the same on the page of the browser and on the canvas.

use crate::engine::Link;
use crate::state::State;
use crate::ui::*;
use harnex_engine::{Input, Tab, TabInfo};
use rune::{Drag, El, Key, KeyEvent, Phase, Pixels, PointerEvent, SurfaceFit, Tx, WheelEvent, col, el};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

/// How large a page is for whoever made it.
pub const WIDE: f32 = 1280.0;
pub const HIGH: f32 = 800.0;

/// Somebody looks at a page. When this is dropped no more pictures are made of it.
pub struct View {
    pub pixels: Pixels,
    there: Arc<AtomicBool>,
    says: tokio::sync::mpsc::UnboundedSender<Input>,
    end: Option<tokio::sync::oneshot::Sender<()>>,
    moved: std::time::Instant,
}
impl Drop for View {
    fn drop(&mut self) { if let Some(end) = self.end.take() { let _ = end.send(()); } }
}
impl View {
    /// One that shows a made up page, for pictures of the app.
    #[cfg(any(test, debug_assertions, feature = "sample"))]
    pub fn sample() -> Self {
        let (w, h) = (640usize, 400usize);
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h { for x in 0..w {
            let card = y > 150 && y < 360 && x > 30 && (x - 30) % 200 < 180 && x < 620;
            rgba.extend(if y < 48 { [38, 70, 52, 255] } else if card { [205, 220, 190, 255] } else if (80..100).contains(&y) && (30..330).contains(&x) { [30, 40, 34, 255] } else { [246, 243, 234, 255] });
        } }
        let pixels = Pixels::new();
        pixels.set(w as u32, h as u32, rgba);
        Self { pixels, there: Arc::new(AtomicBool::new(true)), says: tokio::sync::mpsc::unbounded_channel().0, end: None, moved: std::time::Instant::now() }
    }
    pub fn new(link: &Link, id: &str) -> Self {
        let (says, mut hears) = tokio::sync::mpsc::unbounded_channel::<Input>();
        let (end, mut ends) = tokio::sync::oneshot::channel();
        let (pixels, there) = (Pixels::new(), Arc::new(AtomicBool::new(false)));
        let (engine, id, waker, shown, came) = (link.engine.clone(), id.to_string(), link.waker(), pixels.clone(), there.clone());
        link.spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            let Ok(tab) = engine.tab(&id).await else { return };
            let Ok(mut watching) = tab.watch().await else { return };
            // Input goes its own way, so that a slow page never holds up the pictures.
            let typed: Arc<Tab> = tab.clone();
            let hands = tokio::spawn(async move { while let Some(input) = hears.recv().await { let _ = typed.input(input).await; } });
            loop {
                tokio::select! {
                    _ = &mut ends => break,
                    frame = watching.frames.recv() => match frame {
                        Ok(frame) => {
                            let (shown, came) = (shown.clone(), came.clone());
                            let drawn = tokio::task::spawn_blocking(move || {
                                let Some((w, h, rgba)) = unpack(&frame.jpeg) else { return };
                                shown.set(w, h, rgba);
                                came.store(true, Ordering::Relaxed);
                            });
                            let _ = drawn.await;
                            waker();
                        }
                        // Only the newest one is worth showing.
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => break,
                    }
                }
            }
            hands.abort();
        });
        Self { pixels, there, says, end: Some(end), moved: std::time::Instant::now() }
    }
    fn say(&self, input: Input) { let _ = self.says.send(input); }
}
fn unpack(jpeg: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use zune_jpeg::{JpegDecoder, zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions}};
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(jpeg), DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA));
    let rgba = decoder.decode().ok()?;
    let (w, h) = decoder.dimensions()?;
    Some((w as u32, h as u32, rgba))
}

/// What a key is called on a page.
fn name_of(key: &Key) -> Option<&'static str> {
    Some(match key {
        Key::Enter => "Enter", Key::Tab => "Tab", Key::Backspace => "Backspace", Key::Delete => "Delete", Key::Escape => "Escape", Key::Up => "ArrowUp", Key::Down => "ArrowDown", Key::Left => "ArrowLeft", Key::Right => "ArrowRight",
        Key::PageUp => "PageUp", Key::PageDown => "PageDown", Key::Home => "Home", Key::End => "End",
        _ => return None,
    })
}
fn on_key(view: &View, event: &KeyEvent, down: bool) -> bool {
    let mods = event.mods;
    let alone = !mods.ctrl && !mods.alt && !mods.logo;
    match &event.key {
        // These go down and come up like on a keyboard, for games and the like.
        Key::Text(text) if alone && text.chars().count() == 1 && text.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == ' ') => view.say(Input::Held { key: text.clone(), down }),
        Key::Text(text) if down => view.say(Input::Text { text: text.clone() }),
        Key::Command(letter) if down => view.say(Input::Key { key: format!("Control+{}{letter}", if mods.shift { "Shift+" } else { "" }) }),
        key => match name_of(key) {
            Some(name) if alone && !mods.shift => view.say(Input::Held { key: name.into(), down }),
            Some(name) if down => view.say(Input::Key { key: format!("{}{}{}{name}", if mods.ctrl { "Control+" } else { "" }, if mods.alt { "Alt+" } else { "" }, if mods.shift { "Shift+" } else { "" }) }),
            _ => return false,
        },
    }
    true
}
fn at(x: f32, y: f32, w: f32, h: f32) -> (f64, f64) { ((x / w.max(1.0) * WIDE).round() as f64, (y / h.max(1.0) * HIGH).round() as f64) }

/// `w` points wide. The place has the shape of the page.
pub fn live(state: &State, tab: &TabInfo, w: f32) -> El {
    let h = w * HIGH / WIDE;
    let mut all = el().key(format!("live-{}", tab.id)).size(w, h).radius(r(12.0)).continuous_corners().clip_rounded(r(12.0)).fill(hex(0x141414)).label(format!("What {} sees", state.name_of(&tab.owner)));
    let view = state.browser.views.get(&tab.id);
    match view {
        Some(view) if view.there.load(Ordering::Relaxed) => all = all.pixels_fit(&view.pixels, SurfaceFit::Fit),
        _ => all = all.center().child(if state.link.is_some() { loading("Waiting for the first picture") } else { words("This is a sample, so no real page opens here.", 14.0, 400.0, SOFT) }),
    }
    if let Some(doing) = tab.doing.as_ref().filter(|_| tab.busy && !tab.taken) {
        let color = hex(state.agent(&tab.owner).map_or(INK, |agent| tint(&agent.color)));
        // It goes to its next place, and is not simply there.
        all = all.child(col().key("pointer").absolute(0.0, 0.0).offset(doing.x as f32 / WIDE * w - 4.0, doing.y as f32 / HIGH * h - 3.0).motion(MOVES).child(pic("pointer", 24.0).color(color)).child(el().ml(p(15.0)).px(p(8.0)).py(p(3.0)).radius(r(7.0)).fill(color).child(words(state.name_of(&tab.owner), 13.0, 650.0, 0))));
    }
    if !tab.taken { return all }
    let own = || tab.id.clone();
    let (a, b, c, d, e, f, g) = (own(), own(), own(), own(), own(), own(), own());
    all.focusable(true).focus_ring(0.0, 0.0, rune::Color::TRANSPARENT).border(3.0, hex(INK))
        .on_drag(move |s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            let Some(view) = s.browser.views.get_mut(&a) else { return };
            let ((x, y), count) = (at(drag.x, drag.y, drag.w, drag.h), drag.clicks.clamp(1, 3) as u8);
            match drag.phase { Phase::Down => { tx.focus(format!("live-{a}"), false); view.say(Input::Down { x, y, button: 0, count }) } Phase::Move => view.say(Input::Move { x, y, held: 1 }), Phase::Up => view.say(Input::Up { x, y, button: 0, count }) }
        })
        .on_pointer_move_local(move |s: &mut State, event: PointerEvent, _| {
            let Some(view) = s.browser.views.get_mut(&b).filter(|view| !event.pressing && view.moved.elapsed().as_millis() > 15) else { return };
            view.moved = std::time::Instant::now();
            let (x, y) = at(event.x, event.y, event.w, event.h);
            view.say(Input::Move { x, y, held: 0 });
        })
        .on_secondary_press_local(move |s: &mut State, event: PointerEvent, _| {
            let Some(view) = s.browser.views.get(&c) else { return };
            let (x, y) = at(event.x, event.y, event.w, event.h);
            view.say(Input::Down { x, y, button: 2, count: 1 });
            view.say(Input::Up { x, y, button: 2, count: 1 });
        })
        .on_wheel(move |s: &mut State, wheel: WheelEvent, _| {
            let Some(view) = s.browser.views.get(&d) else { return false };
            let (x, y) = at(wheel.x, wheel.y, w, h);
            view.say(Input::Wheel { x, y, dx: -wheel.dx as f64, dy: -wheel.dy as f64 });
            true
        })
        .on_key(move |s: &mut State, event, tx| {
            let Some(view) = s.browser.views.get(&e) else { return false };
            if event.key != Key::Command('v') { return on_key(view, event, true) }
            let id = f.clone();
            tx.read_clipboard(move |s: &mut State, held, _| if let Some(view) = s.browser.views.get(&id) && !held.text().is_empty() { view.say(Input::Text { text: held.text().into() }) });
            true
        })
        .on_key_up(move |s: &mut State, event, _| s.browser.views.get(&g).is_some_and(|view| on_key(view, event, false)))
}
/// The light around a page that an agent uses. It breathes.
pub fn aura(color: u32, radius: f32) -> El {
    // A shadow would lie over the page as well, so the light is drawn as rings around it, each fainter than the one before.
    let ring = |from: f32, wide: f32, part: f32| el().absolute(0.0, 0.0).w_full().h_full().radius(r(radius)).continuous_corners().outline(wide, from, hex(color).alpha(part));
    el().key("aura").absolute(0.0, 0.0).w_full().h_full().child(ring(0.0, 3.0, 1.0)).children((0..8).map(|i| ring(3.0 + 3.0 * i as f32, 3.0, 0.42 * (1.0 - i as f32 / 8.0).powi(2)))).looping(rune::LoopSpec::opacity(2.2, 0.0, 0.42, 1.0)).transition(rune::Transition::opacity())
}
