//! Rules shared by everything the app keeps in the home folder: where it goes,
//! how a passphrase protects it, and how it is written without following links
//! or replacing files.

use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use age::{
    scrypt,
    secrecy::{ExposeSecret, SecretString},
    EncryptError,
};

/// Folders from the home folder down to the visits. Desktop and Documents are
/// avoided because iCloud Drive and OneDrive often sync them.
pub const VISITS: [&str; 2] = ["Patient Side Scribe", "visits"];

/// scrypt with N = 2^18, which needs 256 MiB. Fixed so that a file with an
/// inflated cost is refused.
pub const WORK_FACTOR: u8 = 18;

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

/// Creates the missing folders on the way down from `home`.
pub fn create_folders(home: &Path, folders: &[&str]) -> Result<PathBuf, PathError> {
    let mut path = home.to_path_buf();
    for folder in folders {
        path.push(folder);
        if !entry_is(&path, fs::Metadata::is_dir)? {
            create_folder(&path)?;
        }
    }
    Ok(path)
}

/// Fails if anything is already at `path`.
pub fn create_folder(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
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

    let written = file.write_all(ciphertext).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        // Best effort. A leftover fragment is ciphertext that the user can delete.
        let _ = fs::remove_file(path);
    }
    written
}
