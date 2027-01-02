//! Where shared files lie. Each is stored under the fingerprint of its content, so the same
//! picture given to five agents is there once, and nobody can change it after it was shared.

use crate::{Error, Result};
use harnex_core::rules::MOST_BYTES;
use sha2::{Digest, Sha256};
use std::{fs, io, path::PathBuf};

pub struct Shelf(PathBuf);

/// What was put on the shelf.
#[derive(Clone, Debug)]
pub struct Kept {
    pub hash: String,
    pub mime: String,
    pub size: u64,
    pub w: Option<u32>,
    pub h: Option<u32>,
}

impl Shelf {
    pub(crate) fn open(folder: PathBuf) -> Result<Self> {
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    fn path(&self, hash: &str) -> Result<PathBuf> {
        // It comes in over the network, so it may only be a fingerprint and never a way out of the folder.
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "There is no such file").into());
        }
        Ok(self.0.join(&hash[..2]).join(&hash[2..]))
    }

    /// Where it lies, or a place where nothing is when there cannot be one of that name.
    pub fn place(&self, hash: &str) -> PathBuf {
        self.path(hash).unwrap_or_default()
    }

    pub fn put(&self, bytes: &[u8], name: &str) -> Result<Kept> {
        if bytes.len() > MOST_BYTES {
            return Err(Error::TooLarge);
        }
        let hash: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        let path = self.path(&hash)?;
        if !path.exists() {
            let folder = path.parent().unwrap_or(&self.0);
            fs::create_dir_all(folder)?;
            // Written beside its place first, so that half a file never lies there.
            let half = folder.join(format!("{}.half-{}", &hash[2..10], std::process::id()));
            fs::write(&half, bytes)?;
            fs::rename(half, &path)?;
        }
        let size = imagesize::blob_size(bytes).ok();
        Ok(Kept { mime: mime_of(bytes, name), size: bytes.len() as u64, w: size.map(|size| size.width as u32), h: size.map(|size| size.height as u32), hash })
    }

    pub fn read(&self, hash: &str) -> Result<Vec<u8>> {
        Ok(fs::read(self.path(hash)?)?)
    }

    pub(crate) fn keep_only(&self, mut wanted: impl FnMut(&str) -> bool) -> Result<()> {
        for folder in fs::read_dir(&self.0)?.flatten().filter(|entry| entry.path().is_dir()) {
            let start = folder.file_name().to_string_lossy().into_owned();
            for file in fs::read_dir(folder.path())?.flatten() {
                let hash = format!("{start}{}", file.file_name().to_string_lossy());
                if hash.len() == 64 && !wanted(&hash) {
                    fs::remove_file(file.path())?;
                }
            }
        }
        Ok(())
    }
}

/// Goes by what is in it for pictures, and by the name for all else. A page is never served as a page.
fn mime_of(bytes: &[u8], name: &str) -> String {
    let starts = |with: &[u8]| bytes.starts_with(with);
    if starts(b"\x89PNG\r\n\x1a\n") {
        "image/png".into()
    } else if starts(b"\xff\xd8\xff") {
        "image/jpeg".into()
    } else if starts(b"GIF8") {
        "image/gif".into()
    } else if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        "image/webp".into()
    } else {
        let guess = mime_guess::from_path(name).first_or_octet_stream();
        match guess.type_().as_str() {
            "image" if guess.subtype() != "svg" => "application/octet-stream".into(),
            _ if std::str::from_utf8(bytes).is_ok() && guess.essence_str() == "application/octet-stream" => "text/plain".into(),
            _ => guess.essence_str().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x20\0\0\0\x10\x08\x06\0\0\0";

    #[test]
    fn the_same_file_lies_there_once() {
        let folder = tempfile::tempdir().unwrap();
        let shelf = Shelf::open(folder.path().into()).unwrap();
        let one = shelf.put(PNG, "a.png").unwrap();
        let two = shelf.put(PNG, "b.txt").unwrap();
        assert_eq!(one.hash, two.hash);
        assert_eq!((two.mime.as_str(), two.w, two.h), ("image/png", Some(32), Some(16)));
        assert_eq!(shelf.read(&one.hash).unwrap(), PNG);
    }

    #[test]
    fn a_name_does_not_make_a_picture() {
        assert_eq!(mime_of(b"hello", "a.png"), "application/octet-stream");
        assert_eq!(mime_of(b"fn main() {}", "main.rs"), "text/x-rust");
        assert_eq!(mime_of(b"hello", "NOTES"), "text/plain");
    }

    #[test]
    fn nobody_reads_beside_the_shelf() {
        let folder = tempfile::tempdir().unwrap();
        let shelf = Shelf::open(folder.path().into()).unwrap();
        assert!(shelf.read("../../etc/passwd").is_err());
        assert!(shelf.read(&"/".repeat(64)).is_err());
    }
}
