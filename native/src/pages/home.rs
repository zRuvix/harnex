//! All projects, each with a picture of its canvas and who is in it.

use super::canvas::ways::{Node, way};
use super::finder;
use crate::shell::{mood_name, needs, plate};
use crate::state::{Item, Page, State};
use crate::ui::*;
use harnex_core::{Agent, Mood, Wire, YOU};
use harnex_engine::Overview;
use rune::{El, PointerPress, ScrollSpec, Shape, Tx, col, el, row};
use std::collections::HashMap;

pub fn home(state: &State) -> El {
    if state.projects.is_empty() { return plate("home".into()).child(col().key("scroll").w_full().h_full().items_center().px(p(26.0)).scroll(ScrollSpec::default()).child(finder::first(state))) }
    let head = row().w_full().center_y().mb(p(18.0)).child(words("Projects", 26.0, 700.0, INK)).child(space()).child(key_with("home-new", "plus", "Open a project", true, |s: &mut State| s.go(Page::New)));
    let cards = state.projects.chunks(3).map(|three| row().w_full().gap(p(10.0)).children((0..3).map(|i| three.get(i).map_or_else(|| el().grow(1.0).w(0.0), |each| card(state, each)))));
    let list = plate("home-main".into()).w(0.0).child(col().key("scroll").w_full().h_full().px(p(22.0)).pt(p(22.0)).pb(p(40.0)).scroll(ScrollSpec::default()).child(head).child(col().w_full().gap(p(10.0)).children(cards)));
    let side = plate("home-side".into()).grow(0.0).w(state.widths.of(edge::NEEDS)).min_w(state.widths.of(edge::NEEDS)).fill(hex(0x111111)).px(p(16.0)).py(p(20.0)).child(words("Needs you", 16.0, 650.0, INK).mb(p(10.0))).child(col().key("scroll").w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec::default()).child(needs::all(state)));
    row().key("home").w_full().grow(1.0).min_h(0.0).gap(p(10.0)).child(list).child(side).child(edge::before(state, edge::NEEDS))
}
fn go(state: &mut State, id: &str, page: Page) {
    if state.project.as_deref() == Some(id) { state.go(page) } else { state.open_project(id); state.after = Some(page) }
}

fn card(state: &State, each: &Overview) -> El {
    let (id, name) = (each.project.id.clone(), each.project.name.clone());
    let here = state.project.as_ref() == Some(&id);
    let asks = if here { each.agents.iter().any(|agent| state.mood(&agent.id) == Mood::Ask) } else { each.asks > 0 };
    let waits = if here { state.changes.len() } else { each.review };
    let by = format!("card-{id}");
    let (a, b, c, d, menu_by, title) = (id.clone(), id.clone(), id.clone(), id.clone(), by.clone(), name.clone());
    let mut inside = col().w_full().px(p(8.0)).children(each.agents.iter().take(4).map(|agent| {
        let (project, one) = (id.clone(), agent.id.clone());
        let mood = Some(state.mood(&agent.id)).filter(|mood| here && matches!(mood, Mood::Work | Mood::Talk | Mood::Ask));
        press(format!("card-{project}-{one}"), agent.name.clone(), move |s: &mut State| { if s.project.as_ref() == Some(&project) { s.chat(&one) } else { s.open_project(&project); s.after_chat = Some(one.clone()) } }).w_full().min_w(0.0).h(p(34.0)).px(p(8.0)).gap(p(10.0)).radius(r(9.0)).hover_fill(hex(IN))
            .child(pic(&agent.icon, 17.0).color(hex(INK))).child(line(agent.title.clone().unwrap_or_else(|| agent.name.clone()), 14.5, 450.0, 0xc4c4c4).grow(1.0)).children(mood.map(|_| words(mood_name(state, &agent.id), 13.0, 400.0, SOFT)))
    }));
    if each.agents.len() > 4 { inside = inside.child(words(format!("{} more", each.agents.len() - 4), 14.0, 400.0, SOFT).px(p(8.0)).py(p(5.0))) }
    let foot = format!("{}, {}", if asks { "Needs you".into() } else if waits > 0 { format!("{waits} to look at") } else { "Nothing waits".to_string() }, ago(each.project.when, state.now));
    col().key(by).grow(1.0).w(0.0).pb(p(14.0)).radius(r(17.0)).continuous_corners().fill(hex(0x181818)).clip_rounded(r(17.0)).transition(rises()).on_secondary_press(move |s: &mut State, _: PointerPress, _: &mut Tx| {
        let [w, x, y, z] = std::array::from_fn(|_| d.clone());
        s.toggle(&menu_by, &title, vec![
            Item::does("Open", "chat", move |s| s.open_project(&w)), Item::does("Open its canvas", "sort", move |s| go(s, &x, Page::Canvas)), Item::does("Open its changes", "review", move |s| go(s, &y, Page::Changes)),
            // What agents changed and nobody kept is lost with it.
            Item::does("Take off this list", "trash", move |s| if let Some(link) = s.link.clone() {
                let (engine, id, own) = (link.engine.clone(), z.clone(), z.clone());
                link.ask(async move { engine.drop_project(&id).await }, move |s, (), _| { if s.project.as_ref() == Some(&own) { s.project = None; s.agents.clear() } if let Some(link) = &s.link { link.projects() } });
            }).danger().about("Its folder stays as it is. What agents changed and you did not keep is gone"),
        ]);
    })
        .child(press(format!("map-{a}"), format!("Open the canvas of {name}"), move |s: &mut State| go(s, &a, Page::Canvas)).w_full().h(p(158.0)).fill(hex(0x050505)).hover_fill(hex(0x141414)).child(map(state, &each.agents, &Node::all(&each.canvas.nodes), &each.canvas.wires, here, 7.0)))
        .child(press(format!("name-{b}"), name.clone(), move |s: &mut State| s.open_project(&b)).w_full().px(p(16.0)).pt(p(13.0)).pb(p(7.0)).child(col().min_w(0.0).child(line(name.clone(), 17.0, 650.0, INK)).children((!each.project.about.is_empty()).then(|| line(each.project.about.clone(), 14.0, 400.0, SOFT)))))
        .child(inside).child(words(foot, 14.0, 400.0, SOFT).px(p(16.0)).pt(p(9.0))).label(c)
}

/// A whole canvas, small, made of nothing but dots. Those who ask show it.
pub fn map(state: &State, agents: &[Agent], nodes: &[Node], wires: &[Wire], live: bool, pitch: f32) -> El {
    let pitch = p(pitch);
    let shown: Vec<Node> = nodes.iter().filter(|node| !matches!(node.kind.as_str(), "note" | "task" | "page")).cloned().collect();
    let inks: HashMap<String, (u32, bool)> = shown.iter().map(|node| {
        let agent = agents.iter().find(|agent| agent.id == node.id);
        (node.id.clone(), (if node.id == YOU { INK } else { agent.map_or(0x8a8a8a, |agent| tint(&agent.color)) }, live && state.mood(&node.id) == Mood::Ask))
    }).collect();
    let ends: Vec<Vec<[f32; 2]>> = wires.iter().filter_map(|wire| { let find = |id: &str| nodes.iter().find(|node| node.id == id); Some(way(find(&wire.a)?, find(&wire.b)?, "step")) }).collect();
    el().w_full().h_full().role("img").label(format!("{} agents on a canvas", agents.len())).shape_with(move |[w, h], _| {
        let (columns, rows) = ((w / pitch) as i32, (h / pitch) as i32);
        let mut lit: HashMap<(i32, i32), u32> = HashMap::new();
        if !shown.is_empty() {
            let left = shown.iter().map(|node| node.x).fold(f32::INFINITY, f32::min);
            let top = shown.iter().map(|node| node.y).fold(f32::INFINITY, f32::min);
            let wide = shown.iter().map(|node| node.x + node.w).fold(f32::NEG_INFINITY, f32::max) - left;
            let high = shown.iter().map(|node| node.y + node.h).fold(f32::NEG_INFINITY, f32::max) - top;
            let scale = ((w - pitch * 4.0) / wide).min((h - pitch * 4.0) / high).min(pitch / 14.0);
            let (ox, oy) = ((w - wide * scale) / 2.0 - left * scale, (h - high * scale) / 2.0 - top * scale);
            let cell = |x: f32, y: f32| (((x * scale + ox) / pitch).floor() as i32, ((y * scale + oy) / pitch).floor() as i32);
            for pair in ends.iter().flat_map(|points| points.windows(2)) {
                let ((i0, j0), (i1, j1)) = (cell(pair[0][0], pair[0][1]), cell(pair[1][0], pair[1][1]));
                let steps = (i1 - i0).abs().max((j1 - j0).abs()).max(1);
                for step in 0..=steps { lit.insert((i0 + (i1 - i0) * step / steps, j0 + (j1 - j0) * step / steps), 0x6a6a6a); }
            }
            for node in &shown {
                let ((i0, j0), (ink, asks)) = (cell(node.x, node.y), inks[&node.id]);
                let (wide, high) = (((node.w * scale / pitch).round() as i32).max(2), ((node.h * scale / pitch).round() as i32).max(2));
                for i in 0..wide { for j in 0..high { lit.insert((i0 + i, j0 + j), if asks && (i + j) % 4 > 1 { 0x3d3d3d } else { ink }); } }
            }
        }
        let mut shape = Shape::with_capacity((columns * rows).max(0) as usize);
        for j in 0..rows { for i in 0..columns {
            let (ink, size) = lit.get(&(i, j)).map_or((0x2b2b2b, 0.28), |ink| (*ink, 0.72));
            let size = pitch * size;
            shape = shape.rounded_rect([(i as f32 + 0.5) * pitch - size / 2.0, (j as f32 + 0.5) * pitch - size / 2.0, size, size], size / 2.0, hex(ink));
        } }
        shape
    })
}
