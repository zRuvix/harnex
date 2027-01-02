//! Harnex in a window that draws itself. The engine runs in the same program, and there is no web page.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod desktop;
mod engine;
mod pages;
#[cfg(any(test, debug_assertions, feature = "sample"))]
mod sample;
mod shell;
mod sound;
mod state;
mod ui;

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
    // A picture of a sample needs neither an engine nor a place beside the clock.
    let drawn = std::env::args().any(|arg| arg == "--snap" || arg == "--tree");
    // Whoever starts it twice gets the window that is there.
    if !drawn && !rune::single_instance(desktop::ID) { return Ok(()) }
    let app = AppSpec::<State> {
        min_size: Some((720.0, 480.0)),
        scenes: SCENES,
        fonts: FONTS,
        families: ("Onest Variable, Onest", "Geist Mono Variable, Geist Mono"),
        poll: Some(|state, _, tx| state.tick(tx)),
        on_key: Some(shell::on_key),
        ..AppSpec::new("Harnex", (1440.0, 900.0), State::default, shell::view)
    }.with_state(State::default()).titlebar(Titlebar::new(shell::TOP));
    if drawn { app.run(); return Ok(()) }
    let ends = engine::start(app.handle().into(), Options { data: data_folder(), port: 0, program: std::env::current_exe()?, browser_window: false, ssh: std::env::var_os("HARNEX_SSH").map(Into::into) })?;
    let (app, desktop) = desktop::dress(app);
    app.run();
    // Agents are programs of their own. They end with this one.
    ends.end();
    desktop.end();
    Ok(())
}

#[cfg(test)]
mod tests;
