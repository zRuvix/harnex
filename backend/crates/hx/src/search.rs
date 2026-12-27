//! Looking through files, on all cores and without starting a program.

use globset::{GlobBuilder, GlobMatcher};
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder, Sink, SinkContext, SinkMatch};
use ignore::{WalkBuilder, WalkState};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, atomic::{AtomicUsize, Ordering}},
    time::SystemTime,
};

/// Folders nobody means when they look for something.
const SKIPPED: [&str; 6] = [".git", "node_modules", ".venv", "__pycache__", "target", ".harnex"];
const MOST_FILES: usize = 200;
const MOST_LINES: usize = 250;
const LONGEST: usize = 300;

fn walk(folder: &Path) -> WalkBuilder {
    let top = folder.to_path_buf();
    let mut walk = WalkBuilder::new(folder);
    // The copies agents work in are no Git folders themselves. What is left out there is left out here.
    walk.hidden(false).require_git(false).parents(false).filter_entry(move |entry| entry.path() == top || !entry.file_name().to_str().is_some_and(|name| SKIPPED.contains(&name)));
    walk
}

fn glob(pattern: &str) -> Result<GlobMatcher, String> {
    let pattern = pattern.trim().trim_start_matches("./");
    // `*.rs` means everywhere, the way people say it.
    let pattern = if pattern.contains('/') { pattern.to_string() } else { format!("**/{pattern}") };
    GlobBuilder::new(&pattern).literal_separator(true).build().map(|glob| glob.compile_matcher()).map_err(|why| why.to_string())
}

pub fn shown(path: &Path, from: &Path) -> String {
    path.strip_prefix(from).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

/// Files by their names, the newest first.
pub fn files(cwd: &Path, folder: &Path, pattern: &str) -> Result<String, String> {
    let glob = glob(pattern)?;
    let found = Mutex::new(Vec::<(SystemTime, PathBuf)>::new());
    walk(folder).build_parallel().run(|| Box::new(|entry| {
        if let Ok(entry) = entry && entry.file_type().is_some_and(|kind| kind.is_file()) && glob.is_match(entry.path().strip_prefix(folder).unwrap_or(entry.path())) {
            let at = entry.metadata().ok().and_then(|about| about.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
            found.lock().unwrap().push((at, entry.into_path()));
        }
        WalkState::Continue
    }));
    let mut found = found.into_inner().unwrap();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    if found.is_empty() {
        return Ok("No file has such a name.".into());
    }
    let more = found.len().saturating_sub(MOST_FILES);
    let mut text = found.iter().take(MOST_FILES).map(|(_, path)| shown(path, cwd)).collect::<Vec<_>>().join("\n");
    if more > 0 {
        text.push_str(&format!("\n… and {more} more. Say more exactly what you look for."));
    }
    Ok(text)
}

pub struct Grep {
    pub pattern: String,
    pub glob: Option<String>,
    pub any_case: bool,
    /// Lines around each one.
    pub around: usize,
    /// Only which files, and how often.
    pub names: bool,
}

struct Hits {
    lines: Vec<String>,
    count: usize,
}

impl Hits {
    fn line(&mut self, number: Option<u64>, mark: char, bytes: &[u8]) {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_end();
        let cut: String = text.chars().take(LONGEST).collect();
        self.lines.push(format!("{}{mark} {cut}{}", number.unwrap_or(0), if cut.len() < text.len() { "…" } else { "" }));
    }
}

impl Sink for Hits {
    type Error = std::io::Error;
    fn matched(&mut self, _: &Searcher, hit: &SinkMatch<'_>) -> Result<bool, Self::Error> {
        self.count += 1;
        self.line(hit.line_number(), ':', hit.bytes());
        Ok(self.count < MOST_LINES)
    }
    fn context(&mut self, _: &Searcher, near: &SinkContext<'_>) -> Result<bool, Self::Error> {
        self.line(near.line_number(), '-', near.bytes());
        Ok(true)
    }
    fn context_break(&mut self, _: &Searcher) -> Result<bool, Self::Error> {
        self.lines.push("--".into());
        Ok(true)
    }
}

/// Lines by what is in them.
pub fn grep(cwd: &Path, folder: &Path, what: &Grep) -> Result<String, String> {
    let build = |pattern: &str, plain: bool| RegexMatcherBuilder::new().case_insensitive(what.any_case).fixed_strings(plain).line_terminator(Some(b'\n')).build(pattern);
    // `foo(` is no pattern, but everybody can see what is meant.
    let matcher = build(&what.pattern, false).or_else(|_| build(&what.pattern, true)).map_err(|why| why.to_string())?;
    let glob = what.glob.as_deref().filter(|glob| !glob.is_empty()).map(glob).transpose()?;
    let found = Mutex::new(BTreeMap::<String, Hits>::new());
    let sum = AtomicUsize::new(0);
    walk(folder).build_parallel().run(|| {
        let mut searcher = SearcherBuilder::new().line_number(true).before_context(what.around).after_context(what.around).binary_detection(BinaryDetection::quit(0)).build();
        let (matcher, glob, found, sum) = (matcher.clone(), &glob, &found, &sum);
        Box::new(move |entry| {
            let Ok(entry) = entry else { return WalkState::Continue };
            if !entry.file_type().is_some_and(|kind| kind.is_file()) || glob.as_ref().is_some_and(|glob| !glob.is_match(entry.path().strip_prefix(folder).unwrap_or(entry.path()))) {
                return WalkState::Continue;
            }
            let mut hits = Hits { lines: vec![], count: 0 };
            if searcher.search_path(&matcher, entry.path(), &mut hits).is_ok() && hits.count > 0 {
                sum.fetch_add(hits.count, Ordering::Relaxed);
                found.lock().unwrap().insert(shown(entry.path(), cwd), hits);
            }
            // Far more than anybody reads. The rest would only cost time.
            if sum.load(Ordering::Relaxed) > MOST_LINES * 40 { WalkState::Quit } else { WalkState::Continue }
        })
    });
    let found = found.into_inner().unwrap();
    let sum = sum.into_inner();
    if found.is_empty() {
        return Ok("Nothing found.".into());
    }
    let mut out = String::new();
    let (mut lines, mut files) = (0, 0);
    for (path, hits) in &found {
        if lines >= MOST_LINES || files >= MOST_FILES {
            break;
        }
        files += 1;
        if what.names {
            out.push_str(&format!("{path} ({})\n", hits.count));
            continue;
        }
        out.push_str(&format!("{path}\n"));
        let room = MOST_LINES - lines;
        hits.lines.iter().take(room).for_each(|line| out.push_str(&format!("  {line}\n")));
        lines += hits.lines.len().min(room);
        out.push('\n');
    }
    out.push_str(&format!("{sum} in {} files{}", found.len(), if files < found.len() || lines >= MOST_LINES { ", not all of them shown. Say more exactly what you look for." } else { "" }));
    Ok(out)
}

/// What is in a folder.
pub fn list(folder: &Path) -> Result<String, String> {
    let mut all: Vec<String> = std::fs::read_dir(folder).map_err(|why| why.to_string())?.flatten().map(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() { format!("{name}/") } else { name }
    }).collect();
    all.sort();
    let more = all.len().saturating_sub(MOST_FILES);
    all.truncate(MOST_FILES);
    if more > 0 {
        all.push(format!("… and {more} more"));
    }
    Ok(if all.is_empty() { "There is nothing in it.".into() } else { all.join("\n") })
}

/// The project at a glance, so that nobody has to begin with a look around.
pub fn glance(cwd: &Path) -> String {
    const MOST: usize = 140;
    let mut all: Vec<String> = walk(cwd).max_depth(Some(3)).build().flatten().filter(|entry| entry.depth() > 0).take(4000).map(|entry| {
        let end = if entry.file_type().is_some_and(|kind| kind.is_dir()) { "/" } else { "" };
        format!("{}{end}", shown(entry.path(), cwd))
    }).collect();
    // The upper ones matter most.
    all.sort_by_key(|path| (path.trim_end_matches('/').matches('/').count(), path.clone()));
    let more = all.len().saturating_sub(MOST);
    all.truncate(MOST);
    all.sort();
    if more > 0 {
        all.push("… there is more".into());
    }
    all.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_finds_what_is_there() {
        let folder = tempfile::tempdir().unwrap();
        let at = folder.path();
        for (name, text) in [("src/a.rs", "fn one() {}\nfn two() {}\n"), ("src/deep/b.rs", "// one(\n"), ("node_modules/c.rs", "one"), ("out/d.rs", "one"), (".gitignore", "out/\n")] {
            let path = at.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let look = |pattern: &str, names| grep(at, at, &Grep { pattern: pattern.into(), glob: Some("*.rs".into()), any_case: false, around: 0, names }).unwrap();
        let all = look("one", false);
        assert!(all.contains("src/a.rs\n  1: fn one() {}") && all.contains("src/deep/b.rs") && all.ends_with("2 in 2 files"), "{all}");
        assert!(look("one(", true).starts_with("src/a.rs (1)"));
        let mut names: Vec<_> = files(at, at, "*.rs").unwrap().lines().map(String::from).collect();
        names.sort();
        assert_eq!(names, ["src/a.rs", "src/deep/b.rs"]);
        assert_eq!(files(at, at, "src/*.rs").unwrap(), "src/a.rs");
        assert!(!glance(at).contains("node_modules"));
    }
}
