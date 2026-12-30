//! How much is used of what the person pays for: a number for each plan that is always in sight, and all of it on a press.

use crate::pages::settings::{icon_of, name_for, show_program};
use crate::pages::usage::can_say;
use crate::state::{Page, State};
use crate::ui::*;
use harnex_agents::Limit;
use harnex_engine::Shown;
use rune::{Align, El, ScrollSpec, Side, col, el, row};

const NEARLY: f64 = 80.0;
const FULL: f64 = 100.0;

/// One that has started again since it was looked at is empty.
fn used(limit: &Limit, now: i64) -> f64 { if limit.resets.is_some_and(|at| at < now) { 0.0 } else { limit.used } }
fn heat(used: f64, plain: u32) -> u32 { if used >= FULL { 0xff8d81 } else if used >= NEARLY { 0xffb14a } else { plain } }
/// How long until it starts again, in few words.
fn resets(limit: &Limit, now: i64) -> String {
    let Some(at) = limit.resets else { return limit.when.clone() };
    match (at - now + 30_000).div_euclid(60_000) { ..=0 => "started again".into(), min @ 1..60 => format!("{min} min"), min @ 60..1440 => format!("{} h {} min", min / 60, min % 60), min => format!("{} d {} h", min / 1440, min / 60 % 24) }
}
/// All that can say it, the one with the least left first, each with its fullest window.
fn rows(state: &State) -> Vec<(&Shown, Option<&Limit>)> {
    let most = |one: &Shown| one.told.as_ref().and_then(|told| told.account.as_ref()).is_none_or(|account| account.signed_in);
    let mut all: Vec<_> = state.settings.all.iter().filter(|one| can_say(one) && (one.told.is_some() || one.plan.is_some())).map(|one| (one, one.plan.iter().filter(|_| most(one)).flat_map(|plan| &plan.limits).max_by(|a, b| used(a, state.now).total_cmp(&used(b, state.now))))).collect();
    all.sort_by(|a, b| { let of = |limit: Option<&Limit>| limit.map_or(-1.0, |limit| used(limit, state.now)); of(b.1).total_cmp(&of(a.1)) });
    all
}

/// The fullest window of each plan, the one that runs out first in front.
pub fn key(state: &State) -> Option<El> {
    let all: Vec<_> = rows(state).into_iter().filter_map(|(one, most)| Some((one, most?))).collect();
    if all.is_empty() { return None }
    let open = state.frame.plans;
    Some(press("plan-key", "How much of your plans is used", move |s: &mut State| if open { s.frame.plans = false } else { show(s) }).min_h(p(36.0)).px(p(12.0)).py(p(5.0)).radius(r(12.0)).fill(if open { hex(0x1a1a1a) } else { rune::Color::TRANSPARENT }).hover_fill(hex(0x1a1a1a)).press_scale(0.98)
        .child(row().flex_wrap().center_y().gap(p(12.0)).children(all.into_iter().map(|(one, most)| {
            let used = used(most, state.now).round();
            let ink = hex(heat(used, 0xb4b4b4));
            row().center_y().gap(p(6.0)).help(format!("{}, {}: {used}% used", name_for(one), most.name)).child(pic(icon_of(one), 16.0).color(ink)).child(words(format!("{used}%"), 13.5, 550.0, 0).color(ink))
        }))))
}
/// Opens it, and asks once more in the background.
pub fn show(state: &mut State) {
    state.frame.plans = true;
    crate::pages::usage::look(state);
}

pub fn plate(state: &State) -> El {
    let all = rows(state);
    let seen = all.iter().filter_map(|(one, _)| one.plan.as_ref()).map(|plan| plan.at).max();
    let busy = state.usage.asking > 0;
    let mut head = row().w_full().h(p(40.0)).center_y().gap(p(8.0)).pl(p(12.0)).child(words("Your plans", 15.0, 650.0, INK)).child(space());
    head = if busy { head.child(turning(16.0)).child(words("Looking…", 13.0, 400.0, 0x9d9d9d)) } else { head.children(seen.map(|at| words(ago(at, state.now), 13.0, 400.0, 0x9d9d9d))) };
    head = head.child(bare("plans-again", "reload", "Look again", 18.0, 36.0, false, crate::pages::usage::look).disabled(busy));
    let list = col().key("plan-list").w_full().max_h(p(460.0)).scroll(ScrollSpec::default()).children(all.iter().map(|(one, most)| {
        let account = one.told.as_ref().and_then(|told| told.account.as_ref());
        let id = one.id.clone();
        let mut about = col().grow(1.0).min_w(0.0).gap(p(5.0)).child(row().center_y().gap(p(9.0)).child(words(name_for(one), 15.0, 600.0, INK)).children(account.map(|account| line(account.plan.clone(), 13.0, 400.0, 0x9d9d9d))));
        about = match most {
            Some(_) => about.children(one.plan.iter().flat_map(|plan| &plan.limits).map(|limit| window(limit, state.now))),
            None => about.child(words(if account.is_some_and(|account| !account.signed_in) { "Not signed in" } else if one.plan.as_ref().is_some_and(|plan| plan.limits.is_empty()) { "No plan with a limit" } else if busy { "Looking…" } else { "It did not say" }, 13.0, 400.0, 0x9d9d9d)),
        };
        press(format!("plan-of-{id}"), name_for(one), move |s: &mut State| { s.frame.plans = false; show_program(s, &id) }).w_full().min_w(0.0).items_start().gap(p(12.0)).px(p(12.0)).py(p(10.0)).radius(r(12.0)).hover_fill(hex(0x333333)).child(pic(icon_of(one), 22.0).color(hex(INK))).child(about)
    }));
    let none = all.is_empty().then(|| words("None of your agents can say how much of a plan is used. Claude Code, Codex, Grok and Antigravity can.", 15.0, 400.0, 0x9d9d9d).wrap().px(p(12.0)).pb(p(10.0)));
    let leads = |id: &'static str, name: &'static str, to: Page| press(id, name, move |s: &mut State| { s.frame.plans = false; s.go(to) }).w_full().h(p(38.0)).px(p(12.0)).radius(r(12.0)).hover_fill(hex(0x333333)).child(words(name, 14.5, 400.0, 0xc9c9c9)).child(space()).child(pic("right", 16.0).color(hex(0x9d9d9d)));
    col().key("plan-box").role("dialog").label("Your plans").w(p(384.0)).padding(p(8.0)).radius(r(18.0)).continuous_corners().fill(hex(0x242424)).anchored_fit("plan-key", if state.list { Side::Top } else { Side::Bottom }, Align::Start, 6.0).transition(opens()).modal(true, |s: &mut State| s.frame.plans = false)
        .child(head).child(list).children(none).child(el().h(p(6.0))).child(leads("plans-usage", "Tokens of each agent", Page::Usage)).child(leads("plans-accounts", "Your accounts", Page::Settings))
}
fn window(limit: &Limit, now: i64) -> El {
    let used = used(limit, now).round();
    let part = (if used > 0.0 { used.max(3.0) } else { 0.0 }).min(100.0) as f32 / 100.0;
    let bar = el().grow(1.0).min_w(p(30.0)).h(p(5.0)).radius(p(2.5)).fill(hex(0x454545)).child(el().w_frac(part).h_full().radius(p(2.5)).fill(hex(if used >= FULL { 0xff6d5e } else { heat(used, 0xd8d8d8) })).motion(MOVES));
    row().w_full().min_w(0.0).center_y().gap(p(9.0)).child(line(limit.name.clone(), 13.0, 400.0, 0x9d9d9d).w(p(88.0))).child(bar).child(row().w(p(42.0)).justify_end().child(words(format!("{used}%"), 13.5, 600.0, heat(used, INK)))).child(row().w(p(82.0)).justify_end().child(line(resets(limit, now), 13.0, 400.0, 0x9d9d9d)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_started_again_is_empty() {
        let limit = harnex_agents::Limit { name: "5 hours".into(), used: 93.0, resets: Some(90 * 60_000), when: String::new() };
        assert_eq!((super::used(&limit, 0), super::resets(&limit, 0)), (93.0, "1 h 30 min".into()));
        assert_eq!((super::used(&limit, 91 * 60_000), super::resets(&limit, 91 * 60_000)), (0.0, "started again".into()));
    }
}
