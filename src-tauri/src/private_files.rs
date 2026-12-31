//! Rules shared by everything the app keeps in the home folder: where it goes,
//! how a passphrase protects it, and how it is written without following links
//! or replacing files.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use age::{
    pq, scrypt,
    secrecy::{ExposeSecret, SecretString},
    DecryptError, EncryptError,
};

#[cfg(test)]
use crate::faults;

/// Folders from the home folder down to the visits. Desktop and Documents are
/// avoided because iCloud Drive and OneDrive often sync them.
pub const VISITS: [&str; 2] = ["Patient Side Scribe", "visits"];

/// scrypt with N = 2^18, which needs 256 MiB. Fixed so that a file with an
/// inflated cost is refused.
pub const WORK_FACTOR: u8 = 18;

const CHANGE_LOCK_FILE: &str = "library.lock";
/// Changes under the lock take milliseconds. Deleting a long visit takes longer.
const CHANGE_LOCK_WAIT: Duration = Duration::from_secs(5);

const MIN_PASSPHRASE_CHARS: usize = 12;

#[derive(Debug, PartialEq, Eq)]
pub enum PathError {
    /// A link or an unexpected kind of file is in the way.
    Unsafe,
    Storage,
}

impl From<io::Error> for PathError {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

pub fn is_long_enough(passphrase: &SecretString) -> bool {
    passphrase.expose_secret().chars().count() >= MIN_PASSPHRASE_CHARS
}

pub fn encrypt_with_passphrase(
    passphrase: SecretString,
    plaintext: &[u8],
) -> Result<Vec<u8>, EncryptError> {
    let mut recipient = scrypt::Recipient::new(passphrase);
    recipient.set_work_factor(WORK_FACTOR);
    age::encrypt(&recipient, plaintext)
}

#[derive(Debug, PartialEq, Eq)]
pub enum UnlockError {
    /// The passphrase is wrong or the key section of the file was changed.
    /// The two cases are indistinguishable.
    CannotUnlock,
    Unreadable,
}

/// Refuses a file that asks for more scrypt work than this app ever uses.
pub fn decrypt_with_passphrase(
    passphrase: SecretString,
    ciphertext: &[u8],
) -> Result<Vec<u8>, UnlockError> {
    let mut identity = scrypt::Identity::new(passphrase);
    identity.set_max_work_factor(WORK_FACTOR);
    age::decrypt(&identity, ciphertext).map_err(|error| match error {
        DecryptError::DecryptionFailed
        | DecryptError::KeyDecryptionFailed
        | DecryptError::NoMatchingKeys => UnlockError::CannotUnlock,
        _ => UnlockError::Unreadable,
    })
}

/// Reads the contents of an unlocked key file.
pub fn parse_identity(bytes: Vec<u8>) -> Option<pq::Identity> {
    // Wiped when dropped, unlike a plain string.
    let key = SecretString::from(String::from_utf8(bytes).ok()?);
    key.expose_secret()
        .lines()
        .find(|line| !line.starts_with('#'))?
        .parse()
        .ok()
}

/// `Ok(None)` means the file is larger than `limit`.
pub fn read_limited(file: &File, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

/// `Ok(false)` means nothing is there. The check does not follow links, so a
/// link is neither a folder nor a file.
pub fn entry_is(path: &Path, expected: fn(&fs::Metadata) -> bool) -> Result<bool, PathError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if expected(&metadata) => Ok(true),
        Ok(_) => Err(PathError::Unsafe),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(PathError::Storage),
    }
}

/// Walks down from `home` and refuses links on the way.
pub fn find_folder(home: &Path, folders: &[&str]) -> Result<Option<PathBuf>, PathError> {
    let mut path = home.to_path_buf();
    for folder in folders {
        path.push(folder);
        if !entry_is(&path, fs::Metadata::is_dir)? {
            return Ok(None);
        }
    }
    Ok(Some(path))
}

/// Keeps other copies of the app from creating or resetting the library key,
/// creating a visit, or deleting a locked one at the same time. The operating
/// system releases it if the app crashes. The empty file stays.
pub struct ChangeLock(#[allow(dead_code)] File);

impl ChangeLock {
    /// `None` if another copy of the app does not release it in time.
    pub fn acquire(home: &Path) -> Result<Option<Self>, PathError> {
        let path = create_folders(home, &VISITS[..1])?.join(CHANGE_LOCK_FILE);
        entry_is(&path, fs::Metadata::is_file)?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let file = options.open(path)?;
        let start = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Some(Self(file))),
                Err(fs::TryLockError::WouldBlock) if start.elapsed() < CHANGE_LOCK_WAIT => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(fs::TryLockError::WouldBlock) => return Ok(None),
                Err(fs::TryLockError::Error(_)) => return Err(PathError::Storage),
            }
        }
    }
}

/// Creates the missing folders on the way down from `home`.
pub fn create_folders(home: &Path, folders: &[&str]) -> Result<PathBuf, PathError> {
    let mut path = home.to_path_buf();
    for folder in folders {
        path.push(folder);
        if !entry_is(&path, fs::Metadata::is_dir)? {
            match create_folder(&path) {
                // Another copy of the app was faster.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    entry_is(&path, fs::Metadata::is_dir)?;
                }
                created => created?,
            }
        }
    }
    Ok(path)
}

/// Fails if anything is already at `path`.
pub fn create_folder(path: &Path) -> io::Result<()> {
    let builder = &mut DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(builder, 0o700);
    builder.create(path)
}

/// Writes a new file and waits until it is on disk. Neither replaces an
/// existing file nor follows a link.
pub fn write_new(path: &Path, ciphertext: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;

    let written = write_and_sync(&mut file, ciphertext);
    drop(file);
    if written.is_err() {
        // Best effort. A leftover fragment is ciphertext that the user can delete.
        let _ = fs::remove_file(path);
    }
    written
}

fn write_and_sync(file: &mut File, ciphertext: &[u8]) -> io::Result<()> {
    #[cfg(test)]
    faults::check_write(file, ciphertext)?;
    file.write_all(ciphertext)?;
    #[cfg(test)]
    faults::check(faults::Stage::FileSync)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_file_that_demands_more_scrypt_work() {
        let secret = || SecretString::from("pretend hiccup diary");
        let original = encrypt_with_passphrase(secret(), b"synthetic").unwrap();
        let opened = decrypt_with_passphrase(secret(), &original);
        assert_eq!(opened, Ok(b"synthetic".to_vec()));
        let work = original.windows(4).position(|w| w == b" 18\n").unwrap();
        let mut costly = original;
        costly[work + 2] = b'9';
        let refused = decrypt_with_passphrase(secret(), &costly);
        assert_eq!(refused, Err(UnlockError::Unreadable));
    }
}
