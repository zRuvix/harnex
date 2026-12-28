//! `harnex`: starts everything and opens the app.

use harnex_server::{Options, data_folder, start};

const HELP: &str = "Harnex lets AI agents work together on your projects.

  harnex                 Starts it and opens the app in your browser
  harnex --no-open       Starts it and only shows the address
  harnex doctor          Shows which agents and which browser are on this computer

  --port <number>        Listens on this port. Any free one if left out
  --data <folder>        Keeps its data here instead of in your user folder
  --browser-window       Shows the agents' browser in a window of its own as well
";

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    let small = harnex_agents::small_runtime;
    match args.peek().map(String::as_str) {
        // These are started by Harnex itself and speak over their input and output.
        #[cfg(debug_assertions)]
        Some("demo-agent") => small()?.block_on(harnex_agents::demo::run()),
        Some("agent") => small()?.block_on(harnex_engine::own_agent()),
        Some("mcp-bridge") => small()?.block_on(harnex_agents::bridge::run()),
        Some("doctor") => doctor(),
        Some("help" | "--help" | "-h") => print!("{HELP}"),
        Some("--version" | "-V") => println!("harnex {}", env!("CARGO_PKG_VERSION")),
        _ => return tokio::runtime::Runtime::new()?.block_on(serve(args)),
    }
    Ok(())
}

async fn serve(mut args: impl Iterator<Item = String>) -> anyhow::Result<()> {
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_env("HARNEX_LOG").unwrap_or_else(|_| "warn".into())).with_writer(std::io::stderr).init();
    let mut options = Options { data: data_folder(), port: 0, program: std::env::current_exe()?, browser_window: false, ssh: std::env::var_os("HARNEX_SSH").map(Into::into) };
    let mut open = true;
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| anyhow::anyhow!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => options.port = value()?.parse()?,
            "--data" => options.data = std::path::absolute(value()?)?,
            "--browser-window" => options.browser_window = true,
            "--no-open" => open = false,
            other => anyhow::bail!("There is no {other}. `harnex help` shows what there is."),
        }
    }
    let running = start(options).await?;
    println!("Harnex is ready: {}", running.address());
    if open {
        show(&running.address());
    }
    wait_for_end().await;
    println!("Ending the agents");
    running.end().await;
    Ok(())
}

async fn wait_for_end() {
    #[cfg(unix)]
    {
        let mut asked = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signals");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = asked.recv() => {} }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

fn show(address: &str) {
    let (program, first): (&str, &[&str]) = if cfg!(windows) { ("rundll32", &["url.dll,FileProtocolHandler"]) } else if cfg!(target_os = "macos") { ("open", &[]) } else { ("xdg-open", &[]) };
    let _ = std::process::Command::new(program).args(first).arg(address).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
}

fn doctor() {
    println!("Agents");
    for app in harnex_agents::apps(&harnex_agents::Look::now(), |_| String::new()) {
        println!("  {} {:<16} {}", if app.here { "+" } else { "-" }, app.name, app.hint);
    }
    println!("Browser\n  {}", harnex_browser::find().map_or("- None. Install Chrome, Edge or Chromium".into(), |path| format!("+ {}", path.display())));
    let git = std::process::Command::new("git").arg("--version").output().ok().filter(|out| out.status.success());
    println!("Git\n  {}", git.map_or("- Missing. Harnex needs it for the agents' own copies".into(), |out| format!("+ {}", String::from_utf8_lossy(&out.stdout).trim())));
}
