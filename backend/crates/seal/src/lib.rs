//! Closes bytes with the Data Protection API of Windows. The key belongs to the account of the person,
//! and Windows keeps it. On another computer or in another account nobody can open them.
//!
//! A program that runs as the same person can ask Windows as well. This keeps keys out of backups,
//! copies and anything that only reads files. It is no wall against a program the person started.

#[cfg(windows)]
pub use windows::{close, open};

/// Whether this system can do it. Elsewhere the file is one that only the person can read.
pub const HERE: bool = cfg!(windows);

#[cfg(not(windows))]
pub fn close(_: &[u8]) -> std::io::Result<Vec<u8>> {
    Err(std::io::ErrorKind::Unsupported.into())
}
#[cfg(not(windows))]
pub fn open(_: &[u8]) -> std::io::Result<Vec<u8>> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(windows)]
mod windows {
    use std::{io, ptr};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    };

    /// Goes in with every one, so that what another program closed is not taken for ours. It is no secret.
    const OURS: &[u8] = b"Harnex keys 1";

    fn blob(bytes: &[u8]) -> io::Result<CRYPT_INTEGER_BLOB> {
        Ok(CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).map_err(|_| io::ErrorKind::InvalidInput)?, pbData: bytes.as_ptr().cast_mut() })
    }

    pub fn close(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let (from, ours, mut to) = (blob(bytes)?, blob(OURS)?, CRYPT_INTEGER_BLOB::default());
        // SAFETY: both blobs point to slices that outlive the call, and Windows only reads them. What may be null is null.
        let done = unsafe { CryptProtectData(&from, ptr::null(), &ours, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) };
        take(done, to)
    }

    pub fn open(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let (from, ours, mut to) = (blob(bytes)?, blob(OURS)?, CRYPT_INTEGER_BLOB::default());
        // SAFETY: the same as above.
        let done = unsafe { CryptUnprotectData(&from, ptr::null_mut(), &ours, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut to) };
        take(done, to)
    }

    /// Copies what Windows gave back, and gives its memory back to it.
    fn take(done: i32, to: CRYPT_INTEGER_BLOB) -> io::Result<Vec<u8>> {
        if done == 0 {
            return Err(io::Error::last_os_error());
        }
        if to.pbData.is_null() {
            return Ok(vec![]);
        }
        // SAFETY: when it worked, `pbData` leads to `cbData` bytes that are ours until `LocalFree`, which comes once.
        unsafe {
            let there = std::slice::from_raw_parts_mut(to.pbData, to.cbData as usize);
            let bytes = there.to_vec();
            there.fill(0);
            LocalFree(to.pbData.cast());
            Ok(bytes)
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn what_is_closed_opens_again() {
        let closed = close(b"sk-very-secret").unwrap();
        assert!(!closed.windows(6).any(|part| part == b"secret"));
        assert_eq!(open(&closed).unwrap(), b"sk-very-secret");
        assert_eq!(open(&close(b"").unwrap()).unwrap(), b"");
    }

    #[test]
    fn what_was_touched_stays_closed() {
        let mut closed = close(b"sk-very-secret").unwrap();
        let last = closed.len() - 1;
        closed[last] ^= 1;
        assert!(open(&closed).is_err());
        assert!(open(b"{}").is_err());
    }
}
