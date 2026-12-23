//! One encrypted copy of the bundled synthetic visit, at a fixed place in the
//! home folder. This is a Phase 0 trial, not the format for real visits. It
//! stores no consent record because nobody recorded anything.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use age::{scrypt, secrecy::ExposeSecret, secrecy::SecretString, DecryptError};
use serde::{Deserialize, Serialize};

const SAMPLE_JSON: &str = include_str!("../../fixtures/synthetic-visit.json");

const FORMAT: &str = "synthetic-sample";
const VERSION: u32 = 1;
const PROFILE_ID: &str = "5b0c6c0e-6f0d-4a53-9b43-0d6f3c1f7a21";
const VISIT_ID: &str = "c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310";

/// Folders from the home folder down to the visit. Desktop and Documents are
/// avoided because iCloud Drive and OneDrive often sync them.
const FOLDERS: [&str; 3] = ["Patient Side Scribe", "visits", VISIT_ID];
const FILE_NAME: &str = "visit.age";

const MIN_PASSPHRASE_CHARS: usize = 12;
/// scrypt with N = 2^18, which needs 256 MiB. Fixed so that a file with an
/// inflated cost is refused.
const WORK_FACTOR: u8 = 18;
const MAX_FILE_BYTES: u64 = 64 * 1024;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CopyError {
    PassphraseTooShort,
    AlreadySaved,
    NotSaved,
    /// The passphrase is wrong or the key section of the file was changed.
    /// The two cases are indistinguishable.
    CannotUnlock,
    Unreadable,
    /// A link or an unexpected kind of file sits where the copy belongs.
    UnsafeLocation,
    Storage,
}

impl From<io::Error> for CopyError {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SampleVisit {
    title: Localized,
    clinician_name: Localized,
    date: String,
    duration_seconds: u32,
    segments: Vec<Segment>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Segment {
    start_seconds: u32,
    speaker: Speaker,
    text: Localized,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Speaker {
    Clinician,
    Patient,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Localized {
    en: String,
    es: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Payload {
    format: String,
    version: u32,
    profile_id: String,
    visit_id: String,
    visit: SampleVisit,
}

pub fn exists(home: &Path) -> Result<bool, CopyError> {
    Ok(find(home)?.is_some())
}

pub fn save(home: &Path, passphrase: SecretString) -> Result<(), CopyError> {
    if passphrase.expose_secret().chars().count() < MIN_PASSPHRASE_CHARS {
        return Err(CopyError::PassphraseTooShort);
    }
    if exists(home)? {
        return Err(CopyError::AlreadySaved);
    }
    let visit = serde_json::from_str(SAMPLE_JSON).map_err(|_| CopyError::Unreadable)?;
    let ciphertext = encrypt(visit, passphrase)?;
    let path = create_folders(home)?.join(FILE_NAME);

    let mut options = OpenOptions::new();
    // create_new neither replaces an existing file nor follows a link.
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => CopyError::AlreadySaved,
        _ => CopyError::Storage,
    })?;

    let written = file.write_all(&ciphertext).and_then(|()| file.sync_all());
    drop(file);
    if written.is_err() {
        // Best effort. A leftover fragment is ciphertext that the user can delete.
        let _ = fs::remove_file(&path);
    }
    Ok(written?)
}

pub fn reopen(home: &Path, passphrase: SecretString) -> Result<SampleVisit, CopyError> {
    let path = find(home)?.ok_or(CopyError::NotSaved)?;
    let mut ciphertext = Vec::new();
    File::open(path)?
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut ciphertext)?;
    if ciphertext.len() as u64 > MAX_FILE_BYTES {
        return Err(CopyError::Unreadable);
    }
    decrypt(&ciphertext, passphrase)
}

/// Removes the copy and its own folder. Leaves the shared parent folders and
/// anything else the user put beside the copy.
pub fn delete(home: &Path) -> Result<(), CopyError> {
    let path = find(home)?.ok_or(CopyError::NotSaved)?;
    fs::remove_file(&path)?;
    if let Some(folder) = path.parent() {
        // Fails when the folder holds other files, which must stay.
        let _ = fs::remove_dir(folder);
    }
    Ok(())
}

fn encrypt(visit: SampleVisit, passphrase: SecretString) -> Result<Vec<u8>, CopyError> {
    let payload = Payload {
        format: FORMAT.into(),
        version: VERSION,
        profile_id: PROFILE_ID.into(),
        visit_id: VISIT_ID.into(),
        visit,
    };
    let plaintext = serde_json::to_vec(&payload).map_err(|_| CopyError::Storage)?;
    let mut recipient = scrypt::Recipient::new(passphrase);
    recipient.set_work_factor(WORK_FACTOR);
    age::encrypt(&recipient, &plaintext).map_err(|_| CopyError::Storage)
}

fn decrypt(ciphertext: &[u8], passphrase: SecretString) -> Result<SampleVisit, CopyError> {
    let mut identity = scrypt::Identity::new(passphrase);
    identity.set_max_work_factor(WORK_FACTOR);
    let plaintext = age::decrypt(&identity, ciphertext).map_err(|error| match error {
        DecryptError::DecryptionFailed
        | DecryptError::KeyDecryptionFailed
        | DecryptError::NoMatchingKeys => CopyError::CannotUnlock,
        _ => CopyError::Unreadable,
    })?;
    let payload: Payload = serde_json::from_slice(&plaintext).map_err(|_| CopyError::Unreadable)?;
    let expected = (FORMAT, VERSION, PROFILE_ID, VISIT_ID);
    let found = (
        payload.format.as_str(),
        payload.version,
        payload.profile_id.as_str(),
        payload.visit_id.as_str(),
    );
    // Only the bundled fixture may appear under the synthetic sample label.
    let bundled: SampleVisit =
        serde_json::from_str(SAMPLE_JSON).map_err(|_| CopyError::Unreadable)?;
    if found != expected || payload.visit != bundled {
        return Err(CopyError::Unreadable);
    }
    Ok(payload.visit)
}

/// Finds the saved copy. Refuses links and other unexpected entries on the way.
fn find(home: &Path) -> Result<Option<PathBuf>, CopyError> {
    let mut path = home.to_path_buf();
    for folder in FOLDERS {
        path.push(folder);
        if !entry_is(&path, fs::Metadata::is_dir)? {
            return Ok(None);
        }
    }
    path.push(FILE_NAME);
    Ok(entry_is(&path, fs::Metadata::is_file)?.then_some(path))
}

/// `Ok(false)` means nothing is there. The check does not follow links, so a
/// link is neither a folder nor a file.
fn entry_is(path: &Path, expected: fn(&fs::Metadata) -> bool) -> Result<bool, CopyError> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if expected(&metadata) => Ok(true),
        Ok(_) => Err(CopyError::UnsafeLocation),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err(CopyError::Storage),
    }
}

fn create_folders(home: &Path) -> Result<PathBuf, CopyError> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);

    let mut path = home.to_path_buf();
    for folder in FOLDERS {
        path.push(folder);
        if !entry_is(&path, fs::Metadata::is_dir)? {
            builder.create(&path)?;
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::{tempdir, TempDir};

    const PASSPHRASE: &str = "pretend hiccup diary";

    fn copy_path(home: &Path) -> PathBuf {
        home.join("Patient Side Scribe/visits")
            .join(VISIT_ID)
            .join("visit.age")
    }

    fn saved_home() -> TempDir {
        let home = tempdir().unwrap();
        save(home.path(), PASSPHRASE.into()).unwrap();
        home
    }

    fn write_copy(home: &Path, bytes: &[u8]) {
        fs::create_dir_all(copy_path(home).parent().unwrap()).unwrap();
        fs::write(copy_path(home), bytes).unwrap();
    }

    fn sample() -> SampleVisit {
        serde_json::from_str(SAMPLE_JSON).unwrap()
    }

    /// Every file and folder under `root`, with file contents.
    fn walk(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                found.extend(walk(&path));
                found.push((path, Vec::new()));
            } else {
                let bytes = fs::read(&path).unwrap();
                found.push((path, bytes));
            }
        }
        found
    }

    #[test]
    fn saves_reopens_and_deletes_the_bundled_visit() {
        let home = tempdir().unwrap();
        assert_eq!(exists(home.path()), Ok(false));

        save(home.path(), PASSPHRASE.into()).unwrap();
        assert_eq!(exists(home.path()), Ok(true));

        let visit = reopen(home.path(), PASSPHRASE.into()).unwrap();
        let bundled: serde_json::Value = serde_json::from_str(SAMPLE_JSON).unwrap();
        assert_eq!(serde_json::to_value(visit).unwrap(), bundled);

        delete(home.path()).unwrap();
        assert_eq!(exists(home.path()), Ok(false));
        assert!(!copy_path(home.path()).parent().unwrap().exists());
    }

    #[test]
    fn writes_only_ciphertext_to_disk() {
        let home = saved_home();
        let entries = walk(home.path());
        let files: Vec<_> = entries.iter().filter(|(path, _)| path.is_file()).collect();
        assert_eq!(files.len(), 1);
        let bytes = &files[0].1;
        assert!(bytes.starts_with(b"age-encryption.org/v1\n-> scrypt "));

        for secret in [
            PASSPHRASE,
            "Examplamine",
            "Ejemplamina",
            "Placeholder",
            "2030-01-15",
            PROFILE_ID,
            FORMAT,
        ] {
            let leaked = bytes
                .windows(secret.len())
                .any(|window| window == secret.as_bytes());
            assert!(!leaked, "{secret} is readable on disk");
        }
    }

    #[test]
    fn never_overwrites_an_existing_copy() {
        let home = tempdir().unwrap();
        write_copy(home.path(), b"keep me");
        assert_eq!(
            save(home.path(), PASSPHRASE.into()),
            Err(CopyError::AlreadySaved)
        );
        assert_eq!(fs::read(copy_path(home.path())).unwrap(), b"keep me");
    }

    #[test]
    fn refuses_a_short_passphrase_without_writing() {
        let home = tempdir().unwrap();
        assert_eq!(
            save(home.path(), "eleven char".into()),
            Err(CopyError::PassphraseTooShort)
        );
        assert!(walk(home.path()).is_empty());
    }

    #[test]
    fn a_wrong_passphrase_does_not_open_or_change_the_copy() {
        let home = saved_home();
        let before = fs::read(copy_path(home.path())).unwrap();
        assert_eq!(
            reopen(home.path(), "pretend hiccup diarY".into()),
            Err(CopyError::CannotUnlock)
        );
        assert_eq!(fs::read(copy_path(home.path())).unwrap(), before);
    }

    #[test]
    fn refuses_changed_truncated_and_oversized_files() {
        let home = saved_home();
        let original = fs::read(copy_path(home.path())).unwrap();
        let reopen_bytes = |bytes: &[u8]| {
            fs::write(copy_path(home.path()), bytes).unwrap();
            reopen(home.path(), PASSPHRASE.into())
        };

        let mut changed_body = original.clone();
        *changed_body.last_mut().unwrap() ^= 1;
        assert_eq!(reopen_bytes(&changed_body), Err(CopyError::Unreadable));

        let mac = original.windows(4).position(|w| w == b"--- ").unwrap() + 4;
        let mut changed_header = original.clone();
        changed_header[mac] = if original[mac] == b'A' { b'B' } else { b'A' };
        assert_eq!(reopen_bytes(&changed_header), Err(CopyError::Unreadable));

        let truncated = &original[..original.len() - 1];
        assert_eq!(reopen_bytes(truncated), Err(CopyError::Unreadable));
        assert_eq!(reopen_bytes(b""), Err(CopyError::Unreadable));

        let mut oversized = original.clone();
        oversized.resize(MAX_FILE_BYTES as usize + 1, 0);
        assert_eq!(reopen_bytes(&oversized), Err(CopyError::Unreadable));

        assert_eq!(reopen_bytes(&original), Ok(sample()));
    }

    #[test]
    fn refuses_a_file_that_demands_more_scrypt_work() {
        let home = saved_home();
        let original = fs::read(copy_path(home.path())).unwrap();
        let header_end = original.windows(4).position(|w| w == b" 18\n").unwrap();
        let mut costly = original.clone();
        costly[header_end + 2] = b'9';
        fs::write(copy_path(home.path()), costly).unwrap();
        assert_eq!(
            reopen(home.path(), PASSPHRASE.into()),
            Err(CopyError::Unreadable)
        );
    }

    #[test]
    fn refuses_a_payload_for_another_version_or_visit() {
        let mut different_visit = sample();
        different_visit.title.en = "Another visit".into();
        for (field, value) in [
            ("visit", serde_json::to_value(different_visit).unwrap()),
            ("format", "real-visit".into()),
            ("version", 2.into()),
            ("profileId", VISIT_ID.into()),
            ("visitId", PROFILE_ID.into()),
        ] {
            let mut payload = serde_json::json!({
                "format": FORMAT,
                "version": VERSION,
                "profileId": PROFILE_ID,
                "visitId": VISIT_ID,
                "visit": sample(),
            });
            payload[field] = value;
            let mut recipient = scrypt::Recipient::new(PASSPHRASE.into());
            recipient.set_work_factor(1);
            let bytes = age::encrypt(&recipient, payload.to_string().as_bytes()).unwrap();
            assert_eq!(
                decrypt(&bytes, PASSPHRASE.into()),
                Err(CopyError::Unreadable),
                "{field}"
            );
        }
    }

    #[test]
    fn delete_leaves_unrelated_files_alone() {
        let home = saved_home();
        let folder = copy_path(home.path()).parent().unwrap().to_path_buf();
        let unrelated = [
            home.path().join("notes.txt"),
            home.path().join("Patient Side Scribe/notes.txt"),
            folder.join("notes.txt"),
        ];
        for path in &unrelated {
            fs::write(path, "mine").unwrap();
        }

        delete(home.path()).unwrap();
        assert!(!copy_path(home.path()).exists());
        for path in &unrelated {
            assert_eq!(fs::read(path).unwrap(), b"mine");
        }
        assert_eq!(delete(home.path()), Err(CopyError::NotSaved));
    }

    #[test]
    fn reports_a_missing_copy() {
        let home = tempdir().unwrap();
        assert_eq!(
            reopen(home.path(), PASSPHRASE.into()),
            Err(CopyError::NotSaved)
        );
        assert_eq!(delete(home.path()), Err(CopyError::NotSaved));
    }

    #[test]
    fn refuses_a_folder_where_the_file_belongs() {
        let home = tempdir().unwrap();
        fs::create_dir_all(copy_path(home.path())).unwrap();
        assert_eq!(delete(home.path()), Err(CopyError::UnsafeLocation));
        assert!(copy_path(home.path()).exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_at_every_level_and_leaves_their_targets_alone() {
        use std::os::unix::fs::symlink;

        let levels = [
            "Patient Side Scribe".to_string(),
            "Patient Side Scribe/visits".to_string(),
            format!("Patient Side Scribe/visits/{VISIT_ID}"),
            format!("Patient Side Scribe/visits/{VISIT_ID}/visit.age"),
        ];
        for level in levels {
            let home = saved_home();
            let elsewhere = tempdir().unwrap();
            let link = home.path().join(&level);
            let target = elsewhere.path().join("target");
            fs::rename(&link, &target).unwrap();
            symlink(&target, &link).unwrap();
            let before = walk(elsewhere.path());

            let refused = Err(CopyError::UnsafeLocation);
            assert_eq!(exists(home.path()).map(drop), refused, "{level}");
            assert_eq!(save(home.path(), PASSPHRASE.into()), refused, "{level}");
            assert_eq!(
                reopen(home.path(), PASSPHRASE.into()).map(drop),
                refused,
                "{level}"
            );
            assert_eq!(delete(home.path()), refused, "{level}");
            assert_eq!(walk(elsewhere.path()), before, "{level}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn only_the_owner_can_read_the_copy() {
        use std::os::unix::fs::PermissionsExt;

        let home = saved_home();
        let file = copy_path(home.path());
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&file), 0o600);
        assert_eq!(mode(file.parent().unwrap()), 0o700);
    }
}
