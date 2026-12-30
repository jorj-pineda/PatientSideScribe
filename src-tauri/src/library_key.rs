//! The library's one key. Its public half locks every new visit, so recording
//! needs no secret. Its private half is on disk only in two locked copies.
//!
//! The files are beside `visits`:
//!
//! - `library-<id>.txt` holds the public key.
//! - `library-<id>-passphrase.age` holds the private key, locked with the
//!   passphrase.
//! - `library-<id>-recovery.age` holds the private key, locked with the
//!   recovery code.
//!
//! The ID comes from the public key, so files from two libraries never pass for
//! one set. The recovery copy is written first and never replaced. With it, the
//! recovery code can finish a setup or a passphrase reset that was interrupted.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use age::{
    pq,
    secrecy::{ExposeSecret, SecretString},
    Decryptor,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

#[cfg(test)]
use crate::faults;
use crate::{
    private_files::{
        create_folders, decrypt_with_passphrase, encrypt_with_passphrase, entry_is, find_folder,
        is_long_enough, parse_identity, read_limited, ChangeLock, PathError, UnlockError, VISITS,
    },
    recovery_code::RecoveryCode,
    saved_visits::{self, Held, LibraryError},
    visit_folder::{publish_checked, sync_folder, Existing, PARTIAL_SUFFIX},
};

const PREFIX: &str = "library-";
const ID_CHARS: usize = 16;
const PUBLIC_NOTE: &str = "# Patient Side Scribe library public key";
const PRIVATE_NOTE: &str = "# Patient Side Scribe library key";
const MAX_FILE_BYTES: u64 = 16 * 1024;
/// Every locked copy has this size, so one that was cut short is noticed.
const LOCKED_COPY_BYTES: usize = 294;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyError {
    /// The library stays closed while the app records.
    Recording,
    /// Another passphrase or code is still being checked.
    Busy,
    /// Something locked the library before the check was done.
    Locked,
    PassphraseTooShort,
    /// The code typed back is not the one that was shown.
    WrongCode,
    /// The setup was abandoned, so its code is gone.
    NoSetup,
    NotSetUp,
    AlreadySetUp,
    /// There are visits that need key files that are not here, or visits in a
    /// format this version does not know.
    VisitsNeedKey,
    CannotUnlock,
    Unreadable,
    Incomplete,
    /// The files do not belong together, or one was changed.
    Mismatched,
    /// Another copy of the app is using the library.
    InUse,
    UnsafeLocation,
    /// Everything was written, but the system did not confirm it.
    NotConfirmed,
    Storage,
}

impl From<io::Error> for KeyError {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

impl From<PathError> for KeyError {
    fn from(error: PathError) -> Self {
        match error {
            PathError::Unsafe => Self::UnsafeLocation,
            PathError::Storage => Self::Storage,
        }
    }
}

impl From<UnlockError> for KeyError {
    fn from(error: UnlockError) -> Self {
        match error {
            UnlockError::CannotUnlock => Self::CannotUnlock,
            UnlockError::Unreadable => Self::Unreadable,
        }
    }
}

impl From<LibraryError> for KeyError {
    fn from(error: LibraryError) -> Self {
        match error {
            LibraryError::InUse => Self::InUse,
            LibraryError::UnsafeLocation => Self::UnsafeLocation,
            _ => Self::Storage,
        }
    }
}

/// What the key files allow, judged without any secret.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyState {
    /// Nothing depends on a library key yet, so one can be created.
    None,
    VisitsNeedKey,
    Ready,
    /// The recovery code can replace what is missing.
    Repairable,
    /// Only the recovery copy is missing. Saved visits still open, but a new
    /// one could be lost for good with the passphrase.
    ReadOnly,
    Incomplete,
    Mismatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Public,
    PassphraseCopy,
    RecoveryCopy,
}

impl Part {
    const ALL: [Self; 3] = [Self::RecoveryCopy, Self::PassphraseCopy, Self::Public];

    fn suffix(self) -> &'static str {
        match self {
            Self::Public => ".txt",
            Self::PassphraseCopy => "-passphrase.age",
            Self::RecoveryCopy => "-recovery.age",
        }
    }

    fn file(self, id: &str) -> String {
        format!("{PREFIX}{id}{}", self.suffix())
    }

    /// The part and library ID that a file name stands for.
    fn parse(name: &str) -> Option<(Self, &str)> {
        let (id, suffix) = name.strip_prefix(PREFIX)?.split_at_checked(ID_CHARS)?;
        let part = Self::ALL.into_iter().find(|part| part.suffix() == suffix)?;
        let valid = id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        valid.then_some((part, id))
    }
}

/// The key files of one library. Some can be missing.
struct KeyFiles {
    folder: PathBuf,
    id: String,
    public: Option<pq::Recipient>,
    /// Only copies that could be complete. Whether they open is unknown.
    passphrase_copy: Option<Vec<u8>>,
    recovery_copy: Option<Vec<u8>>,
}

impl KeyFiles {
    fn find(home: &Path) -> Result<Option<Self>, KeyError> {
        let Some(folder) = find_folder(home, &VISITS[..1])? else {
            return Ok(None);
        };
        let mut ids = Vec::new();
        let mut has_others = false;
        for entry in fs::read_dir(&folder)? {
            let name = entry?.file_name();
            let Some(name) = name.to_str().filter(|name| name.starts_with(PREFIX)) else {
                continue;
            };
            match Part::parse(name) {
                Some((_, id)) => ids.push(id.to_string()),
                // Never finished, so nothing depends on it.
                None if name.ends_with(PARTIAL_SUFFIX) => {}
                None => has_others = true,
            }
        }
        ids.sort_unstable();
        ids.dedup();
        let id = match ids.len() {
            0 if has_others => return Err(KeyError::Incomplete),
            0 => return Ok(None),
            1 => ids.remove(0),
            _ => return Err(KeyError::Mismatched),
        };

        let read = |part: Part| read_file(&folder.join(part.file(&id)));
        let public = read(Part::Public)?
            .map(|bytes| parse_public(&bytes).filter(|key| library_id(key) == id))
            .map(|key| key.ok_or(KeyError::Mismatched))
            .transpose()?;
        let locked_copy = |part| read(part).map(|file| file.filter(|copy| is_locked_copy(copy)));
        Ok(Some(Self {
            public,
            passphrase_copy: locked_copy(Part::PassphraseCopy)?,
            recovery_copy: locked_copy(Part::RecoveryCopy)?,
            folder,
            id,
        }))
    }

    fn state(&self) -> KeyState {
        match (&self.public, &self.passphrase_copy, &self.recovery_copy) {
            (Some(_), Some(_), Some(_)) => KeyState::Ready,
            (_, _, Some(_)) => KeyState::Repairable,
            (Some(_), Some(_), None) => KeyState::ReadOnly,
            _ => KeyState::Incomplete,
        }
    }

    /// Unlocks one copy and checks that it belongs with the public key.
    fn open(&self, copy: &[u8], secret: SecretString) -> Result<pq::Identity, KeyError> {
        let key = decrypt_with_passphrase(secret, copy)?;
        let identity = parse_identity(key).ok_or(KeyError::Unreadable)?;
        let public = identity.to_public();
        let matches = self.public.as_ref().is_none_or(|found| *found == public);
        if !matches || library_id(&public) != self.id {
            return Err(KeyError::Mismatched);
        }
        Ok(identity)
    }

    /// The caller holds the change lock. An error other than `NotConfirmed`
    /// means that the file with the final name did not change.
    fn publish(&self, part: Part, bytes: &[u8], existing: Existing) -> Result<(), KeyError> {
        #[cfg(test)]
        faults::saving_part(1 + Part::ALL.iter().position(|p| *p == part).unwrap_or(0) as u32);
        let name = part.file(&self.id);
        // Left by a crash. Nobody else writes here while the lock is held.
        remove_file_if_present(&self.folder.join(format!("{name}{PARTIAL_SUFFIX}")))?;
        publish_checked(&self.folder, &name, bytes, existing, |partial| {
            (fs::read(partial)? == bytes)
                .then_some(())
                .ok_or(PathError::Storage)
        })?;
        sync_folder(&self.folder).map_err(|_| KeyError::NotConfirmed)
    }
}

fn read_file(path: &Path) -> Result<Option<Vec<u8>>, KeyError> {
    if !entry_is(path, fs::Metadata::is_file)? {
        return Ok(None);
    }
    // An oversized file is no more use than an empty one.
    let bytes = read_limited(&File::open(path)?, MAX_FILE_BYTES)?;
    Ok(Some(bytes.unwrap_or_default()))
}

fn remove_file_if_present(path: &Path) -> Result<(), KeyError> {
    if entry_is(path, fs::Metadata::is_file)? {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn library_id(public: &pq::Recipient) -> String {
    let digest = Sha256::digest(public.to_string());
    let hex = digest.iter().map(|byte| format!("{byte:02x}"));
    hex.take(ID_CHARS / 2).collect()
}

fn parse_public(bytes: &[u8]) -> Option<pq::Recipient> {
    let text = str::from_utf8(bytes).ok()?;
    text.lines()
        .find(|line| !line.starts_with('#'))?
        .parse()
        .ok()
}

fn is_locked_copy(bytes: &[u8]) -> bool {
    bytes.len() == LOCKED_COPY_BYTES && Decryptor::new(bytes).is_ok_and(|file| file.is_scrypt())
}

/// Locks the private key and proves that the result opens again.
fn lock_identity(identity: &pq::Identity, secret: &SecretString) -> Result<Vec<u8>, KeyError> {
    let key = SecretString::from(format!(
        "{PRIVATE_NOTE}\n{}\n",
        identity.to_string().expose_secret()
    ));
    let copy = encrypt_with_passphrase(secret.clone(), key.expose_secret().as_bytes())
        .map_err(|_| KeyError::Storage)?;
    let reopened = parse_identity(decrypt_with_passphrase(secret.clone(), &copy)?);
    let opens = reopened.is_some_and(|reopened| reopened.to_public() == identity.to_public());
    (opens && is_locked_copy(&copy))
        .then_some(copy)
        .ok_or(KeyError::Storage)
}

fn change_lock(home: &Path) -> Result<ChangeLock, KeyError> {
    ChangeLock::acquire(home)?.ok_or(KeyError::InUse)
}

/// `held` lists visits that this app has open, as in `saved_visits::list`.
pub fn state(home: &Path, held: &Held) -> Result<KeyState, KeyError> {
    match KeyFiles::find(home) {
        Ok(Some(files)) => Ok(files.state()),
        Ok(None) if saved_visits::need_a_library(home, held)? => Ok(KeyState::VisitsNeedKey),
        Ok(None) => Ok(KeyState::None),
        Err(KeyError::Mismatched) => Ok(KeyState::Mismatched),
        Err(KeyError::Incomplete) => Ok(KeyState::Incomplete),
        Err(error) => Err(error),
    }
}

fn ensure_unused(home: &Path, held: &Held) -> Result<(), KeyError> {
    match state(home, held)? {
        KeyState::None => Ok(()),
        KeyState::VisitsNeedKey => Err(KeyError::VisitsNeedKey),
        _ => Err(KeyError::AlreadySetUp),
    }
}

/// The key that locks a new visit. Fails unless the whole set is there, because
/// a visit recorded without it could become impossible to open. A public key
/// that someone replaced along with the file names is not noticed until unlock.
pub fn recording_key(home: &Path) -> Result<pq::Recipient, KeyError> {
    let files = KeyFiles::find(home)?.ok_or(KeyError::NotSetUp)?;
    match files.state() {
        KeyState::Ready => files.public.ok_or(KeyError::Incomplete),
        _ => Err(KeyError::Incomplete),
    }
}

pub fn unlock(home: &Path, passphrase: SecretString) -> Result<pq::Identity, KeyError> {
    let files = KeyFiles::find(home)?.ok_or(KeyError::NotSetUp)?;
    match (&files.public, &files.passphrase_copy) {
        (Some(_), Some(copy)) => files.open(copy, passphrase),
        _ => Err(KeyError::Incomplete),
    }
}

/// A setup in progress. Nothing is on disk until the patient has typed the
/// recovery code back, so a library that exists has a code that was written down.
pub struct Setup {
    passphrase: SecretString,
    code: RecoveryCode,
}

impl Setup {
    pub fn begin(home: &Path, passphrase: SecretString, held: &Held) -> Result<Self, KeyError> {
        if !is_long_enough(&passphrase) {
            return Err(KeyError::PassphraseTooShort);
        }
        ensure_unused(home, held)?;
        let code = RecoveryCode::random().map_err(|_| KeyError::Storage)?;
        Ok(Self { passphrase, code })
    }

    pub fn code(&self) -> &RecoveryCode {
        &self.code
    }

    pub fn finish(&self, home: &Path, typed: &str, held: &Held) -> Result<(), KeyError> {
        if RecoveryCode::parse(typed).as_ref() != Some(&self.code) {
            return Err(KeyError::WrongCode);
        }
        let identity = pq::Identity::generate();
        NewLibrary::lock(&identity, &self.passphrase, &self.code)?.save(home, held)
    }
}

struct NewLibrary {
    public: pq::Recipient,
    passphrase_copy: Vec<u8>,
    recovery_copy: Vec<u8>,
}

impl NewLibrary {
    fn lock(
        identity: &pq::Identity,
        passphrase: &SecretString,
        code: &RecoveryCode,
    ) -> Result<Self, KeyError> {
        Ok(Self {
            public: identity.to_public(),
            passphrase_copy: lock_identity(identity, passphrase)?,
            recovery_copy: lock_identity(identity, code.secret())?,
        })
    }

    fn save(&self, home: &Path, held: &Held) -> Result<(), KeyError> {
        let folder = create_folders(home, &VISITS[..1])?;
        let _change = change_lock(home)?;
        ensure_unused(home, held)?;
        remove_unfinished(&folder)?;
        let files = KeyFiles {
            folder,
            id: library_id(&self.public),
            public: None,
            passphrase_copy: None,
            recovery_copy: None,
        };
        files.publish(Part::RecoveryCopy, &self.recovery_copy, Existing::Keep)?;
        // From here on the recovery code can finish the job.
        files
            .publish(Part::PassphraseCopy, &self.passphrase_copy, Existing::Keep)
            .and_then(|()| {
                let public = public_file(&self.public);
                files.publish(Part::Public, public.as_bytes(), Existing::Keep)
            })
            .map_err(|_| KeyError::NotConfirmed)
    }
}

fn public_file(public: &pq::Recipient) -> String {
    format!("{PUBLIC_NOTE}\n{public}\n")
}

/// Removes fragments of a setup that crashed before its first file was complete.
fn remove_unfinished(folder: &Path) -> Result<(), KeyError> {
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        let complete = name.to_str().and_then(|n| n.strip_suffix(PARTIAL_SUFFIX));
        if complete.and_then(Part::parse).is_some() {
            remove_file_if_present(&folder.join(&name))?;
        }
    }
    Ok(())
}

/// Replaces the copy locked with the passphrase and nothing else that exists.
/// Also puts back a missing passphrase copy or public key.
pub fn reset_passphrase(
    home: &Path,
    code: &RecoveryCode,
    passphrase: SecretString,
) -> Result<(), KeyError> {
    if !is_long_enough(&passphrase) {
        return Err(KeyError::PassphraseTooShort);
    }
    let files = KeyFiles::find(home)?.ok_or(KeyError::NotSetUp)?;
    let recovery_copy = files.recovery_copy.as_ref().ok_or(KeyError::Incomplete)?;
    let identity = files.open(recovery_copy, code.secret().clone())?;
    let new_copy = lock_identity(&identity, &passphrase)?;
    replace_passphrase_copy(home, &identity.to_public(), &new_copy)
}

fn replace_passphrase_copy(
    home: &Path,
    public: &pq::Recipient,
    new_copy: &[u8],
) -> Result<(), KeyError> {
    let _change = change_lock(home)?;
    // Read again, because another copy of the app or a restore may have changed
    // the files since the recovery copy was opened.
    let files = KeyFiles::find(home)?
        .filter(|files| files.id == library_id(public))
        .ok_or(KeyError::Mismatched)?;
    files.publish(Part::PassphraseCopy, new_copy, Existing::Replace)?;
    if files.public.is_none() {
        let public = public_file(public);
        files
            .publish(Part::Public, public.as_bytes(), Existing::Keep)
            .map_err(|_| KeyError::NotConfirmed)?;
    }
    Ok(())
}

/// Two libraries for tests. Making one takes seconds, so each is made once.
#[cfg(test)]
pub mod synthetic {
    use std::sync::LazyLock;

    use super::*;

    pub const PASSPHRASE: &str = "imaginary teapot parade";
    pub const CODE: &str = "0123-4567-89AB-CDEF-GHJK-MNPQ-RSTV";

    pub struct Synthetic {
        pub identity: pq::Identity,
        pub(super) files: NewLibrary,
    }

    impl Synthetic {
        fn make(identity: pq::Identity) -> Self {
            let files = NewLibrary::lock(&identity, &PASSPHRASE.into(), &code()).unwrap();
            Self { identity, files }
        }

        pub fn install(&self, home: &Path) {
            self.files.save(home, &[]).unwrap();
        }
    }

    /// The public test key from age's own tests. It is fixed, so that test
    /// processes can open each other's visits.
    const TEST_KEY: &str =
        "AGE-SECRET-KEY-PQ-1XX76JRALNLXDMEW0CRK45QMCCH4X06SE84UN3VPM33W6HWDX0H3SK3ZQFR";

    pub static LIBRARY: LazyLock<Synthetic> =
        LazyLock::new(|| Synthetic::make(TEST_KEY.parse().unwrap()));
    pub static OTHER_LIBRARY: LazyLock<Synthetic> =
        LazyLock::new(|| Synthetic::make(pq::Identity::generate()));

    pub fn code() -> RecoveryCode {
        RecoveryCode::parse(CODE).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        panic::{catch_unwind, AssertUnwindSafe},
        process::{Command, Stdio},
        sync::Barrier,
        thread,
        time::{Duration, Instant},
    };

    use tempfile::{tempdir, TempDir};

    use super::{synthetic::*, *};
    use crate::{
        consent::confirmed_receipt,
        faults::{Effect, Fault, Stage},
        recording::tests::wait_for_recording_child,
        saved_visits::{
            synthetic::{files, folder, id, save, save_with, ID, OTHER_ID},
            ClaimedVisit,
        },
        visit_folder::{VisitFolder, KEY_FILE},
    };

    const NEW_PASSPHRASE: &str = "invented walnut ferry";
    const STAGES: [Stage; 4] = [
        Stage::PartialWrite,
        Stage::FileSync,
        Stage::Rename,
        Stage::FolderSync,
    ];

    fn app_folder(home: &Path) -> PathBuf {
        home.join("Patient Side Scribe")
    }

    fn path(home: &Path, part: Part) -> PathBuf {
        app_folder(home).join(part.file(&library_id(&LIBRARY.files.public)))
    }

    fn installed() -> TempDir {
        let home = tempdir().unwrap();
        LIBRARY.install(home.path());
        home
    }

    /// The key files, without the empty lock file.
    fn key_files(home: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found: Vec<_> = fs::read_dir(app_folder(home))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file() && !path.ends_with("library.lock"))
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect();
        found.sort();
        found
    }

    fn state_of(home: &Path) -> KeyState {
        state(home, &[]).unwrap()
    }

    fn copy_folder(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_folder(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    #[test]
    fn setup_writes_nothing_until_the_code_is_typed_back() {
        let home = tempdir().unwrap();
        let home = home.path();
        let short = Setup::begin(home, "eleven char".into(), &[]);
        assert_eq!(short.err(), Some(KeyError::PassphraseTooShort));
        let setup = Setup::begin(home, PASSPHRASE.into(), &[]).unwrap();
        for wrong in ["", CODE] {
            assert_eq!(setup.finish(home, wrong, &[]), Err(KeyError::WrongCode));
        }
        assert!(!app_folder(home).exists());
        assert_eq!(recording_key(home).err(), Some(KeyError::NotSetUp));

        let code = setup.code().secret().expose_secret().to_string();
        let typed = code.to_lowercase().replace('-', " ");
        setup.finish(home, &typed, &[]).unwrap();
        assert_eq!(state_of(home), KeyState::Ready);

        let identity = unlock(home, PASSPHRASE.into()).unwrap();
        assert!(recording_key(home).unwrap() == identity.to_public());
        let files = KeyFiles::find(home).unwrap().unwrap();
        let recovery_copy = files.recovery_copy.as_ref().unwrap();
        let recovered = files.open(recovery_copy, code.clone().into()).unwrap();
        assert!(recovered.to_public() == identity.to_public());

        let found = key_files(home);
        assert_eq!(found.len(), 3);
        for (path, bytes) in &found {
            for secret in [PASSPHRASE, &code, &code[..9], "AGE-SECRET-KEY"] {
                let leaked = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
                assert!(!leaked, "{path:?}");
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(
                    fs::metadata(path).unwrap().permissions().mode() & 0o777,
                    0o600
                );
            }
        }

        // A second setup, even one that began earlier, cannot replace the first.
        let again = Setup::begin(home, PASSPHRASE.into(), &[]);
        assert_eq!(again.err(), Some(KeyError::AlreadySetUp));
        let late = OTHER_LIBRARY.files.save(home, &[]);
        assert_eq!(late, Err(KeyError::AlreadySetUp));
        assert_eq!(key_files(home), found);
    }

    #[test]
    fn a_wrong_secret_opens_nothing() {
        let home = installed();
        let before = key_files(home.path());
        let wrong = unlock(home.path(), "imaginary teapot paradE".into());
        assert_eq!(wrong.err(), Some(KeyError::CannotUnlock));
        // Each secret opens only its own copy.
        let wrong = unlock(home.path(), CODE.into());
        assert_eq!(wrong.err(), Some(KeyError::CannotUnlock));
        let wrong = RecoveryCode::parse("1123-4567-89AB-CDEF-GHJK-MNPQ-RSTV").unwrap();
        let reset = reset_passphrase(home.path(), &wrong, NEW_PASSPHRASE.into());
        assert_eq!(reset, Err(KeyError::CannotUnlock));
        let reset = reset_passphrase(home.path(), &code(), "eleven char".into());
        assert_eq!(reset, Err(KeyError::PassphraseTooShort));
        assert_eq!(key_files(home.path()), before);
    }

    #[test]
    fn refuses_to_record_with_a_partial_set() {
        for (part, expected) in [
            (Part::Public, KeyState::Repairable),
            (Part::PassphraseCopy, KeyState::Repairable),
            (Part::RecoveryCopy, KeyState::ReadOnly),
        ] {
            let home = installed();
            let home = home.path();
            let file = path(home, part);
            let original = fs::read(&file).unwrap();
            fs::remove_file(&file).unwrap();
            assert_eq!(state_of(home), expected, "{part:?}");
            assert_eq!(recording_key(home).err(), Some(KeyError::Incomplete));
            let setup = Setup::begin(home, PASSPHRASE.into(), &[]);
            assert_eq!(setup.err(), Some(KeyError::AlreadySetUp));

            // The public key could lose its line end without harm.
            for cut in [0, original.len() - 2] {
                fs::write(&file, &original[..cut]).unwrap();
                assert_ne!(state_of(home), KeyState::Ready, "{part:?} {cut}");
                assert!(recording_key(home).is_err(), "{part:?} {cut}");
            }
            fs::write(&file, &original).unwrap();
            assert!(recording_key(home).is_ok());
        }

        for only in Part::ALL {
            let home = installed();
            for part in Part::ALL.into_iter().filter(|part| *part != only) {
                fs::remove_file(path(home.path(), part)).unwrap();
            }
            let expected = match only {
                Part::RecoveryCopy => KeyState::Repairable,
                _ => KeyState::Incomplete,
            };
            assert_eq!(state_of(home.path()), expected, "{only:?}");
            assert!(recording_key(home.path()).is_err());
        }

        // A name that a sync service or a hand made copy could leave.
        let home = tempdir().unwrap();
        fs::create_dir(app_folder(home.path())).unwrap();
        fs::write(app_folder(home.path()).join("library-key copy.age"), "?").unwrap();
        assert_eq!(state_of(home.path()), KeyState::Incomplete);
    }

    #[test]
    fn refuses_files_from_two_libraries() {
        let other_home = tempdir().unwrap();
        OTHER_LIBRARY.install(other_home.path());
        for part in Part::ALL {
            // Restored beside the current files, under its own name.
            let home = installed();
            let home = home.path();
            let name = part.file(&library_id(&OTHER_LIBRARY.files.public));
            let other = app_folder(other_home.path()).join(&name);
            fs::copy(&other, app_folder(home).join(&name)).unwrap();
            assert_eq!(state_of(home), KeyState::Mismatched, "{part:?}");
            assert_eq!(recording_key(home).err(), Some(KeyError::Mismatched));
            let locked = unlock(home, PASSPHRASE.into());
            assert_eq!(locked.err(), Some(KeyError::Mismatched));
            let reset = reset_passphrase(home, &code(), NEW_PASSPHRASE.into());
            assert_eq!(reset, Err(KeyError::Mismatched));
        }

        // Another public key under this library's name.
        let home = installed();
        let name = Part::Public.file(&library_id(&OTHER_LIBRARY.files.public));
        fs::copy(
            app_folder(other_home.path()).join(name),
            path(home.path(), Part::Public),
        )
        .unwrap();
        assert_eq!(state_of(home.path()), KeyState::Mismatched);
        assert!(recording_key(home.path()).is_err());
    }

    /// The risk listed in the threat model. Someone who can change the folder
    /// can rename all three files to match their own public key.
    #[test]
    fn a_deliberate_swap_is_noticed_only_at_unlock() {
        let home = installed();
        let home = home.path();
        let theirs = library_id(&OTHER_LIBRARY.files.public);
        for part in Part::ALL {
            fs::rename(path(home, part), app_folder(home).join(part.file(&theirs))).unwrap();
        }
        let public = app_folder(home).join(Part::Public.file(&theirs));
        fs::write(&public, public_file(&OTHER_LIBRARY.files.public)).unwrap();

        assert_eq!(state_of(home), KeyState::Ready);
        assert!(recording_key(home).unwrap() == OTHER_LIBRARY.files.public);
        let locked = unlock(home, PASSPHRASE.into());
        assert_eq!(locked.err(), Some(KeyError::Mismatched));
        let before = key_files(home);
        let reset = reset_passphrase(home, &code(), NEW_PASSPHRASE.into());
        assert_eq!(reset, Err(KeyError::Mismatched));
        assert_eq!(key_files(home), before);
    }

    #[test]
    fn sets_up_beside_visits_with_their_own_passphrases_only() {
        let home = tempdir().unwrap();
        let home = home.path();
        save(home, ID);
        let visits = app_folder(home).join("visits");
        // The fictional visit that early builds could save.
        let sample = visits.join("c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310");
        fs::create_dir(&sample).unwrap();
        fs::write(sample.join("visit.age"), "fictional").unwrap();
        fs::write(visits.join("notes.txt"), "mine").unwrap();
        assert_eq!(state_of(home), KeyState::None);
        // Anything else in that folder still counts as a visit.
        fs::write(sample.join(KEY_FILE), "from the future").unwrap();
        assert_eq!(state_of(home), KeyState::VisitsNeedKey);
        fs::remove_file(sample.join(KEY_FILE)).unwrap();

        let other = visits.join(OTHER_ID);
        let spoil: [&dyn Fn(); 7] = [
            &|| drop(save_with(home, OTHER_ID, &LIBRARY.files.public)),
            &|| fs::create_dir(&other).unwrap(),
            &|| {
                fs::create_dir(&other).unwrap();
                fs::write(other.join(KEY_FILE), "from the future").unwrap();
            },
            &|| {
                fs::create_dir(&other).unwrap();
                fs::write(other.join(KEY_FILE), "age-encryption.org/v2\n").unwrap();
            },
            &|| fs::write(&other, "not a folder").unwrap(),
            &|| {
                save_with(home, OTHER_ID, &LIBRARY.files.public);
                fs::remove_file(other.join(KEY_FILE)).unwrap();
                fs::rename(&other, visits.join("my visit")).unwrap();
            },
            &|| {
                save_with(home, OTHER_ID, &LIBRARY.files.public);
                fs::rename(&other, visits.join("my visit")).unwrap();
            },
        ];
        for (index, spoil) in spoil.iter().enumerate() {
            spoil();
            assert_eq!(state_of(home), KeyState::VisitsNeedKey, "{index}");
            let setup = Setup::begin(home, PASSPHRASE.into(), &[]);
            assert_eq!(setup.err(), Some(KeyError::VisitsNeedKey), "{index}");
            // Also when the visit appears after the setup began.
            let late = LIBRARY.files.save(home, &[]);
            assert_eq!(late, Err(KeyError::VisitsNeedKey), "{index}");
            assert!(key_files(home).is_empty());
            for path in [&other, &visits.join("my visit")] {
                if path.is_dir() {
                    fs::remove_dir_all(path).unwrap();
                } else if path.exists() {
                    fs::remove_file(path).unwrap();
                }
            }
        }

        LIBRARY.files.save(home, &[]).unwrap();
        assert_eq!(state_of(home), KeyState::Ready);
        assert!(folder(home, ID).exists());
    }

    #[cfg(unix)]
    #[test]
    fn refuses_linked_key_files_and_folders() {
        use std::os::unix::fs::symlink;

        for part in Part::ALL {
            let home = installed();
            let elsewhere = tempdir().unwrap();
            let target = elsewhere.path().join("target");
            fs::rename(path(home.path(), part), &target).unwrap();
            symlink(&target, path(home.path(), part)).unwrap();
            let unsafe_location = Some(KeyError::UnsafeLocation);
            assert_eq!(state(home.path(), &[]).err(), unsafe_location);
            assert_eq!(recording_key(home.path()).err(), unsafe_location);
        }
        let home = tempdir().unwrap();
        let elsewhere = tempdir().unwrap();
        symlink(elsewhere.path(), app_folder(home.path())).unwrap();
        assert_eq!(
            LIBRARY.files.save(home.path(), &[]),
            Err(KeyError::UnsafeLocation)
        );
        assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    /// Runs `write` with one fault. Returns its result, or `None` after a crash.
    fn interrupt(
        part: u32,
        stage: Stage,
        effect: Effect,
        write: impl FnOnce() -> Result<(), KeyError>,
    ) -> Option<Result<(), KeyError>> {
        let fault = Fault::new(part, stage, effect);
        fault.install();
        let result = catch_unwind(AssertUnwindSafe(write)).ok();
        assert_eq!(fault.hits(), 1, "{part} {stage:?}");
        Fault::clear();
        assert_eq!(result.is_none(), matches!(effect, Effect::Panic));
        result
    }

    const FAILURES: [Effect; 2] = [Effect::FailOnce(io::ErrorKind::StorageFull), Effect::Panic];

    #[test]
    fn a_setup_interrupted_at_any_write_can_start_over_or_be_finished() {
        for (part, stage, effect) in (1..=3)
            .flat_map(|part| STAGES.map(|stage| (part, stage)))
            .flat_map(|(part, stage)| FAILURES.map(|effect| (part, stage, effect)))
        {
            let what = format!("{part} {stage:?} {effect:?}");
            let home = tempdir().unwrap();
            let home = home.path();
            let save = || LIBRARY.files.save(home, &[]);
            let result = interrupt(part, stage, effect, save);
            let state = state_of(home);
            // Complete files so far. A sync comes after the final name.
            let expected = match part - u32::from(stage != Stage::FolderSync) {
                0 => KeyState::None,
                3 => KeyState::Ready,
                _ => KeyState::Repairable,
            };
            assert_eq!(state, expected, "{what}");
            match state {
                KeyState::None => {
                    assert!(result.is_none_or(|r| r == Err(KeyError::Storage)), "{what}");
                    OTHER_LIBRARY.files.save(home, &[]).unwrap();
                    assert_eq!(key_files(home).len(), 3, "{what}");
                    continue;
                }
                KeyState::Repairable => {
                    assert!(recording_key(home).is_err(), "{what}");
                    let over = OTHER_LIBRARY.files.save(home, &[]);
                    assert_eq!(over, Err(KeyError::AlreadySetUp), "{what}");
                    let copy = &LIBRARY.files.passphrase_copy;
                    replace_passphrase_copy(home, &LIBRARY.files.public, copy).unwrap();
                }
                _ => {}
            }
            assert!(
                result.is_none_or(|r| r == Err(KeyError::NotConfirmed)),
                "{what}"
            );
            assert!(
                recording_key(home).unwrap() == LIBRARY.files.public,
                "{what}"
            );
        }
    }

    #[test]
    fn a_reset_interrupted_at_any_write_leaves_one_passphrase_that_works() {
        // Another valid copy of the same key, as a new passphrase would make.
        let new_copy = lock_identity(&LIBRARY.identity, &NEW_PASSPHRASE.into()).unwrap();
        let public = &LIBRARY.files.public;
        for (stage, effect) in STAGES
            .into_iter()
            .flat_map(|stage| FAILURES.map(|effect| (stage, effect)))
        {
            let what = format!("{stage:?} {effect:?}");
            let home = installed();
            let home = home.path();
            save_with(home, ID, public);
            let passphrase_copy = path(home, Part::PassphraseCopy);
            let mut expected = key_files(home);
            let replace = || replace_passphrase_copy(home, public, &new_copy);
            let result = interrupt(2, stage, effect, replace);

            let mut found = key_files(home);
            found.retain(|(path, _)| !path.to_string_lossy().ends_with(".partial"));
            if stage == Stage::FolderSync {
                let changed = expected
                    .iter_mut()
                    .find(|(path, _)| *path == passphrase_copy);
                changed.unwrap().1.clone_from(&new_copy);
                assert!(
                    result.is_none_or(|r| r == Err(KeyError::NotConfirmed)),
                    "{what}"
                );
            } else {
                assert!(result.is_none_or(|r| r == Err(KeyError::Storage)), "{what}");
            }
            // The old copy or the new one, whole. Nothing else changed.
            assert!(found == expected, "{what}");
            assert_eq!(state_of(home), KeyState::Ready, "{what}");
            replace().unwrap();
            assert_eq!(fs::read(&passphrase_copy).unwrap(), new_copy);
        }
    }

    /// Ends the whole process, with the real passphrase checks around it.
    #[test]
    fn a_reset_survives_the_death_of_the_app() {
        const CHILD: &str = "PATIENT_SIDE_SCRIBE_RESET_TEST_HOME";
        const TEST: &str = "library_key::tests::a_reset_survives_the_death_of_the_app";
        const EXIT_CODE: i32 = 87;
        if let Some(home) = env::var_os(CHILD) {
            let stage = match env::var("STAGE").unwrap().as_str() {
                "before" => Stage::Rename,
                _ => Stage::FolderSync,
            };
            Fault::new(2, stage, Effect::Exit(EXIT_CODE)).install();
            let _ = reset_passphrase(Path::new(&home), &code(), NEW_PASSPHRASE.into());
            panic!("the fault did not happen");
        }
        for (stage, works, fails) in [
            ("before", PASSPHRASE, NEW_PASSPHRASE),
            ("after", NEW_PASSPHRASE, PASSPHRASE),
        ] {
            let home = installed();
            let child = Command::new(env::current_exe().unwrap())
                .args(["--exact", TEST])
                .env(CHILD, home.path())
                .env("STAGE", stage)
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            assert_eq!(wait_for_recording_child(child).code(), Some(EXIT_CODE));
            assert!(unlock(home.path(), works.into()).is_ok(), "{stage}");
            let locked = unlock(home.path(), fails.into());
            assert_eq!(locked.err(), Some(KeyError::CannotUnlock), "{stage}");
        }
    }

    #[test]
    fn recovers_a_restored_copy_after_the_passphrase_is_forgotten() {
        let home = installed();
        let visit = save_with(home.path(), ID, &LIBRARY.files.public);
        let restored = tempdir().unwrap();
        copy_folder(&app_folder(home.path()), &app_folder(restored.path()));
        // The part of the restore that can be made again.
        fs::remove_file(path(restored.path(), Part::Public)).unwrap();
        let recovery_copy = fs::read(path(home.path(), Part::RecoveryCopy)).unwrap();
        let visit_before = files(&visit.folder);
        let original = key_files(home.path());

        let restored = restored.path();
        reset_passphrase(restored, &code(), NEW_PASSPHRASE.into()).unwrap();
        assert_eq!(state_of(restored), KeyState::Ready);
        assert!(recording_key(restored).unwrap() == LIBRARY.files.public);
        let old = unlock(restored, PASSPHRASE.into());
        assert_eq!(old.err(), Some(KeyError::CannotUnlock));
        let key = unlock(restored, NEW_PASSPHRASE.into()).unwrap();
        let claimed = ClaimedVisit::claim(restored, &id(ID)).unwrap();
        let identity = claimed.locked_key().open_with_library(&key).unwrap();
        assert!(claimed.unlock(identity).unwrap().details().playable());

        // Only the passphrase copy and the missing file were written.
        assert_eq!(
            fs::read(path(restored, Part::RecoveryCopy)).unwrap(),
            recovery_copy
        );
        let visit_after = files(&folder(restored, ID));
        let contents = |files: &[(PathBuf, Vec<u8>)]| -> Vec<_> {
            files.iter().map(|(_, bytes)| bytes.clone()).collect()
        };
        assert!(contents(&visit_after) == contents(&visit_before));
        assert!(key_files(home.path()) == original);
    }

    #[test]
    fn two_setups_at_once_leave_one_library() {
        let _ = (&*LIBRARY, &*OTHER_LIBRARY);
        for _ in 0..20 {
            let home = tempdir().unwrap();
            let barrier = Barrier::new(2);
            let results = thread::scope(|scope| {
                [&LIBRARY, &OTHER_LIBRARY]
                    .map(|library| {
                        let (home, barrier) = (home.path(), &barrier);
                        scope.spawn(move || {
                            barrier.wait();
                            library.files.save(home, &[])
                        })
                    })
                    .map(|thread| thread.join().unwrap())
            });
            assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
            assert!(results.contains(&Err(KeyError::AlreadySetUp)));
            assert_eq!(state_of(home.path()), KeyState::Ready);
            assert_eq!(key_files(home.path()).len(), 3);
        }
    }

    fn wait_for(file: &Path) {
        let start = Instant::now();
        while !file.exists() {
            assert!(start.elapsed() < Duration::from_secs(60), "{file:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn waits_for_another_copy_of_the_app_and_then_gives_up() {
        const CHILD: &str = "PATIENT_SIDE_SCRIBE_LOCK_TEST_HOME";
        const TEST: &str =
            "library_key::tests::waits_for_another_copy_of_the_app_and_then_gives_up";
        if let Some(home) = env::var_os(CHILD) {
            let home = Path::new(&home);
            let lock = ChangeLock::acquire(home).unwrap().unwrap();
            let _open = ClaimedVisit::claim(home, &id(ID)).unwrap();
            fs::write(home.join("locked"), "").unwrap();
            wait_for(&home.join("release"));
            drop(lock);
            fs::write(home.join("released"), "").unwrap();
            wait_for(&home.join("done"));
            return;
        }
        let home = installed();
        let home = home.path();
        let visit = save_with(home, ID, &LIBRARY.files.public);
        let before = key_files(home);
        let child = Command::new(env::current_exe().unwrap())
            .args(["--exact", TEST])
            .env(CHILD, home)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        wait_for(&home.join("locked"));
        let library = &LIBRARY.files;
        thread::scope(|scope| {
            scope.spawn(|| assert_eq!(library.save(home, &[]), Err(KeyError::InUse)));
            scope.spawn(|| {
                let copy = &library.passphrase_copy;
                let reset = replace_passphrase_copy(home, &library.public, copy);
                assert_eq!(reset, Err(KeyError::InUse));
            });
            scope.spawn(|| {
                let deleted = saved_visits::delete_locked(home, &id(ID));
                assert_eq!(deleted, Err(LibraryError::InUse));
            });
            scope.spawn(|| {
                let visit = VisitFolder::create(home, &library.public, &confirmed_receipt());
                assert_eq!(visit.err(), Some(PathError::Storage));
            });
        });
        assert!(key_files(home) == before);
        fs::write(home.join("release"), "").unwrap();
        wait_for(&home.join("released"));
        // Now only the visit itself is in use over there.
        let deleted = saved_visits::delete_locked(home, &id(ID));
        assert_eq!(deleted, Err(LibraryError::InUse));
        fs::write(home.join("done"), "").unwrap();
        assert!(wait_for_recording_child(child).success());
        saved_visits::delete_locked(home, &id(ID)).unwrap();
        assert!(!visit.folder.exists());
    }
}
