//! Finds, unlocks, reads, and deletes the folders that `visit_folder` writes.
//!
//! Folder names, file names, and file dates are readable without a passphrase
//! and anyone can change them, so a locked visit only offers them as hints.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use age::{pq, secrecy::SecretString, DecryptError, Decryptor};
use serde::{Deserialize, Serialize};

use crate::{
    private_files::{
        decrypt_with_passphrase, entry_is, find_folder, parse_identity, read_limited, ChangeLock,
        PathError, UnlockError, VISITS,
    },
    recording::Interruption,
    transcript_file::{SavedTranscript, Transcript},
    visit_folder::{
        audio_file, has_segment_number, publish, sync_folder, EndRecord, Existing, VisitRecord,
        END_FILE, END_FORMAT, END_VERSION, KEY_FILE, PARTIAL_SUFFIX, PROFILE_ID, SEGMENT_SECONDS,
        TRANSCRIPT_FILE, VISIT_FILE, VISIT_FORMAT, VISIT_VERSION,
    },
};

const MAX_RECORD_BYTES: u64 = 16 * 1024;
const MAX_SAMPLE_RATE: u32 = 768_000;
const MAX_AUDIO_BYTES: u64 = SEGMENT_SECONDS as u64 * MAX_SAMPLE_RATE as u64 * 2 + 64 * 1024;
/// Far more than Whisper can write about a day of speech.
const MAX_TRANSCRIPT_BYTES: u64 = 16 * 1024 * 1024;
/// The six digits in an audio file name.
pub const MAX_SEGMENTS: u32 = 999_999;

/// Finder adds this to folders people look at. It describes only that folder.
const FINDER_FILE: &str = ".DS_Store";

/// Early builds could save one encrypted copy of a fictional visit here. Its
/// only file was `visit.age`, and no library key ever locked it.
const RETIRED_SAMPLE: &str = "c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310";

/// How age marks a file that is locked with a key like the library's.
const LIBRARY_STANZA: &str = "mlkem768x25519";

#[cfg(windows)]
const ERROR_LOCK_VIOLATION: i32 = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LibraryError {
    /// The library stays closed while the app records.
    Recording,
    /// Another passphrase is still being checked.
    Busy,
    /// The library or the visit is locked, or was locked in the meantime.
    Locked,
    CannotUnlock,
    /// The visit was recorded with another library's key.
    OtherLibrary,
    Unreadable,
    NotFound,
    /// Another copy of the app is recording or showing this visit.
    InUse,
    UnsafeLocation,
    /// The folder holds something the app did not write. Nothing was deleted.
    UnexpectedItems,
    PartlyDeleted,
    Storage,
}

impl From<io::Error> for LibraryError {
    fn from(_: io::Error) -> Self {
        Self::Storage
    }
}

impl From<PathError> for LibraryError {
    fn from(error: PathError) -> Self {
        match error {
            PathError::Unsafe => Self::UnsafeLocation,
            PathError::Storage => Self::Storage,
        }
    }
}

impl From<UnlockError> for LibraryError {
    fn from(error: UnlockError) -> Self {
        match error {
            UnlockError::CannotUnlock => Self::CannotUnlock,
            UnlockError::Unreadable => Self::Unreadable,
        }
    }
}

/// A folder name that a recording could have. It cannot hold a path separator,
/// and `RETIRED_SAMPLE` does not match it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct VisitId(String);

#[cfg(test)]
impl VisitDetails {
    pub fn playable(&self) -> bool {
        self.playable
    }
}

impl VisitId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for VisitId {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let valid =
            name.len() == 32 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        valid.then_some(Self(name)).ok_or("not a visit ID")
    }
}

/// What opens a visit, judged from the outside of `key.age`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VisitKey {
    Library,
    /// Versions 1 and 2, each with its own passphrase.
    Passphrase,
    /// Missing, damaged, or from another version of the app.
    Unknown,
}

/// The locked contents of `key.age`.
#[derive(Clone)]
pub struct LockedKey(Vec<u8>);

impl LockedKey {
    pub fn kind(&self) -> VisitKey {
        match Decryptor::new(self.0.as_slice()) {
            Ok(file) if file.is_scrypt() => VisitKey::Passphrase,
            Ok(file) if file.has_recipient_stanza_tag(LIBRARY_STANZA) == Some(true) => {
                VisitKey::Library
            }
            _ => VisitKey::Unknown,
        }
    }

    pub fn open_with_passphrase(
        &self,
        passphrase: SecretString,
    ) -> Result<pq::Identity, LibraryError> {
        let key = decrypt_with_passphrase(passphrase, &self.0)?;
        parse_identity(key).ok_or(LibraryError::Unreadable)
    }

    pub fn open_with_library(&self, library: &pq::Identity) -> Result<pq::Identity, LibraryError> {
        let key = age::decrypt(library, &self.0).map_err(|error| match error {
            DecryptError::NoMatchingKeys => LibraryError::OtherLibrary,
            _ => LibraryError::Unreadable,
        })?;
        parse_identity(key).ok_or(LibraryError::Unreadable)
    }
}

/// Visits that this app has open. Windows does not let anyone read a key file
/// while it is locked, not even through a second handle in the same app.
pub type Held = [(VisitId, VisitKey)];

fn visit_key(folder: &Path) -> Result<VisitKey, LibraryError> {
    let path = folder.join(KEY_FILE);
    if !matches!(entry_is(&path, fs::Metadata::is_file), Ok(true)) {
        return Ok(VisitKey::Unknown);
    }
    let bytes = File::open(path)
        .and_then(|file| read_limited(&file, MAX_RECORD_BYTES))
        .map_err(|error| match error.raw_os_error() {
            #[cfg(windows)]
            Some(ERROR_LOCK_VIOLATION) => LibraryError::InUse,
            _ => LibraryError::Storage,
        })?;
    Ok(bytes.map_or(VisitKey::Unknown, |bytes| LockedKey(bytes).kind()))
}

/// Whether any visit would be lost for good if a new library key replaced a
/// missing one. A folder counts unless its key is clearly locked with a
/// passphrase. That includes renamed folders and damaged visits.
pub fn need_a_library(home: &Path, held: &Held) -> Result<bool, LibraryError> {
    let Some(visits) = find_folder(home, &VISITS)? else {
        return Ok(false);
    };
    for entry in fs::read_dir(visits)? {
        let entry = entry?;
        let path = entry.path();
        let is_sample = entry.file_name() == RETIRED_SAMPLE;
        let id = visit_id(entry.file_name());
        if !entry.file_type()?.is_dir() {
            if id.is_some() {
                return Ok(true);
            }
            continue;
        }
        if id.is_none() {
            // Even a partial restore without key.age can contain visit data.
            let mut found = false;
            for file in fs::read_dir(&path)? {
                if file?.file_name().to_str().is_some_and(|name| {
                    name != FINDER_FILE && is_ours(name) && !(is_sample && name == VISIT_FILE)
                }) {
                    found = true;
                    break;
                }
            }
            if !found {
                continue;
            }
        }
        // A restored folder can reuse an open visit's ID. Prefer its current
        // key unless Windows prevents reading our own locked file.
        let key = match visit_key(&path) {
            Err(LibraryError::InUse) => held
                .iter()
                .find(|(held, _)| Some(held) == id.as_ref())
                .map(|(_, key)| *key)
                .ok_or(LibraryError::InUse)?,
            result => result?,
        };
        if key != VisitKey::Passphrase {
            return Ok(true);
        }
    }
    Ok(false)
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    visits: Vec<ListedVisit>,
    /// Entries named like a visit that are links, files, or unreadable.
    skipped: u32,
}

/// Hints from outside the encryption. None of this is verified.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedVisit {
    id: VisitId,
    key: VisitKey,
    /// When the key file was last changed, which is normally the start.
    file_date_unix_ms: Option<u64>,
    audio_files: u32,
    max_duration_ms: u64,
    has_end_file: bool,
}

/// Newest first, by file date.
pub fn list(home: &Path, held: &Held) -> Result<Listing, LibraryError> {
    let mut listing = Listing {
        visits: Vec::new(),
        skipped: 0,
    };
    let Some(visits) = find_folder(home, &VISITS)? else {
        return Ok(listing);
    };
    for entry in fs::read_dir(visits)? {
        let entry = entry?;
        let Some(id) = visit_id(entry.file_name()) else {
            continue;
        };
        let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        match is_folder.then(|| inspect(id, &entry.path(), held)) {
            Some(Ok(visit)) => listing.visits.push(visit),
            _ => listing.skipped += 1,
        }
    }
    listing
        .visits
        .sort_by(|a, b| (b.file_date_unix_ms, &b.id).cmp(&(a.file_date_unix_ms, &a.id)));
    Ok(listing)
}

fn visit_id(name: std::ffi::OsString) -> Option<VisitId> {
    VisitId::try_from(name.into_string().ok()?).ok()
}

fn inspect(id: VisitId, folder: &Path, held: &Held) -> io::Result<ListedVisit> {
    let files = SavedFiles::find(folder)?;
    let file_date = fs::symlink_metadata(folder.join(KEY_FILE))
        .or_else(|_| fs::symlink_metadata(folder))
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    let known = held.iter().find(|(held, _)| *held == id);
    let key = known.map_or_else(
        || visit_key(folder).unwrap_or(VisitKey::Unknown),
        |(_, key)| *key,
    );
    Ok(ListedVisit {
        id,
        key,
        file_date_unix_ms: file_date.and_then(|age| u64::try_from(age.as_millis()).ok()),
        audio_files: files.audio.len() as u32,
        max_duration_ms: files.audio.len() as u64 * SEGMENT_SECONDS as u64 * 1000,
        has_end_file: files.has_end,
    })
}

/// What a folder holds, without following links or opening anything.
struct SavedFiles {
    /// Numbers from complete audio files, in order.
    audio: Vec<u32>,
    has_end: bool,
    /// Every name the app could have written.
    ours: Vec<String>,
    has_others: bool,
}

impl SavedFiles {
    fn find(folder: &Path) -> io::Result<Self> {
        let mut files = Self {
            audio: Vec::new(),
            has_end: false,
            ours: Vec::new(),
            has_others: false,
        };
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let name = entry.file_name().into_string().ok();
            match name.filter(|name| is_ours(name)) {
                Some(name) if entry.file_type()?.is_file() => {
                    files.audio.extend(audio_number(&name));
                    files.has_end |= name == END_FILE;
                    files.ours.push(name);
                }
                _ => files.has_others = true,
            }
        }
        files.audio.sort_unstable();
        Ok(files)
    }
}

fn is_ours(name: &str) -> bool {
    let complete = name.strip_suffix(PARTIAL_SUFFIX).unwrap_or(name);
    matches!(complete, KEY_FILE | VISIT_FILE | END_FILE | TRANSCRIPT_FILE)
        || audio_number(complete).is_some()
        || name == FINDER_FILE
}

fn audio_number(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("audio-")?.strip_suffix(".wav.age")?;
    let number = digits.parse().ok()?;
    // Comparing the whole name rules out signs and other lengths.
    ((1..=MAX_SEGMENTS).contains(&number) && name == audio_file(number)).then_some(number)
}

fn find_visit(home: &Path, id: &VisitId) -> Result<PathBuf, LibraryError> {
    find_folder(home, &[VISITS[0], VISITS[1], &id.0])?.ok_or(LibraryError::NotFound)
}

/// How the recording ended, according to `end.age`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "reason", rename_all = "camelCase")]
pub enum Ending {
    Stopped,
    Interrupted(Interruption),
    /// The app crashed, or could not save the record.
    NoRecord,
    UnreadableRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitDetails {
    pub id: VisitId,
    pub key: VisitKey,
    confirmed_at_unix_ms: u64,
    prompt_version: String,
    ending: Ending,
    duration_ms: u64,
    possible_gaps: u32,
    playable: bool,
    missing_parts: u32,
    /// The audio files and `end.age` disagree about the length.
    mismatched: bool,
}

/// The timeline. A missing or damaged part keeps its place in it.
struct Audio {
    sample_rate: u32,
    present: Vec<bool>,
    total_samples: u64,
}

impl Audio {
    fn segment_samples(&self) -> u64 {
        segment_samples(self.sample_rate)
    }
}

fn segment_samples(sample_rate: u32) -> u64 {
    SEGMENT_SECONDS as u64 * u64::from(sample_rate)
}

/// One visit whose key is in memory. Dropping it forgets the key.
pub struct UnlockedVisit {
    home: PathBuf,
    details: VisitDetails,
    identity: pq::Identity,
    numbered_segments: bool,
    audio: Option<Audio>,
    locked_key: LockedKey,
    /// Holds the exclusive lock described in `visit_folder`.
    key_file: File,
}

/// A visit that is still locked but that no one else can record, open, or
/// delete until this is dropped.
pub struct ClaimedVisit {
    home: PathBuf,
    id: VisitId,
    locked_key: LockedKey,
    key_file: File,
}

impl ClaimedVisit {
    pub fn claim(home: &Path, id: &VisitId) -> Result<Self, LibraryError> {
        let key_file = lock_key_file(&find_visit(home, id)?)?;
        let locked_key =
            read_limited(&key_file, MAX_RECORD_BYTES)?.ok_or(LibraryError::Unreadable)?;
        Ok(Self {
            home: home.to_path_buf(),
            id: id.clone(),
            locked_key: LockedKey(locked_key),
            key_file,
        })
    }

    pub fn locked_key(&self) -> &LockedKey {
        &self.locked_key
    }

    pub fn delete(self) -> Result<(), LibraryError> {
        let folder = unchanged_folder(&self.home, &self.id, &self.key_file)?;
        let original = same_file::Handle::from_path(folder)?;
        delete_files(&self.home, &self.id, Some(self.key_file), original)
    }

    /// `identity` is what the locked key held.
    pub fn unlock(self, identity: pq::Identity) -> Result<UnlockedVisit, LibraryError> {
        let Self {
            home,
            id,
            locked_key,
            key_file,
        } = self;
        let folder = find_visit(&home, &id)?;
        let bytes = decrypt(&folder, VISIT_FILE, MAX_RECORD_BYTES, &identity)?;
        let visit: VisitRecord =
            serde_json::from_slice(&bytes).map_err(|_| LibraryError::Unreadable)?;
        let found = (visit.format, visit.profile_id, visit.visit_id);
        if found != (VISIT_FORMAT, PROFILE_ID, id.0.as_str()) {
            return Err(LibraryError::Unreadable);
        }
        let key = locked_key.kind();
        let numbered_segments = match (visit.version, key) {
            (1, VisitKey::Passphrase) => false,
            (2, VisitKey::Passphrase) | (VISIT_VERSION, VisitKey::Library) => true,
            _ => return Err(LibraryError::Unreadable),
        };

        let files = SavedFiles::find(&folder)?;
        let end_bytes = files
            .has_end
            .then(|| decrypt(&folder, END_FILE, MAX_RECORD_BYTES, &identity));
        let end = end_bytes.as_ref().map(|bytes| {
            let end: EndRecord = serde_json::from_slice(bytes.as_ref().ok()?).ok()?;
            let found = (end.format, end.version, end.visit_id);
            (found == (END_FORMAT, END_VERSION, id.0.as_str()) && end.segments <= MAX_SEGMENTS)
                .then_some(end)
        });
        let ending = match &end {
            None => Ending::NoRecord,
            Some(None) => Ending::UnreadableRecord,
            Some(Some(end)) => end
                .summary
                .interruption
                .map_or(Ending::Stopped, Ending::Interrupted),
        };
        let end = end.flatten();

        let mut visit = UnlockedVisit {
            home,
            details: VisitDetails {
                id: id.clone(),
                key,
                confirmed_at_unix_ms: visit.consent.confirmed_at_unix_ms,
                prompt_version: visit.consent.prompt_version.into(),
                ending,
                duration_ms: end.as_ref().map_or(0, |end| end.summary.duration_ms),
                possible_gaps: end.as_ref().map_or(0, |end| end.summary.possible_gaps),
                playable: false,
                missing_parts: 0,
                mismatched: false,
            },
            identity,
            numbered_segments,
            audio: None,
            locked_key,
            key_file,
        };
        visit.lay_out(&files.audio, end.as_ref());
        Ok(visit)
    }
}

impl UnlockedVisit {
    pub fn locked_key(&self) -> &LockedKey {
        &self.locked_key
    }

    /// Works out the timeline from one readable segment, the last segment, and
    /// `end.age`. The rest is checked as it plays, since a visit can run long.
    fn lay_out(&mut self, numbers: &[u32], end: Option<&EndRecord>) {
        let last_file = numbers.last().copied().unwrap_or(0);
        let count = last_file.max(end.map_or(0, |end| end.segments));
        let mut present = vec![false; count as usize];
        for number in numbers {
            present[*number as usize - 1] = true;
        }
        self.details.missing_parts = count - numbers.len() as u32;
        self.details.mismatched = end.is_some_and(|end| last_file > end.segments);

        let first = numbers.iter().find_map(|number| self.read_wav(*number));
        let Some((sample_rate, _)) = first else {
            return;
        };
        let full = segment_samples(sample_rate);
        let before_last = u64::from(count - 1) * full;
        let last = self
            .read_wav(count)
            .filter(|(rate, _)| *rate == sample_rate)
            .map(|(_, samples)| samples.len() as u64);
        let to_ms = |samples: u64| samples * 1000 / u64::from(sample_rate);
        let total_samples = match (last, end) {
            (Some(last), _) => before_last + last,
            // The end record still says how long the lost last part was.
            (None, Some(end)) => end
                .summary
                .duration_ms
                .saturating_mul(u64::from(sample_rate))
                .div_ceil(1000)
                .clamp(before_last + 1, before_last + full),
            (None, None) => before_last + full,
        };
        self.details.duration_ms = to_ms(total_samples);
        self.details.playable = true;
        self.details.mismatched |= last.is_some()
            && end.is_some_and(|end| end.summary.duration_ms != to_ms(total_samples));
        self.audio = Some(Audio {
            sample_rate,
            present,
            total_samples,
        });
    }

    pub fn details(&self) -> &VisitDetails {
        &self.details
    }

    /// `None` when no audio in the visit can be read.
    pub fn sample_rate(&self) -> Option<u32> {
        self.audio.as_ref().map(|audio| audio.sample_rate)
    }

    pub fn total_samples(&self) -> u64 {
        self.audio.as_ref().map_or(0, |audio| audio.total_samples)
    }

    /// Decrypts the audio from `position` to the end of its segment. `None` if
    /// the segment is missing, damaged, or not as long as its place requires.
    pub fn read_from(&self, position: u64) -> Option<Vec<i16>> {
        let audio = self.audio.as_ref()?;
        let full = audio.segment_samples();
        let index = position / full;
        let (sample_rate, mut samples) = self.read_wav(u32::try_from(index + 1).ok()?)?;
        let expected = audio.total_samples.checked_sub(index * full)?.min(full);
        if sample_rate != audio.sample_rate || samples.len() as u64 != expected {
            return None;
        }
        samples.drain(..usize::try_from(position % full).ok()?);
        Some(samples)
    }

    /// Where the next segment that exists starts, after the one at `position`.
    pub fn next_present(&self, position: u64) -> u64 {
        let Some(audio) = &self.audio else {
            return 0;
        };
        let full = audio.segment_samples();
        let next = position / full + 1;
        (next..)
            .zip(audio.present.iter().skip(next as usize))
            .find_map(|(index, present)| present.then_some(index * full))
            .unwrap_or(audio.total_samples)
    }

    fn read_wav(&self, number: u32) -> Option<(u32, Vec<i16>)> {
        let folder = find_visit(&self.home, &self.details.id).ok()?;
        let name = audio_file(number);
        let bytes = decrypt(&folder, &name, MAX_AUDIO_BYTES, &self.identity).ok()?;
        if self.numbered_segments && !has_segment_number(&bytes, number) {
            return None;
        }
        let reader = hound::WavReader::new(bytes.as_slice()).ok()?;
        let hound::WavSpec {
            channels: 1,
            sample_rate: sample_rate @ 1..=MAX_SAMPLE_RATE,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        } = reader.spec()
        else {
            return None;
        };
        let samples: Vec<i16> = reader.into_samples().collect::<Result<_, _>>().ok()?;
        let fits = (1..=segment_samples(sample_rate)).contains(&(samples.len() as u64));
        fits.then_some((sample_rate, samples))
    }

    /// Never fails, so a bad transcript cannot keep anyone from the recording.
    pub fn transcript(&self) -> SavedTranscript {
        let id = &self.details.id;
        let read = || {
            let folder = find_visit(&self.home, id)?;
            if !entry_is(&folder.join(TRANSCRIPT_FILE), fs::Metadata::is_file)? {
                return Ok(SavedTranscript::None);
            }
            let json = decrypt(
                &folder,
                TRANSCRIPT_FILE,
                MAX_TRANSCRIPT_BYTES,
                &self.identity,
            )?;
            Transcript::from_json(&json, id)
                .map(SavedTranscript::from)
                .ok_or(LibraryError::Unreadable)
        };
        read().unwrap_or(SavedTranscript::Unreadable)
    }

    /// Replaces the transcript in one step, once the new one is encrypted and
    /// on disk. Until then the old one stays as it was.
    pub fn save_transcript(&self, transcript: &Transcript) -> Result<(), LibraryError> {
        let json = transcript
            .to_json(&self.details.id)
            .ok_or(LibraryError::Storage)?;
        let ciphertext =
            age::encrypt(&self.identity.to_public(), &json).map_err(|_| LibraryError::Storage)?;
        if ciphertext.len() as u64 > MAX_TRANSCRIPT_BYTES {
            return Err(LibraryError::Storage);
        }
        let folder = self.unchanged_folder()?;
        entry_is(&folder.join(TRANSCRIPT_FILE), fs::Metadata::is_file)?;
        // Left by a crash. Nobody else writes here while the key file is locked.
        let partial = folder.join(format!("{TRANSCRIPT_FILE}{PARTIAL_SUFFIX}"));
        if entry_is(&partial, fs::Metadata::is_file)? {
            fs::remove_file(&partial)?;
        }
        publish(&folder, TRANSCRIPT_FILE, &ciphertext, Existing::Replace)?;
        Ok(sync_folder(&folder)?)
    }

    fn unchanged_folder(&self) -> Result<PathBuf, LibraryError> {
        unchanged_folder(&self.home, &self.details.id, &self.key_file)
    }

    /// Forgets the key but keeps everyone else away from the visit.
    pub fn lock(self) -> ClaimedVisit {
        ClaimedVisit {
            home: self.home,
            id: self.details.id,
            locked_key: self.locked_key,
            key_file: self.key_file,
        }
    }
}

/// Deletes a visit without opening it, even if its key is missing or damaged.
/// Refuses while anyone records, plays, or transcribes it, in this app or in
/// another copy of it.
pub fn delete_locked(home: &Path, id: &VisitId) -> Result<(), LibraryError> {
    let original = same_file::Handle::from_path(find_visit(home, id)?)?;
    // Without a key file there is nothing else to show that a recording is
    // just being created.
    let _change = ChangeLock::acquire(home)?.ok_or(LibraryError::InUse)?;
    let folder = find_visit(home, id)?;
    let has_key = entry_is(&folder.join(KEY_FILE), fs::Metadata::is_file)?;
    let key_file = has_key.then(|| lock_key_file(&folder)).transpose()?;
    delete_files(home, id, key_file, original)
}

/// A folder may have been moved or restored since its key file was locked.
fn unchanged_folder(home: &Path, id: &VisitId, key_file: &File) -> Result<PathBuf, LibraryError> {
    let folder = find_visit(home, id)?;
    let locked = same_file::Handle::from_file(key_file.try_clone()?)?;
    let current = same_file::Handle::from_file(open(&folder, KEY_FILE)?)?;
    if locked != current {
        return Err(LibraryError::UnsafeLocation);
    }
    Ok(folder)
}

/// Deletes the files the app wrote and then the empty folder. Deletes nothing
/// if the folder holds anything else.
fn delete_files(
    home: &Path,
    id: &VisitId,
    key_file: Option<File>,
    original: same_file::Handle,
) -> Result<(), LibraryError> {
    let folder = find_visit(home, id)?;
    let mut files = SavedFiles::find(&folder)?;
    if files.has_others {
        return Err(LibraryError::UnexpectedItems);
    }
    if let Some(key_file) = &key_file {
        unchanged_folder(home, id, key_file)?;
    }
    // A damaged visit may have no key file to identify it.
    if same_file::Handle::from_path(find_visit(home, id)?)? != original
        || (key_file.is_none() && entry_is(&folder.join(KEY_FILE), fs::Metadata::is_file)?)
    {
        return Err(LibraryError::UnsafeLocation);
    }
    drop(original);
    // The key goes last, so that a deletion that fails can be tried again.
    files.ours.sort_by_key(|name| match name.as_str() {
        KEY_FILE => 2,
        VISIT_FILE => 1,
        _ => 0,
    });
    files
        .ours
        .iter()
        .try_for_each(|name| fs::remove_file(folder.join(name)))
        .and_then(|()| {
            drop(key_file);
            // Fails if something else has appeared in the folder.
            fs::remove_dir(&folder)
        })
        .map_err(|_| LibraryError::PartlyDeleted)
}

fn lock_key_file(folder: &Path) -> Result<File, LibraryError> {
    let key_file = open(folder, KEY_FILE)?;
    key_file.try_lock().map_err(|error| match error {
        fs::TryLockError::WouldBlock => LibraryError::InUse,
        fs::TryLockError::Error(_) => LibraryError::Storage,
    })?;
    Ok(key_file)
}

fn open(folder: &Path, name: &str) -> Result<File, LibraryError> {
    let path = folder.join(name);
    if !entry_is(&path, fs::Metadata::is_file)? {
        return Err(LibraryError::Unreadable);
    }
    Ok(File::open(path)?)
}

fn decrypt(
    folder: &Path,
    name: &str,
    limit: u64,
    identity: &pq::Identity,
) -> Result<Vec<u8>, LibraryError> {
    let ciphertext = read_limited(&open(folder, name)?, limit)?.ok_or(LibraryError::Unreadable)?;
    age::decrypt(identity, &ciphertext).map_err(|_| LibraryError::Unreadable)
}

/// Synthetic visits for tests, written without the recorder.
#[cfg(test)]
pub mod synthetic {
    use std::io::Cursor;

    use age::{scrypt, secrecy::ExposeSecret};
    use serde_json::{json, Value};

    use super::*;
    use crate::{library_key::synthetic::LIBRARY, visit_folder::numbered_wav};

    pub const PASSPHRASE: &str = "pretend hiccup diary";
    pub const RATE: u32 = 1000;
    pub const ID: &str = "0123456789abcdef0123456789abcdef";
    pub const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

    pub fn id(name: &str) -> VisitId {
        VisitId::try_from(name.to_string()).unwrap()
    }

    pub fn folder(home: &Path, id: &str) -> PathBuf {
        home.join("Patient Side Scribe/visits").join(id)
    }

    pub fn speech(samples: usize) -> Vec<i16> {
        (0..samples).map(|n| (n % 2000) as i16 - 1000).collect()
    }

    pub fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut bytes = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
        for sample in samples {
            writer.write_sample(*sample).unwrap();
        }
        writer.finalize().unwrap();
        bytes.into_inner()
    }

    pub fn visit_json(id: &str) -> Value {
        json!({
            "format": "patient-side-scribe-visit",
            "version": 1,
            "profileId": "0f6d1b52-93c7-4d0e-8a41-5e7c2f9b6d38",
            "visitId": id,
            "consent": {
                "confirmedAtUnixMs": 1_900_000_000_000_u64,
                "promptVersion": "recording-1",
            },
        })
    }

    pub fn end_json(id: &str, segments: u32, duration_ms: u64) -> Value {
        json!({
            "format": "patient-side-scribe-recording-end",
            "version": 1,
            "visitId": id,
            "segments": segments,
            "interruption": null,
            "durationMs": duration_ms,
            "possibleGaps": 0,
        })
    }

    pub struct Writer {
        pub folder: PathBuf,
        recipient: pq::Recipient,
    }

    impl Writer {
        /// A version 1 visit. Its key takes little scrypt work, to keep the
        /// tests fast.
        pub fn new(home: &Path, id: &str) -> Self {
            let mut passphrase = scrypt::Recipient::new(PASSPHRASE.into());
            passphrase.set_work_factor(1);
            Self::locked_with(home, id, &passphrase)
        }

        /// A visit from this version, before it has audio.
        pub fn for_library(home: &Path, id: &str, library: &pq::Recipient) -> Self {
            let writer = Self::locked_with(home, id, library);
            let mut record = visit_json(id);
            record["version"] = json!(3);
            writer.json(VISIT_FILE, &record);
            writer
        }

        fn locked_with(home: &Path, id: &str, recipient: &impl age::Recipient) -> Self {
            let folder = folder(home, id);
            fs::create_dir_all(&folder).unwrap();
            let identity = pq::Identity::generate();
            let key = format!("# synthetic\n{}\n", identity.to_string().expose_secret());
            let locked = age::encrypt(recipient, key.as_bytes()).unwrap();
            fs::write(folder.join(KEY_FILE), locked).unwrap();
            let writer = Self {
                folder,
                recipient: identity.to_public(),
            };
            writer.json(VISIT_FILE, &visit_json(id));
            writer
        }

        pub fn write(&self, name: &str, plaintext: &[u8]) {
            let bytes = age::encrypt(&self.recipient, plaintext).unwrap();
            fs::write(self.folder.join(name), bytes).unwrap();
        }

        pub fn json(&self, name: &str, value: &Value) {
            self.write(name, value.to_string().as_bytes());
        }

        pub fn audio(&self, samples: &[i16]) {
            for (index, part) in samples.chunks(5 * RATE as usize).enumerate() {
                self.write(&audio_file(index as u32 + 1), &wav(RATE, part));
            }
        }
    }

    /// Like `save`, but locked with a library key.
    pub fn save_with(home: &Path, id: &str, library: &pq::Recipient) -> Writer {
        let writer = Writer::for_library(home, id, library);
        for (index, part) in speech(12_000).chunks(5 * RATE as usize).enumerate() {
            let number = index as u32 + 1;
            writer.write(
                &audio_file(number),
                &numbered_wav(number, RATE, part).unwrap(),
            );
        }
        writer.json(END_FILE, &end_json(id, 3, 12_000));
        writer
    }

    /// A finished version 1 visit with 12 seconds in three parts.
    pub fn save(home: &Path, id: &str) -> Writer {
        let writer = Writer::new(home, id);
        writer.audio(&speech(12_000));
        writer.json(END_FILE, &end_json(id, 3, 12_000));
        writer
    }

    /// Opens a visit with whichever synthetic secret it needs.
    pub fn unlock(home: &Path, name: &str) -> Result<UnlockedVisit, LibraryError> {
        let claimed = ClaimedVisit::claim(home, &id(name))?;
        let locked = claimed.locked_key();
        let identity = match locked.kind() {
            VisitKey::Library => locked.open_with_library(&LIBRARY.identity)?,
            _ => locked.open_with_passphrase(PASSPHRASE.into())?,
        };
        claimed.unlock(identity)
    }

    /// Every file in a visit's folder with its bytes. Leaves out the key, which
    /// Windows does not let anyone read while the visit is unlocked.
    pub fn files(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let entries = fs::read_dir(folder).unwrap();
        let mut files: Vec<_> = entries
            .map(|entry| entry.unwrap().path())
            .filter(|path| !path.ends_with(KEY_FILE))
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect();
        files.sort();
        files
    }

    pub fn damage(path: &Path) {
        let mut bytes = fs::read(path).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(path, bytes).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use serde_json::json;
    use tempfile::{tempdir, TempDir};

    use super::{synthetic::*, *};
    use crate::{
        consent::confirmed_receipt,
        faults::{Effect, Fault, Stage},
        library_key::synthetic::{LIBRARY, OTHER_LIBRARY},
        transcript_file::tests::{synthetic_transcript, transcript_json},
        visit_folder::{Summary, VisitFolder},
    };

    fn saved_home() -> (TempDir, Writer) {
        let home = tempdir().unwrap();
        let writer = save(home.path(), ID);
        (home, writer)
    }

    fn details(home: &Path) -> serde_json::Value {
        serde_json::to_value(unlock(home, ID).unwrap().details()).unwrap()
    }

    /// Every file under `root` with its contents, and every folder and link.
    fn walk(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut found = Vec::new();
        for entry in fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            let bytes = if kind.is_file() {
                fs::read(entry.path()).unwrap()
            } else {
                Vec::new()
            };
            found.push((entry.path(), bytes));
            if kind.is_dir() {
                found.extend(walk(&entry.path()));
            }
        }
        found.sort();
        found
    }

    /// The recorder wrote `fixtures/synthetic-recording` in versions 1 and 2, at
    /// commits c06195f and 0ac1849.
    #[test]
    fn opens_and_deletes_visits_from_before_the_library_key() {
        for recorded in [
            "9a6cc69d83fb2c276aa5a073c2a8f860",
            "036e201aff58654b824f547cff83dd6c",
        ] {
            let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../fixtures/synthetic-recording")
                .join(recorded);
            let home = tempdir().unwrap();
            LIBRARY.install(home.path());
            let copy = folder(home.path(), recorded);
            fs::create_dir_all(&copy).unwrap();
            for entry in fs::read_dir(fixture).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), copy.join(entry.file_name())).unwrap();
            }

            let claimed = ClaimedVisit::claim(home.path(), &id(recorded)).unwrap();
            let with_library = claimed.locked_key().open_with_library(&LIBRARY.identity);
            assert!(with_library.is_err());
            drop(claimed);
            let visit = unlock(home.path(), recorded).unwrap();
            let details = visit.details();
            assert_eq!(details.key, VisitKey::Passphrase);
            assert_eq!(details.ending, Ending::Stopped);
            assert_eq!((details.duration_ms, details.missing_parts), (7000, 0));
            assert!(details.playable && !details.mismatched);
            assert_eq!(details.prompt_version, "recording-1");
            let audio = [visit.read_from(0).unwrap(), visit.read_from(5000).unwrap()].concat();
            assert_eq!(audio, speech(7000));

            visit.lock().delete().unwrap();
            assert!(!copy.exists());
            assert!(copy.parent().unwrap().exists());
        }
    }

    #[test]
    fn a_visit_opens_only_with_its_own_library_and_version() {
        let home = tempdir().unwrap();
        save_with(home.path(), ID, &OTHER_LIBRARY.identity.to_public());
        let opened = unlock(home.path(), ID).err();
        assert_eq!(opened, Some(LibraryError::OtherLibrary));

        // The record inside has to agree with how the key is locked.
        let library = LIBRARY.identity.to_public();
        for (writer, versions) in [
            (save(home.path(), OTHER_ID), [3, 4]),
            (save_with(home.path(), ID, &library), [2, 4]),
        ] {
            let name = writer.folder.file_name().unwrap().to_str().unwrap();
            assert!(unlock(home.path(), name).is_ok());
            for version in versions {
                let mut record = visit_json(name);
                record["version"] = json!(version);
                writer.json(VISIT_FILE, &record);
                let opened = unlock(home.path(), name).err();
                assert_eq!(opened, Some(LibraryError::Unreadable), "{version}");
            }
        }
    }

    #[test]
    fn setup_checks_the_restored_key_even_when_the_id_is_still_open() {
        let home = tempdir().unwrap();
        save_with(home.path(), ID, &LIBRARY.identity.to_public());
        let held = [(id(ID), VisitKey::Passphrase)];
        assert!(need_a_library(home.path(), &held).unwrap());
    }

    #[test]
    fn deletes_a_visit_that_will_not_unlock() {
        let public = LIBRARY.identity.to_public();
        let spoil: [&dyn Fn(&Path); 6] = [
            &|_| {},
            &|key| damage(key),
            &|key| fs::write(key, "").unwrap(),
            &|key| fs::write(key, [0; 2 * MAX_RECORD_BYTES as usize]).unwrap(),
            &|key| fs::remove_file(key).unwrap(),
            &|key| fs::rename(key, key.with_file_name("key.age.partial")).unwrap(),
        ];
        for (index, spoil) in spoil.iter().enumerate() {
            for library_visit in [false, true] {
                let home = tempdir().unwrap();
                let writer = if library_visit {
                    save_with(home.path(), ID, &public)
                } else {
                    save(home.path(), ID)
                };
                save(home.path(), OTHER_ID);
                spoil(&writer.folder.join(KEY_FILE));
                delete_locked(home.path(), &id(ID)).unwrap();
                assert!(!writer.folder.exists(), "{index}");
                assert!(unlock(home.path(), OTHER_ID).is_ok());
                let again = delete_locked(home.path(), &id(ID));
                assert_eq!(again, Err(LibraryError::NotFound));
            }
        }
    }

    #[test]
    fn refuses_to_delete_a_replacement_even_without_a_key_file() {
        let (home, writer) = saved_home();
        let home = home.path();
        fs::remove_file(writer.folder.join(KEY_FILE)).unwrap();
        let original = same_file::Handle::from_path(&writer.folder).unwrap();
        fs::rename(&writer.folder, home.join("moved")).unwrap();
        fs::create_dir(&writer.folder).unwrap();
        let replacement = writer.folder.join(VISIT_FILE);
        fs::write(&replacement, "replacement").unwrap();
        assert_eq!(
            delete_files(home, &id(ID), None, original),
            Err(LibraryError::UnsafeLocation)
        );
        assert!(replacement.exists());
    }

    #[test]
    fn deleting_a_locked_visit_keeps_every_safeguard() {
        let (home, writer) = saved_home();
        let home = home.path();
        let refuses = |error: LibraryError, what: &str| {
            let before = files(&writer.folder);
            assert_eq!(delete_locked(home, &id(ID)), Err(error), "{what}");
            assert!(files(&writer.folder) == before, "{what}");
        };
        let visit = unlock(home, ID).unwrap();
        refuses(LibraryError::InUse, "open");
        drop(visit);

        let notes = writer.folder.join("notes.txt");
        fs::write(&notes, "mine").unwrap();
        refuses(LibraryError::UnexpectedItems, "notes");
        // Also when there is no key to lock.
        let key = writer.folder.join(KEY_FILE);
        let moved = home.join("moved.age");
        fs::rename(&key, &moved).unwrap();
        refuses(LibraryError::UnexpectedItems, "notes without a key");
        fs::remove_file(notes).unwrap();
        fs::create_dir(&key).unwrap();
        refuses(LibraryError::UnsafeLocation, "folder as key");
        fs::remove_dir(&key).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            symlink(&moved, &key).unwrap();
            refuses(LibraryError::UnsafeLocation, "linked key");
            fs::remove_file(&key).unwrap();
            fs::rename(&moved, &key).unwrap();
            let elsewhere = home.join("elsewhere");
            fs::rename(&writer.folder, &elsewhere).unwrap();
            symlink(&elsewhere, &writer.folder).unwrap();
            let before = files(&elsewhere);
            let deleted = delete_locked(home, &id(ID));
            assert_eq!(deleted, Err(LibraryError::UnsafeLocation));
            assert!(files(&elsewhere) == before);
            assert!(elsewhere.join(KEY_FILE).exists());
        }
    }

    #[test]
    fn does_not_delete_a_visit_while_it_is_recorded() {
        let home = tempdir().unwrap();
        let library = LIBRARY.identity.to_public();
        let mut recording =
            VisitFolder::create(home.path(), &library, &confirmed_receipt()).unwrap();
        let name = recording.path().file_name().unwrap().to_str().unwrap();
        let id = id(name);
        let deleted = delete_locked(home.path(), &id);
        assert_eq!(deleted, Err(LibraryError::InUse));
        recording.write_segment(RATE, &speech(300)).unwrap();
        assert!(recording.has_audio());
        drop(recording);
        delete_locked(home.path(), &id).unwrap();
    }

    #[test]
    fn reads_what_the_current_recorder_writes_but_not_while_it_records() {
        let home = tempdir().unwrap();
        let mut recording = VisitFolder::create(
            home.path(),
            &LIBRARY.identity.to_public(),
            &confirmed_receipt(),
        )
        .unwrap();
        recording.write_segment(RATE, &speech(5000)).unwrap();
        recording.write_segment(RATE, &speech(300)).unwrap();
        let name = recording.path().file_name().unwrap().to_str().unwrap();
        let name = name.to_string();
        assert_eq!(unlock(home.path(), &name).err(), Some(LibraryError::InUse));

        let summary = Summary {
            interruption: Some(Interruption::DeviceLost),
            duration_ms: 5300,
            possible_gaps: 2,
        };
        recording.finish(summary).unwrap();
        drop(recording);
        let visit = unlock(home.path(), &name).unwrap();
        assert_eq!(
            serde_json::to_value(visit.details()).unwrap(),
            json!({
                "id": name,
                "key": "library",
                "confirmedAtUnixMs": 1_900_000_000_000_u64,
                "promptVersion": "recording-1",
                "ending": { "kind": "interrupted", "reason": "deviceLost" },
                "durationMs": 5300,
                "possibleGaps": 2,
                "playable": true,
                "missingParts": 0,
                "mismatched": false,
            })
        );
        assert_eq!(visit.read_from(5100).unwrap(), speech(300)[100..]);

        // A second copy of the app cannot open or delete what this one shows.
        assert_eq!(unlock(home.path(), &name).err(), Some(LibraryError::InUse));
        drop(visit);
        assert!(unlock(home.path(), &name).is_ok());
    }

    #[test]
    fn rejects_swapped_and_duplicated_full_segments_with_or_without_an_end_record() {
        for finished in [true, false] {
            let home = tempdir().unwrap();
            let mut recording = VisitFolder::create(
                home.path(),
                &LIBRARY.identity.to_public(),
                &confirmed_receipt(),
            )
            .unwrap();
            let folder = recording.path().to_owned();
            let name = folder.file_name().unwrap().to_str().unwrap();
            for value in 1..=4 {
                recording.write_segment(RATE, &[value; 5000]).unwrap();
            }
            if finished {
                recording
                    .finish(Summary {
                        interruption: None,
                        duration_ms: 20_000,
                        possible_gaps: 0,
                    })
                    .unwrap();
            }
            drop(recording);

            let second = folder.join(audio_file(2));
            let third = folder.join(audio_file(3));
            let original = fs::read(&second).unwrap();
            fs::copy(&third, &second).unwrap();
            fs::write(&third, &original).unwrap();

            let visit = unlock(home.path(), name).unwrap();
            assert_eq!(
                visit.details().ending,
                if finished {
                    Ending::Stopped
                } else {
                    Ending::NoRecord
                }
            );
            assert_eq!(visit.read_from(0).unwrap(), [1; 5000]);
            assert!(visit.read_from(5000).is_none());
            assert!(visit.read_from(10_000).is_none());
            assert_eq!(visit.read_from(15_000).unwrap(), [4; 5000]);

            fs::write(&second, original).unwrap();
            assert_eq!(visit.read_from(5000).unwrap(), [2; 5000]);
            assert!(visit.read_from(10_000).is_none());
        }
    }

    #[test]
    fn version_two_requires_a_segment_number_even_without_an_end_record() {
        let home = tempdir().unwrap();
        let writer = Writer::new(home.path(), ID);
        let mut record = visit_json(ID);
        record["version"] = json!(2);
        writer.json(VISIT_FILE, &record);
        writer.audio(&speech(5000));
        let visit = unlock(home.path(), ID).unwrap();
        assert!(!visit.details().playable);
        assert!(visit.read_from(0).is_none());
    }

    #[test]
    fn lists_visits_newest_first_without_the_sample_or_other_items() {
        let home = tempdir().unwrap();
        let empty = Listing {
            visits: vec![],
            skipped: 0,
        };
        assert_eq!(list(home.path(), &[]), Ok(empty));

        let older = save(home.path(), OTHER_ID);
        let newer = Writer::for_library(home.path(), ID, &LIBRARY.identity.to_public());
        newer.audio(&speech(5000));
        let date = |writer: &Writer, seconds| {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
            let key = File::options()
                .write(true)
                .open(writer.folder.join(KEY_FILE));
            key.unwrap().set_modified(time).unwrap();
        };
        date(&older, 1000);
        date(&newer, 2000);
        let visits = newer.folder.parent().unwrap();
        fs::create_dir(visits.join("c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310")).unwrap();
        fs::create_dir(visits.join("holiday photos")).unwrap();
        fs::write(visits.join("a".repeat(32)), "not a folder").unwrap();

        assert_eq!(
            serde_json::to_value(list(home.path(), &[]).unwrap()).unwrap(),
            json!({
                "visits": [
                    {
                        "id": ID,
                        "key": "library",
                        "fileDateUnixMs": 2_000_000,
                        "audioFiles": 1,
                        "maxDurationMs": 5000,
                        "hasEndFile": false,
                    },
                    {
                        "id": OTHER_ID,
                        "key": "passphrase",
                        "fileDateUnixMs": 1_000_000,
                        "audioFiles": 3,
                        "maxDurationMs": 15_000,
                        "hasEndFile": true,
                    },
                ],
                "skipped": 1,
            })
        );
    }

    #[test]
    fn accepts_only_folder_names_the_recorder_makes() {
        let parse = |name: &str| serde_json::from_value::<VisitId>(name.into());
        assert!(parse(ID).is_ok());
        for name in [
            "",
            ".",
            "..",
            "../../../../Documents",
            "/etc",
            "c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310",
            &ID.to_uppercase(),
            &ID[1..],
            &format!("{ID}0"),
            &format!("{}/{}", &ID[..15], &ID[16..]),
            &format!("{}\0", &ID[1..]),
        ] {
            assert!(parse(name).is_err(), "{name:?}");
        }
    }

    #[test]
    fn a_wrong_passphrase_or_a_missing_visit_changes_nothing() {
        let (home, _) = saved_home();
        let before = walk(home.path());
        let claimed = ClaimedVisit::claim(home.path(), &id(ID)).unwrap();
        let wrong = claimed.locked_key();
        let wrong = wrong.open_with_passphrase("pretend hiccup diarY".into());
        assert_eq!(wrong.err(), Some(LibraryError::CannotUnlock));
        drop(claimed);
        assert_eq!(
            unlock(home.path(), OTHER_ID).err(),
            Some(LibraryError::NotFound)
        );
        assert_eq!(walk(home.path()), before);
    }

    #[test]
    fn refuses_keys_that_are_damaged_oversized_or_too_costly() {
        let (home, writer) = saved_home();
        let path = writer.folder.join(KEY_FILE);
        let original = fs::read(&path).unwrap();
        let unlock_with = |bytes: &[u8]| {
            fs::write(&path, bytes).unwrap();
            unlock(home.path(), ID).err()
        };

        // An honest key would take a second. This one asks for two.
        let cost = original.windows(3).position(|w| w == b" 1\n").unwrap();
        let costly = [&original[..cost], b" 19\n", &original[cost + 3..]].concat();
        let oversized = [&original[..], &[0; MAX_RECORD_BYTES as usize]].concat();
        for bytes in [
            &costly[..],
            &oversized,
            &original[..original.len() - 1],
            b"",
        ] {
            assert_eq!(unlock_with(bytes), Some(LibraryError::Unreadable));
        }
        assert_eq!(unlock_with(&original), None);

        fs::remove_file(&path).unwrap();
        assert_eq!(
            unlock(home.path(), ID).err(),
            Some(LibraryError::Unreadable)
        );
    }

    #[test]
    fn refuses_a_record_for_another_version_profile_or_visit() {
        let (home, writer) = saved_home();
        for (field, value) in [
            ("format", json!("synthetic-sample")),
            ("version", json!(3)),
            ("profileId", json!("5b0c6c0e-6f0d-4a53-9b43-0d6f3c1f7a21")),
            ("visitId", json!(OTHER_ID)),
            ("surprise", json!(true)),
        ] {
            let mut record = visit_json(ID);
            record[field] = value;
            writer.json(VISIT_FILE, &record);
            assert_eq!(
                unlock(home.path(), ID).err(),
                Some(LibraryError::Unreadable),
                "{field}"
            );
        }
        writer.json(VISIT_FILE, &visit_json(ID));
        assert!(unlock(home.path(), ID).is_ok());

        // A renamed folder no longer matches the ID inside it.
        fs::rename(&writer.folder, folder(home.path(), OTHER_ID)).unwrap();
        assert_eq!(
            unlock(home.path(), OTHER_ID).err(),
            Some(LibraryError::Unreadable)
        );
    }

    #[test]
    fn reports_a_missing_or_unreadable_end_record() {
        let (home, writer) = saved_home();
        let end = writer.folder.join(END_FILE);
        damage(&end);
        let found = details(home.path());
        assert_eq!(found["ending"], json!({ "kind": "unreadableRecord" }));
        assert_eq!(found["durationMs"], 12_000);

        writer.json(END_FILE, &end_json(OTHER_ID, 3, 12_000));
        let found = details(home.path());
        assert_eq!(found["ending"], json!({ "kind": "unreadableRecord" }));

        fs::remove_file(&end).unwrap();
        let found = details(home.path());
        assert_eq!(found["ending"], json!({ "kind": "noRecord" }));
        assert_eq!(found["playable"], true);
    }

    #[test]
    fn missing_parts_keep_their_place_and_are_counted() {
        let (home, writer) = saved_home();
        fs::remove_file(writer.folder.join(audio_file(1))).unwrap();
        let visit = unlock(home.path(), ID).unwrap();
        assert_eq!(visit.details().missing_parts, 1);
        assert_eq!(visit.details().duration_ms, 12_000);
        assert_eq!(visit.read_from(0), None);
        assert_eq!(visit.next_present(0), 5000);
        assert_eq!(visit.read_from(5000).unwrap(), speech(12_000)[5000..10_000]);
        drop(visit);

        // The end record still counts parts that are gone from the end.
        fs::remove_file(writer.folder.join(audio_file(3))).unwrap();
        let visit = unlock(home.path(), ID).unwrap();
        assert_eq!(visit.details().missing_parts, 2);
        assert_eq!(visit.details().duration_ms, 12_000);
        assert_eq!(visit.next_present(10_000), 12_000);
        drop(visit);

        fs::remove_file(writer.folder.join(audio_file(2))).unwrap();
        let found = details(home.path());
        assert_eq!(
            (&found["missingParts"], &found["playable"]),
            (&json!(3), &json!(false))
        );
    }

    #[test]
    fn refuses_audio_that_is_damaged_or_does_not_fit_its_place() {
        let (home, writer) = saved_home();
        let second = audio_file(2);
        let stereo = {
            let mut bytes = wav(RATE, &speech(5000));
            bytes[22] = 2;
            bytes
        };
        for wrong in [
            wav(RATE, &speech(4999)),
            wav(RATE, &speech(5001)),
            wav(RATE, &[]),
            wav(2 * RATE, &speech(5000)),
            wav(RATE, &speech(5000))[..5000].to_vec(),
            stereo,
            b"not a WAV file".to_vec(),
        ] {
            writer.write(&second, &wrong);
            let visit = unlock(home.path(), ID).unwrap();
            assert_eq!(visit.read_from(5000), None);
            assert_eq!(visit.read_from(0).unwrap(), speech(5000));
        }

        writer.write(&second, &wav(RATE, &speech(5000)));
        let visit = unlock(home.path(), ID).unwrap();
        assert!(visit.read_from(5000).is_some());
        damage(&writer.folder.join(&second));
        assert_eq!(visit.read_from(5000), None);
        let oversized = File::options()
            .write(true)
            .open(writer.folder.join(&second));
        oversized.unwrap().set_len(MAX_AUDIO_BYTES + 1).unwrap();
        assert_eq!(visit.read_from(5000), None);
    }

    #[test]
    fn reports_audio_that_disagrees_with_the_end_record() {
        let (home, writer) = saved_home();
        assert_eq!(details(home.path())["mismatched"], false);
        for end in [end_json(ID, 2, 10_000), end_json(ID, 3, 11_000)] {
            writer.json(END_FILE, &end);
            let found = details(home.path());
            assert_eq!(
                (&found["mismatched"], &found["durationMs"]),
                (&json!(true), &json!(12_000))
            );
        }
    }

    #[test]
    fn refuses_to_delete_a_replacement_at_the_same_path() {
        let (home, writer) = saved_home();
        let key = writer.folder.join(KEY_FILE);
        let moved = home.path().join("moved.age");
        let original = fs::read(&key).unwrap();
        let before = walk(&writer.folder);
        let visit = unlock(home.path(), ID).unwrap();
        fs::rename(&key, &moved).unwrap();
        fs::write(&key, &original).unwrap();

        assert_eq!(visit.lock().delete(), Err(LibraryError::UnsafeLocation));
        assert_eq!(walk(&writer.folder), before);
        assert_eq!(fs::read(moved).unwrap(), original);
    }

    #[test]
    fn replaces_a_transcript_and_a_leftover_partial_file() {
        let (home, writer) = saved_home();
        let visit = unlock(home.path(), ID).unwrap();
        assert_eq!(visit.transcript(), SavedTranscript::None);
        let partial = writer.folder.join("transcript.age.partial");
        fs::write(&partial, "cut").unwrap();
        let mut transcript = synthetic_transcript();
        visit.save_transcript(&transcript).unwrap();
        assert_eq!(visit.transcript(), transcript.clone().into());
        transcript.entries.pop();
        visit.save_transcript(&transcript).unwrap();
        assert!(!partial.exists());
        drop(visit);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let file = fs::metadata(writer.folder.join(TRANSCRIPT_FILE)).unwrap();
            assert_eq!(file.permissions().mode() & 0o777, 0o600);
        }
        let visit = unlock(home.path(), ID).unwrap();
        assert_eq!(visit.transcript(), transcript.into());
        visit.lock().delete().unwrap();
        assert!(!writer.folder.exists());
    }

    #[test]
    fn a_failed_save_keeps_the_earlier_transcript_and_the_audio() {
        let (home, writer) = saved_home();
        let visit = unlock(home.path(), ID).unwrap();
        let mut transcript = synthetic_transcript();
        visit.save_transcript(&transcript).unwrap();
        let before = files(&writer.folder);
        transcript.entries.clear();
        for stage in [Stage::PartialWrite, Stage::FileSync, Stage::Rename] {
            let fault = Fault::new(0, stage, Effect::FailOnce(io::ErrorKind::Other));
            fault.install();
            let saved = visit.save_transcript(&transcript);
            assert_eq!(saved, Err(LibraryError::Storage), "{stage:?}");
            assert_eq!(fault.hits(), 1);
            assert!(files(&writer.folder) == before, "{stage:?}");
        }
        visit.save_transcript(&transcript).unwrap();
    }

    #[test]
    fn a_folder_sync_error_after_replacement_leaves_the_new_transcript_readable() {
        let (home, writer) = saved_home();
        let visit = unlock(home.path(), ID).unwrap();
        let mut transcript = synthetic_transcript();
        visit.save_transcript(&transcript).unwrap();
        transcript.entries.pop();
        let fault = Fault::new(0, Stage::FolderSync, Effect::FailOnce(io::ErrorKind::Other));
        fault.install();
        assert_eq!(
            visit.save_transcript(&transcript),
            Err(LibraryError::Storage)
        );
        assert_eq!(fault.hits(), 1);
        drop(visit);
        let reopened = unlock(home.path(), ID).unwrap();
        assert_eq!(reopened.transcript(), transcript.into());
        assert!(!writer.folder.join("transcript.age.partial").exists());
    }

    #[test]
    fn refuses_to_save_into_a_replaced_folder_or_over_a_link() {
        let (home, writer) = saved_home();
        let key = writer.folder.join(KEY_FILE);
        let original = fs::read(&key).unwrap();
        let before = files(&writer.folder);
        let visit = unlock(home.path(), ID).unwrap();
        fs::rename(&key, home.path().join("moved.age")).unwrap();
        fs::write(&key, original).unwrap();
        let refused = Err(LibraryError::UnsafeLocation);
        assert_eq!(visit.save_transcript(&synthetic_transcript()), refused);
        assert!(files(&writer.folder) == before);

        #[cfg(unix)]
        for name in ["transcript.age", "transcript.age.partial"] {
            let (home, writer) = saved_home();
            let visit = unlock(home.path(), ID).unwrap();
            let target = home.path().join("elsewhere");
            fs::write(&target, "mine").unwrap();
            std::os::unix::fs::symlink(&target, writer.folder.join(name)).unwrap();
            let before = walk(home.path());
            assert_eq!(visit.save_transcript(&synthetic_transcript()), refused);
            assert_eq!(walk(home.path()), before, "{name}");
        }
    }

    #[test]
    fn a_bad_transcript_does_not_block_the_recording_or_its_deletion() {
        let bad: [fn(&Writer); 5] = [
            |writer| writer.json(TRANSCRIPT_FILE, &transcript_json(OTHER_ID)),
            |writer| {
                let mut newer = transcript_json(ID);
                newer["version"] = json!(3);
                writer.json(TRANSCRIPT_FILE, &newer);
            },
            |writer| {
                writer.json(TRANSCRIPT_FILE, &transcript_json(ID));
                damage(&writer.folder.join(TRANSCRIPT_FILE));
            },
            |writer| fs::write(writer.folder.join(TRANSCRIPT_FILE), "").unwrap(),
            |writer| {
                writer.json(TRANSCRIPT_FILE, &transcript_json(ID));
                let file = File::options()
                    .write(true)
                    .open(writer.folder.join(TRANSCRIPT_FILE));
                file.unwrap().set_len(MAX_TRANSCRIPT_BYTES + 1).unwrap();
            },
        ];
        for (index, spoil) in bad.iter().enumerate() {
            let (home, writer) = saved_home();
            spoil(&writer);
            let visit = unlock(home.path(), ID).unwrap();
            assert_eq!(visit.transcript(), SavedTranscript::Unreadable, "{index}");
            assert_eq!(visit.read_from(0).unwrap(), speech(5000));
            visit.lock().delete().unwrap();
            assert!(!writer.folder.exists(), "{index}");
        }
    }

    #[test]
    fn a_transcript_opens_even_if_all_audio_is_gone() {
        let (home, writer) = saved_home();
        writer.json(TRANSCRIPT_FILE, &transcript_json(ID));
        for number in 1..=3 {
            fs::remove_file(writer.folder.join(audio_file(number))).unwrap();
        }
        let visit = unlock(home.path(), ID).unwrap();
        assert!(!visit.details().playable);
        assert_eq!(visit.transcript(), synthetic_transcript().into());
    }

    #[test]
    fn deletes_one_visit_and_its_leftovers_only() {
        let (home, writer) = saved_home();
        save(home.path(), OTHER_ID);
        let visits = writer.folder.parent().unwrap();
        fs::write(visits.join("notes.txt"), "mine").unwrap();
        fs::write(home.path().join("Patient Side Scribe/notes.txt"), "mine").unwrap();
        fs::create_dir(visits.join("c2a9f4d7-1e38-4b6a-8f05-7d2b9e64c310")).unwrap();
        let mut expected = walk(home.path());
        expected.retain(|(path, _)| !path.starts_with(&writer.folder));

        fs::write(writer.folder.join("audio-000004.wav.age.partial"), "cut").unwrap();
        fs::write(writer.folder.join(".DS_Store"), "view").unwrap();
        unlock(home.path(), ID).unwrap().lock().delete().unwrap();
        assert_eq!(walk(home.path()), expected);
    }

    #[test]
    fn deletes_nothing_when_the_folder_holds_anything_else() {
        let (home, writer) = saved_home();
        let refuses = |what: &str| {
            let before = walk(home.path());
            let result = unlock(home.path(), ID).unwrap().lock().delete();
            assert_eq!(result, Err(LibraryError::UnexpectedItems), "{what}");
            assert_eq!(walk(home.path()), before, "{what}");
        };

        for name in [
            "notes.txt",
            "audio-1.wav.age",
            "audio-000000.wav.age",
            "key.age.partial.partial",
            "transcript.age.bak",
            "transcript-1.age",
            "transcript.json",
        ] {
            let path = writer.folder.join(name);
            fs::write(&path, "mine").unwrap();
            refuses(name);
            fs::remove_file(path).unwrap();
        }
        let folder = writer.folder.join("audio-000004.wav.age");
        fs::create_dir(&folder).unwrap();
        refuses("folder");
        fs::remove_dir(&folder).unwrap();

        #[cfg(unix)]
        {
            let target = home.path().join("elsewhere");
            fs::write(&target, "mine").unwrap();
            std::os::unix::fs::symlink(&target, &folder).unwrap();
            refuses("link");
        }
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_at_every_level() {
        use std::os::unix::fs::symlink;

        for level in [
            "Patient Side Scribe".to_string(),
            "Patient Side Scribe/visits".to_string(),
            format!("Patient Side Scribe/visits/{ID}"),
            format!("Patient Side Scribe/visits/{ID}/key.age"),
            format!("Patient Side Scribe/visits/{ID}/visit.age"),
        ] {
            let (home, _) = saved_home();
            let visit = unlock(home.path(), ID).unwrap();
            let elsewhere = tempdir().unwrap();
            let link = home.path().join(&level);
            let target = elsewhere.path().join("target");
            fs::rename(&link, &target).unwrap();
            symlink(&target, &link).unwrap();
            let before = walk(elsewhere.path());

            // Also when the link appears after the visit was unlocked.
            assert!(visit.lock().delete().is_err(), "{level}");
            assert_eq!(
                unlock(home.path(), ID).err(),
                Some(LibraryError::UnsafeLocation),
                "{level}"
            );
            let listed = list(home.path(), &[]);
            assert!(
                listed
                    .as_ref()
                    .is_err_and(|e| *e == LibraryError::UnsafeLocation)
                    || level.ends_with(".age")
                    || listed.is_ok_and(|l| l.visits.is_empty() && l.skipped == 1),
                "{level}"
            );
            assert_eq!(walk(elsewhere.path()), before, "{level}");
        }
    }

    /// Writes synthetic visits for a manual check of the real app. Run it with
    /// `SYNTHETIC_HOME` set to an empty folder, then start the app with `HOME`
    /// set to the same folder.
    #[test]
    #[ignore = "writes files for a manual check"]
    fn write_synthetic_visits_for_a_manual_check() {
        let home = PathBuf::from(std::env::var_os("SYNTHETIC_HOME").unwrap());
        LIBRARY.install(&home);
        // A quiet 440 Hz tone, about -40 dBFS.
        const RATE: usize = 48_000;
        let tone = |seconds: usize| -> Vec<i16> {
            (0..seconds * RATE)
                .map(|n| {
                    let turns = n as f64 * 440.0 / RATE as f64;
                    ((turns * std::f64::consts::TAU).sin() * 330.0) as i16
                })
                .collect()
        };
        let save = |seconds: usize, end: Option<Option<Interruption>>| {
            let mut visit =
                VisitFolder::create(&home, &LIBRARY.identity.to_public(), &confirmed_receipt())
                    .unwrap();
            for part in tone(seconds).chunks(SEGMENT_SECONDS * RATE) {
                visit.write_segment(RATE as u32, part).unwrap();
            }
            if let Some(interruption) = end {
                let duration_ms = seconds as u64 * 1000;
                visit
                    .finish(Summary {
                        interruption,
                        duration_ms,
                        possible_gaps: 0,
                    })
                    .unwrap();
            }
            visit.path().to_path_buf()
        };
        save(12, None);
        let damaged = save(17, Some(None));
        damage(&damaged.join(audio_file(2)));
        save(8, Some(Some(Interruption::DeviceLost)));
        save(64, Some(None));
    }
}
