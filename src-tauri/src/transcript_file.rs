//! What `transcript.age` holds: the model's own words with their times, the gaps
//! between them, and how they were made. The format is provisional until the
//! library has one key.

use serde::{Deserialize, Serialize};

use crate::{
    models::ModelIdentity,
    saved_visits::{VisitId, MAX_SEGMENTS},
    transcription::{Entry, SpokenLanguage},
    visit_folder::SEGMENT_SECONDS,
};

const FORMAT: &str = "patient-side-scribe-transcript";
const VERSION: u32 = 1;
/// No visit can be longer than this.
const MAX_MS: u64 = MAX_SEGMENTS as u64 * SEGMENT_SECONDS as u64 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub model: ModelIdentity,
    /// What the patient chose, not what the model detected.
    pub language: SpokenLanguage,
    pub entries: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    format: String,
    version: u32,
    visit_id: String,
    model: ModelIdentity,
    spoken_language: SpokenLanguage,
    entries: Vec<Entry>,
}

impl Transcript {
    /// `None` if `from_json` would refuse the result.
    pub fn to_json(&self, visit: &VisitId) -> Option<Vec<u8>> {
        let record = Record {
            format: FORMAT.into(),
            version: VERSION,
            visit_id: visit.as_str().into(),
            model: self.model.clone(),
            spoken_language: self.language,
            entries: self.entries.clone(),
        };
        let json = has_valid_times(&record.entries).then(|| serde_json::to_vec(&record));
        json?.ok()
    }

    /// `None` if this is damaged, from another version, or for another visit.
    pub fn from_json(json: &[u8], visit: &VisitId) -> Option<Self> {
        let record: Record = serde_json::from_slice(json).ok()?;
        let found = (record.format.as_str(), record.version, &*record.visit_id);
        let valid = found == (FORMAT, VERSION, visit.as_str()) && has_valid_times(&record.entries);
        valid.then_some(Self {
            model: record.model,
            language: record.spoken_language,
            entries: record.entries,
        })
    }
}

/// Does not compare times with the audio, because audio files can go missing.
fn has_valid_times(entries: &[Entry]) -> bool {
    entries.iter().all(|entry| {
        let (Entry::Speech {
            start_ms, end_ms, ..
        }
        | Entry::Gap { start_ms, end_ms }) = entry;
        start_ms <= end_ms && *end_ms <= MAX_MS
    })
}

/// What the interface gets to see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum SavedTranscript {
    None,
    Ready {
        language: SpokenLanguage,
        entries: Vec<Entry>,
    },
    Unreadable,
}

impl From<Transcript> for SavedTranscript {
    fn from(transcript: Transcript) -> Self {
        Self::Ready {
            language: transcript.language,
            entries: transcript.entries,
        }
    }
}

#[cfg(test)]
pub mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::saved_visits::synthetic::{id, ID, OTHER_ID};

    pub fn transcript_json(visit: &str) -> Value {
        json!({
            "format": "patient-side-scribe-transcript",
            "version": 1,
            "visitId": visit,
            "model": {"id": "large-v3-turbo", "sha256": "1f".repeat(32)},
            "spokenLanguage": "es",
            "entries": [
                {"kind": "speech", "startMs": 0, "endMs": 1500, "text": " No tome 50 mg."},
                {"kind": "gap", "startMs": 5000, "endMs": 10_000},
            ],
        })
    }

    pub fn synthetic_transcript() -> Transcript {
        read(&transcript_json(ID)).unwrap()
    }

    fn read(json: &Value) -> Option<Transcript> {
        Transcript::from_json(json.to_string().as_bytes(), &id(ID))
    }

    #[test]
    fn keeps_every_field_in_the_documented_shape() {
        let transcript = synthetic_transcript();
        let json = transcript.to_json(&id(ID)).unwrap();
        let json: Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(json, transcript_json(ID));
        assert_eq!(
            serde_json::to_value(SavedTranscript::from(transcript)).unwrap(),
            json!({"state": "ready", "language": "es", "entries": json["entries"]})
        );
    }

    #[test]
    fn refuses_records_it_cannot_vouch_for() {
        assert!(Transcript::from_json(b"{", &id(ID)).is_none());
        for (pointer, value) in [
            ("/format", json!("patient-side-scribe-visit")),
            ("/version", json!(2)),
            ("/visitId", json!(OTHER_ID)),
            ("/model", json!({"id": "large-v3-turbo"})),
            ("/model/sha256", json!("1f")),
            ("/spokenLanguage", json!("fr")),
            ("/entries/0/startMs", json!(1501)),
            ("/entries/0/startMs", json!(-1)),
            ("/entries/0/text", json!(null)),
            ("/entries/1/endMs", json!(MAX_MS + 1)),
            ("/entries/1/kind", json!("silence")),
            (
                "/entries/1",
                json!({"kind": "gap", "startMs": 0, "endMs": 1, "text": "x"}),
            ),
        ] {
            let mut record = transcript_json(ID);
            *record.pointer_mut(pointer).unwrap() = value;
            assert_eq!(read(&record), None, "{pointer}");
        }
        let mut record = transcript_json(ID);
        record["surprise"] = json!(true);
        assert_eq!(read(&record), None);
    }

    #[test]
    fn never_writes_what_it_would_refuse_to_read() {
        let mut transcript = synthetic_transcript();
        transcript.entries.push(Entry::Gap {
            start_ms: 2,
            end_ms: 1,
        });
        assert_eq!(transcript.to_json(&id(ID)), None);
    }
}
