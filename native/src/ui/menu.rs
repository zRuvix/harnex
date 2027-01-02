//! One menu for everything that opens a list.

use crate::ui::*;
use crate::state::{Menu, State};
use rune::{Align, El, Side, col, el, row};

pub fn menu(menu: &Menu) -> El {
    let long = menu.items.len() > 9;
    let mut list = col().key("menu").role("menu").label(menu.title.clone()).min_w(p(232.0)).max_w(320.0).padding(p(6.0)).radius(r(15.0)).continuous_corners().fill(hex(0x242424))
        .anchored_fit(menu.by.clone(), Side::Bottom, Align::Start, 6.0).transition(opens()).modal(true, |s: &mut State| s.menu = None);
    // Words that break need a width to break at, or the plate is as high as in its narrowest form.
    if menu.items.iter().any(|item| item.about.chars().count() > 30) { list = list.w(320.0) }
    if long { list = list.max_h(p(380.0)) }
    if !menu.title.is_empty() { list = list.child(line(menu.title.clone(), 13.5, 600.0, SOFT).px(p(10.0)).pt(p(6.0)).pb(p(7.0))) }
    let rows = menu.items.iter().enumerate().map(|(i, item)| {
        let act = item.act.clone();
        let ink = if item.danger { 0xff7a6d } else { INK };
        let over = hex(if item.danger { 0xff3b6e } else { INK });
        let mut each = press(format!("item-{i}"), item.name.clone(), move |s: &mut State| match act.clone() { Some(act) => s.act(act), None => s.menu = None }).role("menuitem")
            .w_full().min_h(p(36.0)).py(p(5.0)).pl(p(8.0)).pr(p(10.0)).gap(p(9.0)).radius(r(9.0)).hover_fill(over);
        let mark = if !item.icon.is_empty() { Some(item.icon) } else if item.checked == Some(true) { Some("check") } else { None };
        each = each.child(el().size(p(22.0), p(22.0)).center().children(mark.map(|name| pic(name, 19.0).color(hex(ink)).group_color(hex(0)))));
        let mut name = col().grow(1.0).min_w(0.0).child(line(item.name.clone(), 15.0, 400.0, ink).group_color(hex(0)));
        if !item.about.is_empty() { name = name.child(words(item.about.clone(), 13.0, 400.0, SOFT).group_color(hex(0)).wrap()) }
        each = each.child(name);
        if !item.icon.is_empty() && item.checked == Some(true) { each = each.child(pic("check", 17.0).color(hex(ink)).group_color(hex(0))) }
        each
    });
    if long { list.child(col().key("rows").w_full().shrink().min_h(0.0).scroll(rune::ScrollSpec::default()).children(rows)) } else { list.children(rows) }
}

/// A key that shows what is chosen and opens the others.
pub fn pick(key: &str, icon: &str, name: &str, tip: &str, items: impl Fn(&State) -> Vec<crate::state::Item> + 'static) -> El {
    let (path, title) = (key.to_string(), tip.to_string());
    press(key, format!("{tip}: {name}"), move |s: &mut State| { let items = items(s); s.toggle(&path, &title, items) })
        .h(p(34.0)).px(p(9.0)).gap(p(6.0)).radius(r(9.0)).hover_fill(hex(0x2c2c2c)).press_scale(0.97).help(tip).shrink().min_w(0.0)
        .children((!icon.is_empty()).then(|| pic(icon, 16.0).color(hex(0xa9a9a9)).group_color(hex(INK)))).child(line(name, 14.0, 500.0, 0xa9a9a9).group_color(hex(INK))).child(row().child(pic("down", 11.0).color(hex(0x6d6d6d))))
}
