//! One encrypted folder per recording, under a random ID.
//!
//! - `key.age` holds the visit's own age identity, locked with the passphrase.
//! - `visit.age` holds the profile, visit, and consent record.
//! - `audio-000001.wav.age` and so on each hold a complete WAV file.
//! - `end.age` says how the recording ended. It is missing after a crash.
//!
//! Everything except `key.age` is encrypted to that identity's public half, so
//! recording needs neither the passphrase nor the secret key in memory. Files
//! are written once and never changed.

use std::{
    fs::{self, File},
    io::Cursor,
    path::{Path, PathBuf},
};

use age::{
    pq,
    secrecy::{ExposeSecret, SecretString},
};
use serde::Serialize;

use crate::{
    consent::{random_id, ConsentReceipt},
    private_files::{
        create_folder, create_folders, encrypt_with_passphrase, write_new, PathError, VISITS,
    },
    recording::Interruption,
};

const VERSION: u32 = 1;

/// The one patient profile this version supports.
const PROFILE_ID: &str = "0f6d1b52-93c7-4d0e-8a41-5e7c2f9b6d38";

const KEY_FILE: &str = "key.age";
const VISIT_FILE: &str = "visit.age";
const END_FILE: &str = "end.age";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VisitRecord<'a> {
    format: &'static str,
    version: u32,
    profile_id: &'static str,
    visit_id: &'a str,
    consent: ConsentRecord,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConsentRecord {
    confirmed_at_unix_ms: u64,
    prompt_version: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EndRecord<'a> {
    format: &'static str,
    version: u32,
    visit_id: &'a str,
    segments: u32,
    #[serde(flatten)]
    summary: &'a Summary,
}

#[derive(Debug, Serialize)]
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
}

impl VisitFolder {
    /// Saves the key and the consent record before any audio exists.
    pub fn create(
        home: &Path,
        passphrase: SecretString,
        consent: &ConsentReceipt,
    ) -> Result<Self, PathError> {
        let id = random_id().map_err(|_| PathError::Storage)?;
        let identity = pq::Identity::generate();
        let key = SecretString::from(format!(
            "# Patient Side Scribe visit key\n{}\n",
            identity.to_string().expose_secret()
        ));
        let locked_key = encrypt_with_passphrase(passphrase, key.expose_secret().as_bytes())
            .map_err(|_| PathError::Storage)?;

        let path = create_folders(home, &VISITS)?.join(&id);
        create_folder(&path)?;
        let folder = Self {
            path,
            id,
            recipient: identity.to_public(),
            segments: 0,
        };
        let saved = folder.write(KEY_FILE, &locked_key).and_then(|()| {
            folder.write_json(
                VISIT_FILE,
                &VisitRecord {
                    format: "patient-side-scribe-visit",
                    version: VERSION,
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

    pub fn write_segment(&mut self, sample_rate: u32, samples: &[i16]) -> Result<(), PathError> {
        let wav = wav(sample_rate, samples).map_err(|_| PathError::Storage)?;
        self.write_encrypted(&format!("audio-{:06}.wav.age", self.segments + 1), &wav)?;
        self.segments += 1;
        Ok(())
    }

    pub fn finish(&self, summary: &Summary) -> Result<(), PathError> {
        self.write_json(
            END_FILE,
            &EndRecord {
                format: "patient-side-scribe-recording-end",
                version: VERSION,
                visit_id: &self.id,
                segments: self.segments,
                summary,
            },
        )
    }

    /// Removes a folder that never received audio. Leaves anything else that
    /// someone put there.
    pub fn discard(self) {
        for file in [KEY_FILE, VISIT_FILE] {
            let _ = fs::remove_file(self.path.join(file));
        }
        let _ = fs::remove_dir(&self.path);
    }

    fn write_json(&self, name: &str, record: &impl Serialize) -> Result<(), PathError> {
        let json = serde_json::to_vec(record).map_err(|_| PathError::Storage)?;
        self.write_encrypted(name, &json)
    }

    fn write_encrypted(&self, name: &str, plaintext: &[u8]) -> Result<(), PathError> {
        let ciphertext =
            age::encrypt(&self.recipient, plaintext).map_err(|_| PathError::Storage)?;
        self.write(name, &ciphertext)
    }

    /// A file gets its final name only once it is complete and on disk.
    fn write(&self, name: &str, ciphertext: &[u8]) -> Result<(), PathError> {
        let partial = self.path.join(format!("{name}.partial"));
        write_new(&partial, ciphertext)?;
        fs::rename(&partial, self.path.join(name))?;
        #[cfg(unix)]
        File::open(&self.path)?.sync_all()?;
        Ok(())
    }
}

fn wav(sample_rate: u32, samples: &[i16]) -> hound::Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::with_capacity(44 + samples.len() * 2));
    let mut writer = hound::WavWriter::new(&mut bytes, spec)?;
    for sample in samples {
        writer.write_sample(*sample)?;
    }
    writer.finalize()?;
    Ok(bytes.into_inner())
}
