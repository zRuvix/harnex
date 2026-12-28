//! Whether anything in a folder is different, found out without starting git.
//!
//! Starting git takes a tenth of a second on Windows, and most of the time nothing has changed. So
//! the names, sizes and times of all files are added up to one number, and git is only asked when
//! that number is another one. To look at too many files is fine here, because then git is asked
//! once too often. To miss one is not: whatever cannot be read means that git has to look.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

/// Some disks only count time in steps. A file that is this new can change again without looking different.
const TOO_NEW: Duration = Duration::from_millis(50);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Glance {
    files: u64,
    sum: u64,
}

/// `left_out` is a file with what never belongs to a project. What the project ignores itself counts too.
/// With `made` git has just written all of it, and nobody else has been in there yet.
pub(crate) async fn glance(folder: &Path, left_out: PathBuf, made: bool) -> Option<Glance> {
    let folder = folder.to_path_buf();
    tokio::task::spawn_blocking(move || look(&folder, &left_out, made)).await.ok().flatten()
}

fn look(folder: &Path, left_out: &Path, made: bool) -> Option<Glance> {
    let mut walk = ignore::WalkBuilder::new(folder);
    walk.hidden(false).ignore(false).parents(false).git_exclude(false).git_global(true).git_ignore(true).require_git(false).follow_links(false);
    walk.filter_entry(|entry| entry.file_name() != ".git");
    // These count less than what the project says, the same as for git.
    if walk.add_ignore(left_out).is_some() {
        return None;
    }
    let settled = SystemTime::now() - TOO_NEW;
    let mut all = Glance { files: 0, sum: 0 };
    for entry in walk.build() {
        let entry = entry.ok()?;
        if entry.file_type().is_none_or(|kind| kind.is_dir()) {
            continue;
        }
        let about = entry.metadata().ok()?;
        let changed = about.modified().ok().filter(|at| made || *at < settled)?;
        let mut one = DefaultHasher::new();
        (entry.path(), about.len(), changed).hash(&mut one);
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            (about.ino(), about.mode(), about.ctime(), about.ctime_nsec()).hash(&mut one);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            (about.creation_time(), about.file_attributes()).hash(&mut one);
        }
        all.files += 1;
        all.sum = all.sum.wrapping_add(one.finish());
    }
    Some(all)
}
