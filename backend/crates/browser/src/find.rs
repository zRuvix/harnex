//! Finds a browser that is already there.

use std::path::PathBuf;

/// `HARNEX_BROWSER` first, then the usual places and names. A place is one look, and a name is many.
pub fn find() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("HARNEX_BROWSER") {
        return Some(PathBuf::from(path)).filter(|path| path.exists());
    }
    let named = ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser", "chrome", "msedge"];
    places().into_iter().find(|path| path.exists()).or_else(|| named.iter().find_map(|name| which::which(name).ok()))
}

fn places() -> Vec<PathBuf> {
    if cfg!(target_os = "macos") {
        return ["Google Chrome", "Chromium", "Microsoft Edge", "Brave Browser"].iter().map(|name| format!("/Applications/{name}.app/Contents/MacOS/{name}").into()).collect();
    }
    if cfg!(windows) {
        let programs = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"];
        let inside = [r"Google\Chrome\Application\chrome.exe", r"Microsoft\Edge\Application\msedge.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe", r"Chromium\Application\chrome.exe"];
        return inside.iter().flat_map(|path| programs.iter().filter_map(move |root| Some(PathBuf::from(std::env::var_os(root)?).join(path)))).collect();
    }
    vec![]
}
