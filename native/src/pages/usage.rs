//! How much each agent used, on one scale. One dot is always the same number of tokens.

use crate::shell::plate;
use crate::state::{Page, State};
use crate::ui::*;
use chrono::{Datelike, Duration as Days, Local, TimeZone, Timelike};
use harnex_core::Agent;
use harnex_engine::Shown;
use rune::{El, LineCap, ScrollSpec, Shape, Tx, col, el, row};
use std::collections::BTreeMap;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
const ROWS: usize = 8;
const UNITS: [f64; 23] = [0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 3.0, 4.0, 5.0, 8.0, 10.0, 15.0, 20.0, 25.0, 40.0, 50.0, 60.0, 80.0, 100.0, 150.0, 200.0];
/// From here on somebody should know.
const NEARLY: f64 = 80.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Span { #[default] Day, Week, Month }
type Used = BTreeMap<String, Vec<u64>>;
#[derive(Default)]
pub struct Usage {
    span: Span,
    pub table: bool,
    over: Option<usize>,
    pub used: Used,
    pub today: Used,
    /// How many programs are still asked for what is left of their plan.
    pub asking: usize,
    pub next_refresh: i64,
    wide: f32,
}

impl Span {
    fn count(self) -> usize { match self { Self::Day => 24, Self::Week => 7, Self::Month => 30 } }
    fn day(self, i: usize, style: &str) -> String { (Local::now() - Days::days((self.count() - 1 - i) as i64)).format(style).to_string() }
    fn hour(i: usize) -> String { format!("{:02}:00", (Local::now().hour() as usize + 1 + i) % 24) }
    fn label(self, i: usize) -> String {
        match self { Self::Day => Self::hour(i), Self::Week if i == 6 => "Today".into(), Self::Week => self.day(i, "%A"), Self::Month if i == 29 => "Today".into(), Self::Month => format!("{} days ago", 29 - i) }
    }
    fn mark(self, i: usize) -> String {
        match self { Self::Day => if i % 4 == 3 { Self::hour(i) } else { String::new() }, Self::Week => self.day(i, "%a"), Self::Month if i == 29 => "today".into(), Self::Month => if (29 - i).is_multiple_of(7) { format!("{} d ago", 29 - i) } else { String::new() } }
    }
}
/// The next midnight of the person.
fn midnight() -> i64 {
    let day = Local::now().date_naive() + Days::days(1);
    Local.with_ymd_and_hms(day.year(), day.month(), day.day(), 0, 0, 0).earliest().map_or_else(harnex_core::now, |at| at.timestamp_millis())
}
fn thousands(k: f64) -> String {
    if k >= 1000.0 { format!("{:.1}M", k / 1000.0) } else if k > 0.0 && k < 10.0 && k.fract() != 0.0 { format!("{k:.1}k") } else { format!("{}k", k.round()) }
}

pub fn look(state: &mut State) {
    let Some(link) = state.link.clone() else { return };
    read(state);
    link.harnesses_with_limits();
}

pub fn refresh(state: &mut State) {
    let Some(link) = &state.link else { return };
    if state.usage.asking != 0 { return }
    state.usage.next_refresh = harnex_core::now() + 5 * 60_000;
    for one in state.settings.all.iter().filter(|one| can_say(one)) {
        state.usage.asking += 1;
        link.limits(one.id.clone(), one.told.is_none());
    }
}
/// The numbers of the span that is shown. They come anew whenever an agent is through with something.
pub fn read(state: &State) {
    let Some(link) = &state.link else { return };
    let span = state.usage.span;
    let (every, until) = if span == Span::Day { (HOUR, (harnex_core::now() + HOUR - 1) / HOUR * HOUR) } else { (DAY, midnight()) };
    link.room_ask(move |room| async move { Ok((room.usage(every, span.count(), Some(until))?, room.usage(DAY, 1, Some(midnight()))?)) }, move |state, (used, today), _| if state.usage.span == span { (state.usage.used, state.usage.today) = (used, today) });
}
pub fn can_say(one: &Shown) -> bool {
    matches!(one.of, "claude" | "codex" | "grok" | "antigravity") && one.program.is_some() && one.setup["off"] != true && !(one.shares && one.setup["shared"] == true)
}

/// Keep the newest reading for each known login. Unknown logins stay separate.
pub(crate) fn plan_accounts(all: &[Shown]) -> Vec<&Shown> {
    use super::settings::programs::identity;
    let mut rows: Vec<&Shown> = Vec::new();
    for one in all.iter().filter(|one| can_say(one) && (one.told.is_some() || one.plan.is_some())) {
        if let Some(who) = identity(one)
            && let Some(old) = rows.iter_mut().find(|other| other.of == one.of && identity(other).is_some_and(|id| id.eq_ignore_ascii_case(who))) {
            let reading = |one: &Shown| one.plan.as_ref().filter(|plan| !plan.limits.is_empty()).map(|plan| plan.at);
            if reading(one) > reading(old) { *old = one }
        } else {
            rows.push(one);
        }
    }
    rows
}

pub(crate) fn signed_in(one: &Shown) -> bool {
    one.told.as_ref().and_then(|told| told.account.as_ref()).is_none_or(|account| account.signed_in)
}

pub fn usage(state: &State) -> El {
    let (span, table, over) = (state.usage.span, state.usage.table, state.usage.over);
    let count = span.count();
    let all: Vec<(&Agent, Vec<f64>)> = state.agents.iter().map(|agent| (agent, state.usage.used.get(&agent.id).map_or(vec![0.0; count], |all| { let mut all: Vec<f64> = all.iter().map(|tokens| *tokens as f64 / 1000.0).collect(); all.resize(count, 0.0); all }))).collect();
    let total: f64 = all.iter().flat_map(|(_, values)| values).sum();
    let most = all.iter().max_by(|a, b| a.1.iter().sum::<f64>().total_cmp(&b.1.iter().sum::<f64>())).filter(|_| total > 0.0);
    let head = row().w_full().center_y().gap(p(18.0)).mb(p(18.0)).child(words("Usage", 26.0, 700.0, INK)).child(space())
        .child(choice("How far back", &span, vec![(Span::Day, "24 hours".into()), (Span::Week, "7 days".into()), (Span::Month, "30 days".into())], |s, span| { s.usage.span = span; s.usage.used.clear(); s.usage.over = None; read(s) }))
        .child(key_with("usage-table", "table", if table { "Show dots" } else { "Show numbers" }, false, |s: &mut State| s.usage.table = !s.usage.table));
    let mut sum = row().w_full().flex_wrap().items_end().gap(p(7.0)).mb(p(26.0)).child(words(thousands(total), 44.0, 700.0, INK)).child(words(match most { Some((agent, _)) => format!("tokens, and {} used the most.", agent.name), None => "tokens.".into() }, 19.0, 400.0, SOFT).pb(p(7.0)));
    sum = sum.child(words("What an agent does not count itself is estimated from what it read.", 19.0, 400.0, SOFT).pb(p(7.0)));
    let mut page = col().w_full().min_w(0.0).pb(p(50.0)).child(head).child(sum);
    if table { page = page.child(numbers(&all, span)) } else {
        // How many dots fit beside each other in a column, and what each one then has to stand for, so that the highest column just fits.
        let wide = (state.usage.wide - p(172.0)).max(300.0);
        let across = (((wide / count as f32 - 5.0) / 9.0).floor() as usize).clamp(1, 8);
        let highest = all.iter().flat_map(|(_, values)| values).fold(0.01f64, |most, value| most.max(*value));
        let dot = UNITS.into_iter().find(|unit| highest / unit <= (ROWS * across) as f64).unwrap_or(500.0);
        let mut says = format!("One dot is {} tokens.", if dot < 1.0 { format!("{}", (dot * 1000.0).round()) } else { format!("{dot}k") });
        if let Some(over) = over { says += &format!(" {}{}: {} together.", if span == Span::Day { "At " } else { "" }, span.label(over), thousands(all.iter().map(|(_, values)| values[over]).sum())) }
        page = page.child(col().key("dot-charts").w_full().gap(p(14.0)).on_layout(|s: &mut State, rect| s.usage.wide = rect[2]).child(words(says, 15.0, 400.0, SOFT)).children(all.iter().enumerate().map(|(i, (agent, values))| chart(agent, values, span, dot, across, over, i + 1 == all.len()))));
    }
    page = page.children(plans(state)).child(words("Limits for a day", 19.0, 700.0, INK).mt(p(34.0)).mb(p(12.0)));
    let stop = state.prefs.stop_at_limit;
    page = page.child(row().w_full().max_w(p(640.0)).h(p(42.0)).center_y().gap(p(11.0)).mb(p(8.0)).child(pic("pause", 20.0).color(hex(if stop { INK } else { SOFT }))).child(words("Pause an agent when it reaches its limit", 15.0, 450.0, if stop { INK } else { SOFT }).grow(1.0)).child(toggle("stop-at-limit", "Pause an agent when it reaches its limit", stop, move |s: &mut State| s.prefer(|prefs| prefs.stop_at_limit = !stop))));
    page = page.children(state.agents.iter().map(|agent| limit(state, agent)));
    if state.agents.is_empty() { page = page.child(row().gap(p(5.0)).py(p(10.0)).child(words("Nobody is connected, so nothing is used.", 15.0, 400.0, SOFT)).child(text_key("usage-add", "Add somebody", |s: &mut State| s.go(Page::Start)))) }
    plate("usage".into()).child(col().key("scroll").w_full().h_full().px(p(26.0)).pt(p(24.0)).scroll(ScrollSpec::default()).child(page))
}

fn chart(agent: &Agent, values: &[f64], span: Span, dot: f64, across: usize, over: Option<usize>, last: bool) -> El {
    let (count, ink, total) = (span.count(), tint(&agent.color), values.iter().sum::<f64>());
    let says = over.map_or(thousands(total), |over| format!("{}, {}", thousands(values[over]), span.label(over)));
    let (id, own) = (agent.id.clone(), values.to_vec());
    let dots = el().key(format!("dots-{id}")).w_full().h(p(84.0)).role("img").label(format!("{} used {} tokens", agent.name, thousands(total))).shape_with(move |[w, h], _| {
        let (column, pitch) = (w / count as f32, h / ROWS as f32);
        let step = pitch.min((column - 3.0) / across as f32);
        let mut shape = Shape::with_capacity(count * ROWS * across);
        for (i, value) in own.iter().enumerate() {
            // Wide columns hold several dots side by side.
            let lit = (value / dot).round() as usize;
            for j in 0..ROWS { for k in 0..across {
                let on = j * across + k < lit;
                let size = pitch * if on { 0.74 } else { 0.26 };
                let color = if on { hex(ink).alpha(if over.is_some_and(|over| over != i) { 0.5 } else { 1.0 }) } else { hex(if over == Some(i) { 0x5a5a5a } else { 0x2f2f2f }) };
                let at = [column * i as f32 + column / 2.0 + (k as f32 - (across as f32 - 1.0) / 2.0) * step, h - (j as f32 + 0.5) * pitch];
                shape = shape.line(at, at, size, LineCap::Round, color);
            } }
        }
        shape
    });
    // One piece for each column, so that it is known which one the pointer is on.
    let over_them = row().absolute(0.0, 0.0).w_full().h_full().children((0..count).map(|i| el().key(format!("over-{id}-{i}")).grow(1.0).w(0.0).h_full().hit().on_hover_change(move |s: &mut State, on, _: &mut Tx| if on { s.usage.over = Some(i) } else if s.usage.over == Some(i) { s.usage.over = None })));
    let mut right = col().grow(1.0).w(0.0).child(el().w_full().h(p(84.0)).child(dots).child(over_them));
    if last { right = right.child(row().w_full().h(p(26.0)).items_end().children((0..count).map(|i| el().grow(1.0).w(0.0).h(p(18.0)).child(row().absolute_frac(0.5, 0.0).w(0.0).justify_center().child(words(span.mark(i), 13.0, 400.0, 0x8a8a8a)))))) }
    let chat = agent.id.clone();
    row().key(format!("chart-{}", agent.id)).w_full().min_w(0.0).items_start().child(press(format!("chart-name-{chat}"), agent.name.clone(), move |s: &mut State| s.chat(&chat)).w(p(172.0)).h(p(84.0)).child(col().gap(p(2.0)).child(row().center_y().gap(p(7.0)).child(pic(&agent.icon, 17.0).color(hex(INK))).child(words(agent.name.clone(), 15.0, 600.0, INK))).child(words(says, 13.5, 400.0, SOFT)))).child(right)
}

fn numbers(all: &[(&Agent, Vec<f64>)], span: Span) -> El {
    let cell = |what: String, bold: bool, ink: u32| el().grow(1.0).w(0.0).child(line(what, 15.0, if bold { 650.0 } else { 500.0 }, ink));
    let head = row().w_full().h(p(34.0)).center_y().px(p(14.0)).child(cell("When".into(), false, SOFT)).children(all.iter().map(|(agent, _)| cell(agent.name.clone(), false, SOFT))).child(cell("Together".into(), false, SOFT));
    let rows = (0..span.count()).filter(|i| all.iter().any(|(_, values)| values[*i] > 0.0)).enumerate().map(|(at, i)| {
        row().key(format!("hour-{i}")).w_full().h(p(34.0)).center_y().px(p(14.0)).radius(r(8.0)).fill(if at % 2 == 0 { hex(0x181818) } else { rune::Color::TRANSPARENT })
            .child(cell(span.label(i), false, SOFT)).children(all.iter().map(|(_, values)| cell(thousands(values[i]), false, INK))).child(cell(thousands(all.iter().map(|(_, values)| values[i]).sum()), true, INK))
    });
    col().key("numbers").w_full().transition(rises()).child(head).children(rows)
}

/// What is left of what the person pays for, as the programs say it.
fn plans(state: &State) -> Option<El> {
    let all: Vec<_> = plan_accounts(&state.settings.all).into_iter().filter(|one| signed_in(one) && one.plan.as_ref().is_some_and(|plan| !plan.limits.is_empty())).collect();
    if all.is_empty() && state.usage.asking == 0 { return None }
    let mut page = col().key("plans").w_full().max_w(p(860.0)).gap(p(8.0)).child(words("Your plans", 19.0, 700.0, INK).mt(p(34.0)).mb(p(4.0)));
    if all.is_empty() { page = page.child(loading("Asking your agents")) }
    Some(page.children(all.into_iter().map(|one| {
        let account = one.told.as_ref().and_then(|told| told.account.as_ref());
        let name = row().w(p(210.0)).center_y().gap(p(11.0)).child(pic(super::settings::icon_of(one), 20.0).color(hex(INK))).child(col().min_w(0.0).child(line(super::settings::name_for(one), 15.0, 600.0, INK)).children(account.filter(|account| !account.plan.is_empty()).map(|account| line(account.plan.clone(), 13.5, 400.0, SOFT))));
        row().key(format!("plan-{}", one.id)).w_full().min_w(0.0).center_y().gap(p(18.0)).px(p(18.0)).py(p(15.0)).radius(r(15.0)).continuous_corners().fill(hex(0x181818)).transition(rises()).child(name).child(col().grow(1.0).w(0.0).gap(p(6.0)).children(one.plan.iter().flat_map(|plan| &plan.limits).map(|limit| {
            // One that has started again since it was looked at is empty.
            let used = if limit.resets.is_some_and(|at| at < state.now) { 0.0 } else { limit.used }.round();
            let ink = if used >= NEARLY { 0xffb14a } else { INK };
            row().w_full().min_h(p(26.0)).center_y().gap(p(14.0)).child(line(limit.name.clone(), 15.0, 550.0, INK).w(p(110.0))).child(cells(used / 100.0, 20, ink)).child(words(format!("{used}% used"), 15.0, 400.0, ink).w(p(84.0))).child(line(resets(limit.resets, &limit.when, state.now), 13.5, 400.0, SOFT).w(p(210.0)))
        })))
    })))
}
fn resets(at: Option<i64>, when: &str, now: i64) -> String {
    let Some(at) = at else { return if when.is_empty() { String::new() } else { format!("Starts again {when}") } };
    match (at - now + 30_000) / 60_000 {
        ..=0 => "Just started again".into(),
        minutes @ 1..60 => format!("Starts again in {minutes} min"),
        minutes @ 60..1440 => format!("Starts again in {} h {} min", minutes / 60, minutes % 60),
        _ => Local.timestamp_millis_opt(at).earliest().map_or(String::new(), |at| at.format("Starts again %a, %b %-d, %-I:%M %p").to_string()),
    }
}

fn limit(state: &State, agent: &Agent) -> El {
    let most = agent.most.map_or(400, |most| most as i64);
    let today = state.usage.today.get(&agent.id).and_then(|all| all.first()).map_or(0.0, |tokens| *tokens as f64 / 1000.0);
    let part = (today / most as f64).min(1.0);
    let stop = state.prefs.stop_at_limit;
    let moves = |by: i64| {
        let id = agent.id.clone();
        move |s: &mut State, _: &mut Tx| {
            let next = most + by;
            if next < 50 { return }
            let Some(link) = &s.link else { return };
            link.edit(&id, serde_json::json!({ "most": next }));
            // It stops at once when there is nothing left, and goes on when there is again.
            if stop && (today >= next as f64) != (today >= most as f64) { link.edit(&id, serde_json::json!({ "held": today >= next as f64 })) }
        }
    };
    row().key(format!("limit-{}", agent.id)).w_full().min_w(0.0).h(p(48.0)).center_y()
        .child(row().w(p(160.0)).center_y().gap(p(7.0)).child(pic(&agent.icon, 17.0).color(hex(INK))).child(line(agent.name.clone(), 15.0, 600.0, INK)))
        .child(cells(part, 40, tint(&agent.color)).mr(p(24.0))).child(row().w(p(130.0)).justify_end().child(words(format!("{} of {}{}", thousands(today), thousands(most as f64), if part >= 1.0 { ", full" } else { "" }), 15.0, 400.0, SOFT)))
        .child(bare(&format!("less-{}", agent.id), "minus", &format!("Lower the limit of {}", agent.name), 17.0, 42.0, false, moves(-50))).child(bare(&format!("more-{}", agent.id), "plus", &format!("Raise the limit of {}", agent.name), 17.0, 42.0, false, moves(50)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn numbers_are_short() {
        assert_eq!([0.0, 0.4, 12.6, 1500.0].map(super::thousands), ["0k", "0.4k", "13k", "1.5M"]);
        assert_eq!(super::resets(Some(90 * 60_000), "", 0), "Starts again in 1 h 30 min");
    }
}
