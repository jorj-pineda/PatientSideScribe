//! What `transcript.age` holds: the model's own words with their times, the gaps
//! between them, where voices may overlap, and how all of it was made. The format can still change before
//! version 0.1.

use serde::{Deserialize, Serialize};

use crate::{
    models::ModelIdentity,
    overlap::Overlap,
    saved_visits::{VisitId, MAX_SEGMENTS},
    transcription::{Entry, SpokenLanguage},
    visit_folder::SEGMENT_SECONDS,
};

const FORMAT: &str = "patient-side-scribe-transcript";
/// Version 1 has no `overlap`, because nothing checked for it.
const VERSION: u32 = 2;
/// No visit can be longer than this.
const MAX_MS: u64 = MAX_SEGMENTS as u64 * SEGMENT_SECONDS as u64 * 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transcript {
    pub model: ModelIdentity,
    /// What the patient chose, not what the model detected.
    pub language: SpokenLanguage,
    pub entries: Vec<Entry>,
    pub overlap: Overlap,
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
    overlap: Option<Overlap>,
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
            overlap: Some(self.overlap.clone()),
        };
        let valid = has_valid_times(&self.entries) && fits(&self.overlap, &self.entries);
        let json = valid.then(|| serde_json::to_vec(&record));
        json?.ok()
    }

    /// `None` if this is damaged, from another version, or for another visit.
    pub fn from_json(json: &[u8], visit: &VisitId) -> Option<Self> {
        let record: Record = serde_json::from_slice(json).ok()?;
        let overlap = match (record.version, record.overlap) {
            (1, None) => Overlap::Skipped,
            (VERSION, Some(overlap)) => overlap,
            _ => return None,
        };
        let found = (record.format.as_str(), &*record.visit_id);
        let valid = found == (FORMAT, visit.as_str())
            && has_valid_times(&record.entries)
            && fits(&overlap, &record.entries);
        valid.then_some(Self {
            model: record.model,
            language: record.spoken_language,
            entries: record.entries,
            overlap,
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

/// Whether the intervals are in order, apart, and outside every gap.
fn fits(overlap: &Overlap, entries: &[Entry]) -> bool {
    let Overlap::Completed { intervals, .. } = overlap else {
        return true;
    };
    let in_order = intervals.windows(2).all(|w| w[0].end_ms < w[1].start_ms);
    in_order
        && intervals.iter().all(|interval| {
            let in_a_gap = entries.iter().any(|entry| {
                matches!(entry, Entry::Gap { start_ms, end_ms }
                    if *start_ms < interval.end_ms && interval.start_ms < *end_ms)
            });
            interval.start_ms < interval.end_ms && interval.end_ms <= MAX_MS && !in_a_gap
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
        overlap: Overlap,
    },
    Unreadable,
}

impl From<Transcript> for SavedTranscript {
    fn from(transcript: Transcript) -> Self {
        Self::Ready {
            language: transcript.language,
            entries: transcript.entries,
            overlap: transcript.overlap,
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
            "version": 2,
            "visitId": visit,
            "model": {"id": "large-v3-turbo", "sha256": "1f".repeat(32)},
            "spokenLanguage": "es",
            "entries": [
                {"kind": "speech", "startMs": 0, "endMs": 1500, "text": " No tome 50 mg."},
                {"kind": "gap", "startMs": 5000, "endMs": 10_000},
            ],
            "overlap": {
                "state": "completed",
                "model": {"id": "pyannote-segmentation-3.0", "sha256": "22".repeat(32)},
                "intervals": [
                    {"startMs": 700, "endMs": 5000},
                    {"startMs": 10_000, "endMs": 10_250},
                ],
            },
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
            json!({
                "state": "ready",
                "language": "es",
                "entries": json["entries"],
                "overlap": json["overlap"],
            })
        );
    }

    #[test]
    fn tells_apart_a_check_that_was_skipped_failed_or_found_nothing() {
        let completed = transcript_json(ID)["overlap"]["model"].clone();
        for overlap in [
            json!({"state": "skipped"}),
            json!({"state": "unavailable"}),
            json!({"state": "completed", "model": completed, "intervals": []}),
        ] {
            let mut record = transcript_json(ID);
            record["overlap"] = overlap;
            let transcript = read(&record).unwrap();
            let json = transcript.to_json(&id(ID)).unwrap();
            assert_eq!(serde_json::from_slice::<Value>(&json).unwrap(), record);
        }
    }

    #[test]
    fn a_version_1_record_reads_as_not_checked() {
        let mut record = transcript_json(ID);
        record["version"] = json!(1);
        assert_eq!(read(&record), None, "version 1 has no overlap");
        let overlap = record.as_object_mut().unwrap().remove("overlap");
        assert!(overlap.is_some());
        let transcript = read(&record).unwrap();
        assert_eq!(transcript.entries, synthetic_transcript().entries);
        assert_eq!(transcript.overlap, Overlap::Skipped);
        record["version"] = json!(2);
        assert_eq!(read(&record), None, "version 2 needs overlap");
    }

    #[test]
    fn refuses_records_it_cannot_vouch_for() {
        assert!(Transcript::from_json(b"{", &id(ID)).is_none());
        for (pointer, value) in [
            ("/format", json!("patient-side-scribe-visit")),
            ("/version", json!(3)),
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
            ("/overlap/state", json!("safe")),
            ("/overlap/model", json!({"id": "pyannote-segmentation-3.0"})),
            ("/overlap/intervals/0/startMs", json!(5000)),
            ("/overlap/intervals/0/endMs", json!(5001)),
            ("/overlap/intervals/0/startMs", json!(11_000)),
            ("/overlap/intervals/1/startMs", json!(9999)),
            ("/overlap/intervals/1/startMs", json!(5000)),
            ("/overlap/intervals/1/endMs", json!(MAX_MS + 1)),
            ("/overlap/intervals/1", json!({"startMs": 12_000})),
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
