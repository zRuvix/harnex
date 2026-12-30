//! Harnex in a window that draws itself. The engine runs in the same program, and there is no web page.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod diff;
mod link;
mod look;
#[cfg(any(test, debug_assertions, feature = "sample"))]
mod sample;
mod state;
mod view;
mod words;

use harnex_server::{Options, data_folder};
use rune::{AppSpec, Titlebar};
use state::State;

const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/onest-latin-wght-normal.ttf"), include_bytes!("../assets/fonts/onest-latin-ext-wght-normal.ttf"), include_bytes!("../assets/fonts/onest-cyrillic-wght-normal.ttf"),
    include_bytes!("../assets/fonts/onest-math-wght-normal.ttf"), include_bytes!("../assets/fonts/onest-symbols-wght-normal.ttf"),
    include_bytes!("../assets/fonts/geist-mono-latin-wght-normal.ttf"), include_bytes!("../assets/fonts/geist-mono-latin-ext-wght-normal.ttf"), include_bytes!("../assets/fonts/geist-mono-cyrillic-wght-normal.ttf"), include_bytes!("../assets/fonts/geist-mono-symbols2-wght-normal.ttf"),
];

#[cfg(any(debug_assertions, feature = "sample"))]
const SCENES: &[(&str, fn(&mut State))] = sample::SCENES;
#[cfg(not(any(debug_assertions, feature = "sample")))]
const SCENES: &[(&str, fn(&mut State))] = &[];

fn main() -> anyhow::Result<()> {
    let small = harnex_agents::small_runtime;
    let first = std::env::args().nth(1);
    match first.as_deref() {
        // These are started by Harnex itself and speak over their input and output.
        #[cfg(debug_assertions)]
        Some("demo-agent") => { small()?.block_on(harnex_agents::demo::run()); return Ok(()) }
        Some("agent") => { small()?.block_on(harnex_engine::own_agent()); return Ok(()) }
        Some("mcp-bridge") => { small()?.block_on(harnex_agents::bridge::run()); return Ok(()) }
        _ => {}
    }
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_env("HARNEX_LOG").unwrap_or_else(|_| "warn".into())).with_writer(std::io::stderr).init();
    let app = AppSpec::<State> {
        min_size: Some((720.0, 480.0)),
        scenes: SCENES,
        fonts: FONTS,
        families: ("Onest Variable, Onest", "Geist Mono Variable, Geist Mono"),
        poll: Some(|state, _, tx| state.tick(tx)),
        on_key: Some(view::on_key),
        ..AppSpec::new("Harnex", (1180.0, 780.0), State::default, view::view)
    }.with_state(State::default()).titlebar(Titlebar::new(view::TOP));
    // A picture of a sample needs no engine.
    let ends = if std::env::args().any(|arg| arg == "--snap" || arg == "--tree") { None } else {
        Some(link::start(app.handle().into(), Options { data: data_folder(), port: 0, program: std::env::current_exe()?, browser_window: false, ssh: std::env::var_os("HARNEX_SSH").map(Into::into) })?)
    };
    app.run();
    if let Some(ends) = ends { ends.end() }
    Ok(())
}

#[cfg(test)]
mod tests;
