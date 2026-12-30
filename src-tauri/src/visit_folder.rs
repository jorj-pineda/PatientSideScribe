//! One encrypted folder per recording, under a random ID.
//!
//! - `key.age` holds the visit's own age identity, locked with the library's
//!   public key. In versions 1 and 2 it was locked with a passphrase instead.
//! - `visit.age` holds the profile, visit, and consent record.
//! - `audio-000001.wav.age` and so on each hold a complete WAV file.
//! - `end.age` says how the recording ended. It is missing after a crash.
//! - `transcript.age` holds the latest transcript, if there is one.
//!
//! Everything except `key.age` is encrypted to that identity's public half, so
//! recording keeps no secret in memory once `key.age` is written. Files
//! are written once and never changed, except that a new transcript replaces
//! the one before it.
//!
//! Whoever records or opens a visit holds an exclusive lock on its `key.age`.
//! The operating system drops the lock if the app crashes.

use std::{
    fs::{self, File},
    io::{self, Cursor},
    path::{Path, PathBuf},
};

use age::{
    pq,
    secrecy::{ExposeSecret, SecretString},
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
use crate::faults;
use crate::{
    consent::{random_id, ConsentReceipt},
    private_files::{create_folder, create_folders, write_new, ChangeLock, PathError, VISITS},
    recording::Interruption,
};

pub const VISIT_VERSION: u32 = 3;
pub const END_VERSION: u32 = 1;

/// The one patient profile this version supports.
pub const PROFILE_ID: &str = "0f6d1b52-93c7-4d0e-8a41-5e7c2f9b6d38";

pub const VISIT_FORMAT: &str = "patient-side-scribe-visit";
pub const END_FORMAT: &str = "patient-side-scribe-recording-end";

pub const KEY_FILE: &str = "key.age";
pub const VISIT_FILE: &str = "visit.age";
pub const END_FILE: &str = "end.age";
pub const TRANSCRIPT_FILE: &str = "transcript.age";
pub const PARTIAL_SUFFIX: &str = ".partial";

/// Every audio file except the last holds exactly this much. A crash can lose
/// the segment in progress and any samples still queued.
pub const SEGMENT_SECONDS: usize = 5;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisitRecord<'a> {
    pub format: &'a str,
    pub version: u32,
    pub profile_id: &'a str,
    pub visit_id: &'a str,
    pub consent: ConsentRecord<'a>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConsentRecord<'a> {
    pub confirmed_at_unix_ms: u64,
    pub prompt_version: &'a str,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndRecord<'a> {
    pub format: &'a str,
    pub version: u32,
    pub visit_id: &'a str,
    pub segments: u32,
    #[serde(flatten)]
    pub summary: Summary,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// `None` when the patient stopped the recording.
    pub interruption: Option<Interruption>,
    pub duration_ms: u64,
    pub possible_gaps: u32,
}

pub struct VisitFolder {
    path: PathBuf,
    id: String,
    recipient: pq::Recipient,
    segments: u32,
    published_samples: u64,
    /// Keeps the library, in this app or a second copy of it, away from the
    /// visit while it is being recorded.
    lock: Option<File>,
}

impl VisitFolder {
    /// Saves the key and the consent record before any audio exists.
    pub fn create(
        home: &Path,
        library: &pq::Recipient,
        consent: &ConsentReceipt,
    ) -> Result<Self, PathError> {
        let id = random_id().map_err(|_| PathError::Storage)?;
        let identity = pq::Identity::generate();
        let key = SecretString::from(format!(
            "# Patient Side Scribe visit key\n{}\n",
            identity.to_string().expose_secret()
        ));
        let locked_key = age::encrypt(library, key.expose_secret().as_bytes())
            .map_err(|_| PathError::Storage)?;

        // Until the key file is locked below, nothing else protects the folder.
        let _change = ChangeLock::acquire(home)?.ok_or(PathError::Storage)?;
        let path = create_folders(home, &VISITS)?.join(&id);
        create_folder(&path)?;
        let mut folder = Self {
            path,
            id,
            recipient: identity.to_public(),
            segments: 0,
            published_samples: 0,
            lock: None,
        };
        let saved = publish(&folder.path, KEY_FILE, &locked_key, Existing::Keep).and_then(|()| {
            sync_folder(&folder.path)?;
            let key = File::open(folder.path.join(KEY_FILE))?;
            key.try_lock().map_err(|_| PathError::Storage)?;
            folder.lock = Some(key);
            folder.write_json(
                VISIT_FILE,
                &VisitRecord {
                    format: VISIT_FORMAT,
                    version: VISIT_VERSION,
                    profile_id: PROFILE_ID,
                    visit_id: &folder.id,
                    consent: ConsentRecord {
                        confirmed_at_unix_ms: consent.confirmed_at_unix_ms(),
                        prompt_version: consent.prompt_version(),
                    },
                },
            )
        });
        match saved {
            Ok(()) => Ok(folder),
            Err(error) => {
                folder.discard();
                Err(error)
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn has_audio(&self) -> bool {
        self.segments > 0
    }

    pub fn published_samples(&self) -> u64 {
        self.published_samples
    }

    pub fn write_segment(&mut self, sample_rate: u32, samples: &[i16]) -> Result<(), PathError> {
        let number = self.segments + 1;
        #[cfg(test)]
        faults::saving_part(number);
        let wav = numbered_wav(number, sample_rate, samples).map_err(|_| PathError::Storage)?;
        self.publish_encrypted(&audio_file(number), &wav)?;
        self.segments = number;
        self.published_samples += samples.len() as u64;
        sync_folder(&self.path)
    }

    pub fn finish(&self, summary: Summary) -> Result<(), PathError> {
        self.write_json(
            END_FILE,
            &EndRecord {
                format: END_FORMAT,
                version: END_VERSION,
                visit_id: &self.id,
                segments: self.segments,
                summary,
            },
        )
    }

    /// Removes a folder that never received audio. Leaves anything else that
    /// someone put there.
    pub fn discard(mut self) {
        self.lock = None;
        for file in [KEY_FILE, VISIT_FILE] {
            let _ = fs::remove_file(self.path.join(file));
        }
        let _ = fs::remove_dir(&self.path);
    }

    fn write_json(&self, name: &str, record: &impl Serialize) -> Result<(), PathError> {
        let json = serde_json::to_vec(record).map_err(|_| PathError::Storage)?;
        self.publish_encrypted(name, &json)?;
        sync_folder(&self.path)
    }

    fn publish_encrypted(&self, name: &str, plaintext: &[u8]) -> Result<(), PathError> {
        let ciphertext =
            age::encrypt(&self.recipient, plaintext).map_err(|_| PathError::Storage)?;
        publish(&self.path, name, &ciphertext, Existing::Keep)
    }
}

/// What happens to a file that already has the final name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Keep,
    /// Swapped in one step, so there is always one complete file.
    Replace,
}

/// A file gets its final name only once it is complete and on disk.
pub fn publish(
    folder: &Path,
    name: &str,
    ciphertext: &[u8],
    existing: Existing,
) -> Result<(), PathError> {
    publish_checked(folder, name, ciphertext, existing, |_| Ok(()))
}

/// Like `publish`, but `check` sees the complete file first. If it refuses, the
/// final name does not change.
pub fn publish_checked(
    folder: &Path,
    name: &str,
    ciphertext: &[u8],
    existing: Existing,
    check: impl FnOnce(&Path) -> Result<(), PathError>,
) -> Result<(), PathError> {
    #[cfg(windows)]
    let folder = &folder.canonicalize()?;
    let partial = folder.join(format!("{name}{PARTIAL_SUFFIX}"));
    write_new(&partial, ciphertext)?;
    let published =
        check(&partial).and_then(|()| Ok(rename(&partial, &folder.join(name), existing)?));
    if published.is_err() {
        let _ = fs::remove_file(&partial);
    }
    published
}

pub fn sync_folder(_folder: &Path) -> Result<(), PathError> {
    #[cfg(test)]
    faults::check(faults::Stage::FolderSync)?;
    #[cfg(unix)]
    File::open(_folder)?.sync_all()?;
    Ok(())
}

fn rename(from: &Path, to: &Path, existing: Existing) -> io::Result<()> {
    #[cfg(test)]
    faults::check(faults::Stage::Rename)?;
    #[cfg(not(any(windows, target_vendor = "apple")))]
    {
        let _ = existing;
        fs::rename(from, to)
    }
    #[cfg(target_vendor = "apple")]
    {
        use std::{ffi::CString, os::unix::ffi::OsStrExt};

        if existing == Existing::Replace {
            return fs::rename(from, to);
        }
        let from = CString::new(from.as_os_str().as_bytes())?;
        let to = CString::new(to.as_os_str().as_bytes())?;
        // SAFETY: Both paths are NUL-terminated and live through the call.
        if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };

        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        let from = wide(from);
        let to = wide(to);
        let flags = match existing {
            Existing::Keep => MOVEFILE_WRITE_THROUGH,
            Existing::Replace => MOVEFILE_WRITE_THROUGH | MOVEFILE_REPLACE_EXISTING,
        };
        // SAFETY: Both NUL-terminated UTF-16 buffers live through the call.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

/// Audio files count up from 1.
pub fn audio_file(number: u32) -> String {
    format!("audio-{number:06}.wav.age")
}

/// Version 2 puts the segment number in the first chunk after the RIFF/WAVE header.
const FIRST_CHUNK: usize = 12;

fn segment_chunk(number: u32) -> [u8; 12] {
    let mut chunk = [0; 12];
    chunk[..4].copy_from_slice(b"pssn");
    chunk[4..8].copy_from_slice(&4_u32.to_le_bytes());
    chunk[8..].copy_from_slice(&number.to_le_bytes());
    chunk
}

pub fn has_segment_number(wav: &[u8], number: u32) -> bool {
    wav.get(FIRST_CHUNK..)
        .is_some_and(|chunks| chunks.starts_with(&segment_chunk(number)))
}

pub fn numbered_wav(number: u32, sample_rate: u32, samples: &[i16]) -> hound::Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::with_capacity(44 + 12 + samples.len() * 2));
    let mut writer = hound::WavWriter::new(&mut bytes, spec)?;
    for sample in samples {
        writer.write_sample(*sample)?;
    }
    writer.finalize()?;
    let mut wav = bytes.into_inner();
    wav.splice(FIRST_CHUNK..FIRST_CHUNK, segment_chunk(number));
    let riff_size = u32::try_from(wav.len() - 8)
        .map_err(|_| hound::Error::FormatError("segment exceeds RIFF size limit"))?;
    wav[4..8].copy_from_slice(&riff_size.to_le_bytes());
    Ok(wav)
}
