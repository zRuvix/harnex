//! The canvas: everybody at work, what lies around, and the wires between them.

pub mod board;
pub mod menus;
mod node;
mod screen;
pub mod ways;

pub use board::{Board, look_at, put_file, settle, step, tidy};

use crate::pages::chat::{compose, feed};
use crate::shell::plate;
use crate::state::State;
use crate::ui::*;
use board::{Camera, Drags, GRID, Tool};
use harnex_core::Mood;
use rune::{Drag, El, Key, KeyEvent, LineCap, Path, Phase, PointerEvent, Shape, Tx, WheelEvent, col, el, row};
use ways::{Node, way};

pub fn canvas(state: &State) -> El {
    let board = &state.board;
    let mut all = row().key("canvas-page").w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(p(10.0)).child(stage(state));
    let pair = board.wire.as_ref().and_then(|id| board.wires.iter().find(|wire| wire.id == *id)).filter(|wire| state.agent(&wire.a).is_some() && state.agent(&wire.b).is_some());
    if board.panel && let Some(wire) = pair {
        all = all.child(plate("panel".into()).grow(0.0).w(state.widths.of(edge::CHAT)).min_w(state.widths.of(edge::CHAT)).transition(slides(28.0)).transition_motion(MOVES, LEAVES).child(between(state, &wire.a, &wire.b)));
    } else if board.panel && let Some(one) = state.one.as_deref().filter(|id| state.agent(id).is_some()) {
        all = all.child(plate("panel".into()).grow(0.0).w(state.widths.of(edge::CHAT)).min_w(state.widths.of(edge::CHAT)).transition(slides(28.0)).transition_motion(MOVES, LEAVES).child(feed::head(state, one)).child(feed::feed(state, one)).child(compose::foot(state, one)));
    }
    if board.panel && (pair.is_some() || state.one.is_some()) { all = all.child(edge::before(state, edge::CHAT)) }
    all
}

fn stage(state: &State) -> El {
    let (board, look) = (&state.board, &state.prefs.look);
    let Camera { x, y, z } = board.camera;
    let [_, _, wide, high] = board.stage;
    let seen = |node: &&Node| node.shows() && node.x * z + x < wide + 60.0 && node.y * z + y < high + 60.0 && (node.x + node.w) * z + x > -60.0 && (node.y + node.h) * z + y > -60.0;
    // What is far away is not drawn.
    let world = el().key("world").absolute(x, y).size(1.0, 1.0).origin(0.0, 0.0).scale(z).children(board.nodes.iter().filter(seen).map(|node| node::draw(state, node, z < 0.5)));
    let grab = matches!(board.drag, Some(Drags::Pan(_)));
    let cursor = if grab { rune::Cursor::Grabbing } else if board.tool == Tool::Hand { rune::Cursor::Grab } else if board.hover.is_some() { rune::Cursor::Pointer } else { rune::Cursor::Default };
    let mut all = el().key("stage").role("application").label("Canvas").focusable(true).focus_ring(0.0, 0.0, rune::Color::TRANSPARENT).grow(1.0).h_full().min_w(0.0).radius(r(20.0)).continuous_corners().clip_rounded(r(20.0)).fill(hex(0x0a0a0a)).cursor(cursor)
        .on_layout(|s: &mut State, rect| s.board.stage = rect)
        .on_drag(|s: &mut State, drag: &mut Drag, tx: &mut Tx| {
            s.board.pointer = [drag.x, drag.y];
            let by = [drag.x - drag.start_x, drag.y - drag.start_y];
            match drag.phase {
                Phase::Down => {
                    tx.focus("stage", false);
                    board::down(s, drag.press_mods().shift || drag.press_mods().cmd);
                    if drag.clicks == 2 { twice(s) }
                }
                Phase::Move => board::drag(s, by),
                Phase::Up => board::up(s, by),
            }
        })
        .on_wheel(|s: &mut State, event: WheelEvent, _| { board::wheel(s, event); true })
        .on_magnify(|s: &mut State, event, _| { s.board.zoom_at([event.x, event.y], 1.0 + event.delta); true })
        .on_pointer_move_local(|s: &mut State, event: PointerEvent, _| {
            if s.board.drag.is_some() { return }
            s.board.pointer = [event.x, event.y];
            let at = s.board.camera.world(s.board.pointer);
            let near = s.board.at(at, 14.0).map(|node| node.id.clone());
            let hover = if near.is_none() { s.board.wire_at(at, &s.prefs.look.wires) } else { None };
            (s.board.near, s.board.hover) = (near, hover);
        })
        .on_secondary_press_local(|s: &mut State, event: PointerEvent, _| { s.board.pointer = [event.x, event.y]; menus::open(s) })
        .on_drop_files(|s: &mut State, files, _| { let files = files.to_vec(); let to = s.board.at(s.board.camera.world(s.board.pointer), 0.0).map(|node| node.id.clone()).filter(|id| s.agent(id).is_some()); crate::pages::files::add(s, &files, to) })
        .on_key(on_key)
        .shape(ground(state)).child(world);
    if let Some(Drags::Box { from, .. }) = &board.drag {
        let to = board.camera.world(board.pointer);
        let (left, top) = (from[0].min(to[0]) * z + x, from[1].min(to[1]) * z + y);
        all = all.child(el().absolute(left, top).size((from[0] - to[0]).abs() * z, (from[1] - to[1]).abs() * z).radius(r(6.0)).fill(hex(INK).alpha(0.13)));
    }
    all = all.child(over(state)).child(el().key("canvas-at").absolute(board.pointer[0], board.pointer[1] - 6.0).size(1.0, 1.0)).child(rail(state));
    if look.map { all = all.child(map(board, state)) }
    all
}
/// A second press opens what is there.
fn twice(state: &mut State) {
    state.board.drag = None;
    let at = state.board.camera.world(state.board.pointer);
    match state.board.at(at, 0.0).cloned() {
        Some(node) => match node.kind.as_str() {
            "agent" => state.chat(&node.id),
            "task" => state.board.naming = Some(node.id),
            "file" => if let Some(id) = node.number() { crate::pages::files::show(state, id) },
            "page" => state.go(crate::state::Page::Browser),
            _ => {}
        },
        None => { let items = menus::programs(state, Some(at), None); menus::at_pointer(state, "On this computer", items) }
    }
}

// The ground ------------------------------------------------------------------------------

/// The dots, and the wires over them.
fn ground(state: &State) -> Shape {
    let (board, look) = (&state.board, &state.prefs.look);
    let (Camera { x, y, z }, [_, _, wide, high]) = (board.camera, board.stage);
    let mut shape = Shape::new();
    if look.dots {
        // From far away every second dot is left out, so they never run together.
        let mut gap = GRID * z;
        while gap < 15.0 { gap *= 2.0 }
        let dot = (1.25 * z.sqrt()).clamp(0.9, 1.7);
        let (across, down) = ((wide / gap) as i32 + 1, (high / gap) as i32 + 1);
        for j in 0..=down { for i in 0..=across { shape = circle(shape, [x.rem_euclid(gap) + i as f32 * gap, y.rem_euclid(gap) + j as f32 * gap], dot, hex(0x383838)); } }
        for ring in &board.rings {
            let (at, far) = ([ring.at[0] * z + x, ring.at[1] * z + y], ring.from.elapsed().as_secs_f32() * 620.0);
            for j in 0..=down { for i in 0..=across {
                let [dx, dy] = [x.rem_euclid(gap) + i as f32 * gap, y.rem_euclid(gap) + j as f32 * gap];
                let off = ((dx - at[0]).hypot(dy - at[1]) - far * z).abs();
                if off < 26.0 { shape = circle(shape, [dx, dy], dot + 2.4 * (1.0 - off / 26.0), hex(ring.color).alpha((1.0 - off / 26.0) * (1.0 - far / ring.most * 0.6))); }
            } }
        }
    }
    let on_screen = |points: Vec<[f32; 2]>| points.into_iter().map(|[px, py]| [px * z + x, py * z + y]).collect::<Vec<_>>();
    for wire in &board.wires {
        let (Some(a), Some(b)) = (board.node(&wire.a).filter(|node| node.shows()), board.node(&wire.b).filter(|node| node.shows())) else { continue };
        let on = board.wire.as_ref() == Some(&wire.id) || board.hover.as_ref() == Some(&wire.id);
        let near = board.picked.contains(&wire.a) || board.picked.contains(&wire.b);
        let ink = hex(if on { INK } else if near { 0x9a9a9a } else { 0x555555 });
        let points = on_screen(way(a, b, &look.wires));
        for [ex, ey] in [points[0], points[points.len() - 1]] { let half = 4.0 * z.max(0.6); shape = shape.rounded_rect([ex - half, ey - half, half * 2.0, half * 2.0], half * 0.6, ink); }
        shape = line(shape, &points, if on { 2.4 } else { 1.5 } * z.max(1.0), ink, z, None);
    }
    // A page hangs on whoever opened it. Nothing goes over this one, so it is only dashes.
    for node in board.nodes.iter().filter(|node| node.kind == "page") {
        let Some(owner) = node.id.strip_prefix("page-").and_then(|id| board.node(id)) else { continue };
        let ink = state.agent(&owner.id).map_or(0x555555, |agent| tint(&agent.color));
        shape = line(shape, &on_screen(way(owner, node, &look.wires)), 1.5 * z.max(1.0), hex(ink), z, Some([5.0, 6.0]));
    }
    shape
}
/// A line with round corners.
fn line(shape: Shape, points: &[[f32; 2]], width: f32, ink: rune::Color, z: f32, dash: Option<[f32; 2]>) -> Shape {
    if let Some([long, gap]) = dash {
        let mut shape = shape;
        let (all, mut at) = (ways::length(points), 0.0);
        while at < all { shape = shape.line(ways::along(points, at), ways::along(points, (at + long).min(all)), width, LineCap::Butt, ink); at += long + gap }
        return shape;
    }
    let mut path = Path::new().move_to(points[0]);
    for i in 1..points.len() - 1 {
        let ([ax, ay], [px, py], [bx, by]) = (points[i - 1], points[i], points[i + 1]);
        if points.len() > 6 { path = path.line_to([px, py]); continue }
        let (before, after) = ((px - ax).hypot(py - ay).max(0.01), (bx - px).hypot(by - py).max(0.01));
        let bend = (10.0 * z).min(before / 2.0).min(after / 2.0);
        path = path.line_to([px - (px - ax) / before * bend, py - (py - ay) / before * bend]).quad_to([px, py], [px + (bx - px) / after * bend, py + (by - py) / after * bend]);
    }
    path = path.line_to(points[points.len() - 1]);
    shape.stroke_path(&path, width, LineCap::Round, ink)
}
/// A dot.
pub fn circle(shape: Shape, [x, y]: [f32; 2], half: f32, ink: rune::Color) -> Shape {
    shape.rounded_rect([x - half, y - half, half * 2.0, half * 2.0], half, ink)
}
/// What lies over the nodes: a wire that is pulled, and the places to pull one from.
fn over(state: &State) -> El {
    let board = &state.board;
    let Camera { x, y, z } = board.camera;
    let mut shape = Shape::new();
    if board.tool == Tool::Pick && !matches!(board.drag, Some(Drags::Move { .. } | Drags::Box { .. } | Drags::Pan(_))) {
        for node in board.nodes.iter().filter(|node| node.kind == "agent" && node.shows() && (board.near.as_ref() == Some(&node.id) || board.picked.contains(&node.id))) {
            for ([px, py], _) in node.ports() { shape = shape.rounded_rect([px * z + x - 7.0, py * z + y - 7.0, 14.0, 14.0], 5.0, hex(INK)); }
        }
    }
    if let Some(Drags::Pull { id, flat, from }) = &board.drag {
        let ink = hex(state.agent(id).map_or(INK, |agent| tint(&agent.color)));
        let points: Vec<_> = ways::between(*from, *flat, board.camera.world(board.pointer), &state.prefs.look.wires).into_iter().map(|[px, py]| [px * z + x, py * z + y]).collect();
        shape = line(shape, &points, 2.4, ink, z, board.over.is_none().then_some([6.0, 6.0]));
        let [px, py] = board.pointer;
        shape = shape.rounded_rect([px - 6.0, py - 6.0, 12.0, 12.0], 4.0, ink);
    }
    el().key("over").absolute(0.0, 0.0).w_full().h_full().shape(shape)
}

// The tools --------------------------------------------------------------------------------

fn rail(state: &State) -> El {
    let board = &state.board;
    let (back, ahead) = board.can();
    let tool = |id: &str, icon: &str, tip: &str, of: Tool| bare(id, icon, tip, 20.0, 42.0, board.tool == of, move |s: &mut State| s.board.tool = of).h(p(38.0));
    let does = |id: &str, icon: &str, tip: &str, can: bool, run: fn(&mut State, &mut Tx)| bare(id, icon, tip, 20.0, 42.0, false, run).h(p(38.0)).opacity(if can { 1.0 } else { 0.4 });
    let gap = || el().h(p(8.0));
    // Presses on it are for the tools, and not for the canvas under them.
    col().absolute(p(12.0), 0.0).h_full().justify_center().child(col().key("rail").role("toolbar").label("Tools").py(p(6.0)).px(1.0).items_center().radius(r(15.0)).continuous_corners().fill(hex(CARD)).on_drag(|_: &mut State, _: &mut Drag, _: &mut Tx| ())
        .child(tool("tool-pick", "pointer", "Select (V)", Tool::Pick)).child(tool("tool-hand", "hand", "Move the canvas (H)", Tool::Hand)).child(gap())
        .child(bare("tool-plug", "plug", "Connect an agent", 20.0, 42.0, false, |s: &mut State| { let items = menus::programs(s, None, None); s.toggle("tool-plug", "On this computer", items) }).h(p(38.0)))
        .child(does("tool-task", "tasks", "New task (T)", true, |s, _| board::new_task(s, None))).child(does("tool-note", "note", "New note (N)", true, |s, tx| board::new_note(s, None, tx))).child(gap())
        .child(does("tool-undo", "undo", "Undo (Ctrl Z)", back, |s, _| board::turn(s, true))).child(does("tool-redo", "redo", "Redo (Ctrl Shift Z)", ahead, |s, _| board::turn(s, false)))
        .child(does("tool-trash", "trash", "Remove (Del)", !board.picked.is_empty() || board.wire.is_some(), |s, _| { let picked = s.board.picked.clone(); board::remove(s, picked, false) })).child(gap())
        .child(bare("tool-view", "gear", "View", 20.0, 42.0, false, |s: &mut State| { let items = menus::view(s); s.toggle("tool-view", "View", items) }).h(p(38.0))))
}
/// In the bar on top: how large it is.
pub fn zoom(state: &State) -> El {
    row().key("zoom").center_y().child(bare("zoom-out", "minus", "Zoom out (-)", 18.0, 36.0, false, |s: &mut State| s.board.zoom(0.8)))
        .child(press("zoom-now", "Choose a zoom", |s: &mut State| {
            let mut items = vec![crate::state::Item::does("Show everything", "fit", |s| s.board.fit(&[], 1.0, false))];
            if !s.board.picked.is_empty() { items.push(crate::state::Item::does("What is selected", "pointer", |s| { let picked = s.board.picked.clone(); s.board.fit(&picked, 1.4, false) })) }
            items.extend([50, 100, 150, 200].map(|part| crate::state::Item::does(format!("{part}%"), "", move |s| s.board.zoom_to(part as f32 / 100.0))));
            s.toggle("zoom-now", "", items)
        }).h(p(36.0)).min_w(p(52.0)).center().help("Choose a zoom").child(words(format!("{:.0}%", state.board.camera.z * 100.0), 15.0, 600.0, INK)))
        .child(bare("zoom-in", "plus", "Zoom in (+)", 18.0, 36.0, false, |s: &mut State| s.board.zoom(1.25)))
        .child(bare("panel", "chat", "The chat beside the canvas (B)", 19.0, 42.0, state.board.panel, |s: &mut State| s.board.panel = !s.board.panel))
}
/// The whole canvas, small. Press or drag to go there.
fn map(board: &Board, state: &State) -> El {
    let (w, h) = (p(176.0), p(112.0));
    let Camera { x, y, z } = board.camera;
    let view = [-x / z, -y / z, board.stage[2] / z, board.stage[3] / z];
    let mut all = [view[0], view[1], view[0] + view[2], view[1] + view[3]];
    for node in board.nodes.iter().filter(|node| node.shows()) { all = [all[0].min(node.x), all[1].min(node.y), all[2].max(node.x + node.w), all[3].max(node.y + node.h)] }
    let (left, top, right, low) = (all[0] - 60.0, all[1] - 60.0, all[2] + 60.0, all[3] + 60.0);
    let scale = (w / (right - left)).min(h / (low - top));
    let (ox, oy) = ((w - (right - left) * scale) / 2.0 - left * scale, (h - (low - top) * scale) / 2.0 - top * scale);
    let mut shape = Shape::new().rounded_rect([ox + view[0] * scale, oy + view[1] * scale, view[2] * scale, view[3] * scale], 6.0, hex(0x333333));
    for node in board.nodes.iter().filter(|node| node.shows()) {
        let ink = state.agent(&node.id).map_or(0x8a8a8a, |agent| tint(&agent.color));
        shape = shape.rounded_rect([ox + node.x * scale, oy + node.y * scale, (node.w * scale).max(3.0), (node.h * scale).max(3.0)], 2.5, hex(ink));
    }
    row().absolute(0.0, 0.0).w_full().h_full().justify_end().items_end().padding(p(14.0)).child(el().key("map").label("Map of the canvas").size(w, h).radius(r(13.0)).continuous_corners().clip_rounded(r(13.0)).fill(hex(CARD)).cursor(rune::Cursor::Crosshair).shape(shape).on_drag(move |s: &mut State, drag: &mut Drag, _: &mut Tx| {
        let ([wx, wy], z) = ([(drag.x - ox) / scale, (drag.y - oy) / scale], s.board.camera.z);
        s.board.camera = Camera { x: s.board.stage[2] / 2.0 - wx * z, y: s.board.stage[3] / 2.0 - wy * z, z };
    }))
}

fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let (picked, shift) = (state.board.picked.clone(), event.mods.shift);
    let agents: Vec<String> = picked.iter().filter(|id| state.agent(id).is_some()).cloned().collect();
    let at = Some(state.board.camera.world(state.board.pointer));
    let far = if shift { GRID * 4.0 } else if state.prefs.look.snap { GRID } else { 4.0 };
    let mut arrow = |dx: f32, dy: f32| if picked.is_empty() { state.board.camera.x -= dx * 80.0; state.board.camera.y -= dy * 80.0 } else { board::nudge(state, dx * far, dy * far) };
    match &event.key {
        Key::Left => arrow(-1.0, 0.0), Key::Right => arrow(1.0, 0.0), Key::Up => arrow(0.0, -1.0), Key::Down => arrow(0.0, 1.0),
        Key::Command('z') => board::turn(state, !shift),
        Key::Command('y') => board::turn(state, false),
        Key::Command('a') => board::everything(state),
        Key::Command('d') => board::copy(state, &picked),
        Key::Command('0') => state.board.zoom_to(1.0),
        Key::Command('=' | '+') => state.board.zoom(1.25),
        Key::Command('-') => state.board.zoom(0.8),
        Key::Delete | Key::Backspace => board::remove(state, picked, false),
        Key::Escape if !picked.is_empty() || state.board.wire.is_some() => (state.board.picked, state.board.wire) = (vec![], None),
        Key::Function(2) if picked.len() == 1 => state.board.naming = Some(picked[0].clone()),
        Key::Enter if agents.len() == 1 => { state.board.panel = true; tx.focus_when_shown(format!("field-{}", agents[0]), false) }
        Key::Text(text) => match text.to_lowercase().as_str() {
            "v" => state.board.tool = Tool::Pick,
            "h" => state.board.tool = Tool::Hand,
            "a" if shift => board::tidy(state),
            "t" => board::new_task(state, at),
            "n" => board::new_note(state, at, tx),
            "g" => state.prefer(|prefs| prefs.look.snap = !prefs.look.snap),
            "m" => state.prefer(|prefs| prefs.look.map = !prefs.look.map),
            "b" => state.board.panel = !state.board.panel,
            "+" | "=" => state.board.zoom(1.25),
            "-" => state.board.zoom(0.8),
            "0" => state.board.zoom_to(1.0),
            "1" => state.board.fit(&[], 1.0, false),
            "2" if !picked.is_empty() => state.board.fit(&picked, 1.4, false),
            "f" if !agents.is_empty() => { let on = !agents.iter().all(|id| state.board.node(id).is_some_and(|node| node.is("folded"))); board::set(state, &agents, "folded", on) }
            "l" if !picked.is_empty() => { let on = !picked.iter().all(|id| state.board.node(id).is_some_and(|node| node.is("locked"))); board::set(state, &picked, "locked", on) }
            "p" if !agents.is_empty() => { let held = !agents.iter().all(|id| state.agent(id).is_some_and(|agent| agent.held)); board::hold(state, &agents, held) }
            _ => return false,
        },
        _ => return false,
    }
    true
}

/// How it is, for its small screen.
fn mood(state: &State, id: &str) -> Option<Mood> {
    (!state.paused && !state.agent(id).is_some_and(|agent| agent.held)).then(|| state.mood(id))
}

/// Only what went over one wire.
fn between(state: &State, a: &str, b: &str) -> El {
    let logo = |id: &str| pic(state.agent(id).map_or("cpu", |agent| agent.icon.as_str()), 22.0).color(hex(INK));
    let head = row().w_full().h(p(60.0)).px(p(18.0)).center_y().gap(p(8.0)).child(logo(a)).child(logo(b))
        .child(col().grow(1.0).min_w(0.0).pl(p(4.0)).child(crate::ui::line(format!("{} and {}", state.name_of(a), state.name_of(b)), 15.0, 650.0, INK)).child(words("What they gave each other", 13.0, 400.0, SOFT)))
        .child(bare("between-close", "close", "Back to the chat", 20.0, 36.0, false, |s: &mut State| s.board.wire = None));
    let talk: Vec<_> = state.talk.iter().filter(|talk| (talk.from == a && talk.to == b) || (talk.from == b && talk.to == a)).collect();
    let none = talk.is_empty().then(|| words("Nothing went between these two yet.", 15.0, 400.0, SOFT).px(p(4.0)).py(p(8.0)));
    let list = col().key(format!("between-{a}-{b}")).w_full().grow(1.0).min_h(0.0).px(p(14.0)).pt(p(4.0)).pb(p(16.0)).gap(p(8.0)).selection_group(true).scroll(rune::ScrollSpec::stick_bottom()).children(none).children(talk.into_iter().map(|talk| {
        let from = row().center_y().gap(p(7.0)).child(logo(&talk.from).size(p(16.0), p(16.0))).child(words(state.name_of(&talk.from), 14.0, 600.0, INK));
        col().key(format!("went-{}", talk.id)).w_full().min_w(0.0).px(p(15.0)).pt(p(10.0)).pb(p(13.0)).gap(p(5.0)).radius(r(14.0)).continuous_corners().fill(hex(0x181818)).transition(rises()).child(from).child(match &talk.what {
            harnex_core::Said::Say { text, .. } | harnex_core::Said::Note { text } | harnex_core::Said::Ask { text, .. } => prose::shown("words", text, INK),
            what => feed::given(state, what),
        })
    }));
    col().key("between").w_full().h_full().min_h(0.0).child(head).child(list)
}
