//! Turns one unlocked visit into text on its own thread and saves it, encrypted,
//! with the visit.
//!
//! The `Job` holds the key for that one visit until the work ends, so it can go
//! on after the library locks. The thread borrows the visit for one read at a
//! time. It saves only while it holds the job's progress, so once the library
//! has stopped the `Job`, the thread has no key and writes nothing. The `Worker`
//! tells when the thread has let go of the model too.

use std::{
    iter::Peekable,
    ops::Range,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak},
    thread,
};

use serde::{Deserialize, Serialize};

use crate::{
    models::{ModelError, ModelKind, Stopper, Task},
    overlap::{Overlap, OverlapCheck},
    saved_visits::UnlockedVisit,
    speech_audio::{Part, SpeechAudio, SpeechError, SAMPLES_PER_MS, SPEECH_RATE},
    transcript_file::Transcript,
};

/// Whisper takes in 30 seconds at a time.
const WINDOW: usize = 30 * SPEECH_RATE as usize;
/// A longer run is cut at the quietest moment in the end of the window.
const CUT_RANGE: usize = 5 * SPEECH_RATE as usize;
const CUT_STEP: usize = SPEECH_RATE as usize / 10;
/// Whisper counts time in steps of 10 ms.
const SAMPLES_PER_TICK: u64 = SPEECH_RATE as u64 / 100;

/// What people spoke in the visit, whatever language the interface is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpokenLanguage {
    #[serde(rename = "en")]
    English,
    #[serde(rename = "es")]
    Spanish,
    /// English or Spanish, decided again for each window.
    #[serde(rename = "auto")]
    Auto,
}

/// Times count from the start of the visit, like positions in playback.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Entry {
    /// `text` is exactly what the model returned.
    Speech {
        start_ms: u64,
        end_ms: u64,
        text: String,
    },
    /// Missing or damaged audio. The model never sees it.
    Gap { start_ms: u64, end_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TranscriptionError {
    /// The visit is not unlocked, or was locked in the meantime.
    Locked,
    NoAudio,
    OutOfMemory,
    Failed,
    /// The text was ready, but it could not be written to the visit's folder.
    NotSaved,
    #[serde(untagged)]
    Model(ModelError),
}

impl From<ModelError> for TranscriptionError {
    fn from(error: ModelError) -> Self {
        Self::Model(error)
    }
}

impl From<SpeechError> for TranscriptionError {
    fn from(error: SpeechError) -> Self {
        match error {
            SpeechError::Locked => Self::Locked,
            SpeechError::Unreadable => Self::NoAudio,
            SpeechError::Resampler => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// Checking and loading the model.
    Loading,
    Transcribing {
        percent: u8,
    },
    /// The transcript is saved with the visit.
    Done,
    Failed {
        error: TranscriptionError,
    },
}

/// One segment, in ticks from the start of the samples it came from.
#[derive(Debug, Clone)]
pub struct Heard {
    pub start: i64,
    pub end: i64,
    pub text: String,
}

/// Remembers nothing from one call to the next.
pub trait Recognizer {
    fn recognize(
        &mut self,
        samples: &[f32],
        language: SpokenLanguage,
    ) -> Result<Vec<Heard>, TranscriptionError>;
}

/// A transcription in progress or its outcome. Dropping this stops the work.
pub struct Job {
    progress: Arc<Mutex<Progress>>,
    worker: Worker,
}

struct Progress {
    status: Status,
    /// Gone as soon as the work ends, and the key with it.
    visit: Option<Arc<UnlockedVisit>>,
}

impl Progress {
    /// Only the first ending counts.
    fn end(&mut self, status: Status) {
        if self.visit.take().is_some() {
            self.status = status;
        }
    }
}

/// The thread behind a job. A model can take a few seconds to notice that it
/// was stopped, and it keeps its memory until then.
#[derive(Clone)]
pub struct Worker {
    stopper: Stopper,
    ended: Arc<OnceLock<()>>,
}

impl Worker {
    pub fn is_stopped(&self) -> bool {
        self.stopper.is_stopped()
    }

    /// Returns once the thread holds nothing anymore.
    pub fn wait(&self) {
        self.ended.wait();
    }
}

/// Reports the end even if the thread panics or never starts.
struct ReportsEnd(Arc<OnceLock<()>>);

impl Drop for ReportsEnd {
    fn drop(&mut self) {
        let _ = self.0.set(());
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.stop(ModelError::Canceled.into());
    }
}

impl Job {
    /// Returns at once. The work holds `task` until the model is out of memory,
    /// so two recognizers are never loaded together. It also holds what
    /// `stay_awake` returns for as long as it runs.
    pub fn start<R: Recognizer, A>(
        visit: Arc<UnlockedVisit>,
        task: Task,
        language: SpokenLanguage,
        stay_awake: impl FnOnce() -> A + Send + 'static,
        load: impl FnOnce(&Task) -> Result<(R, OverlapCheck), TranscriptionError> + Send + 'static,
    ) -> Result<Self, TranscriptionError> {
        let borrowed = Arc::downgrade(&visit);
        let job = Self {
            progress: Arc::new(Mutex::new(Progress {
                status: Status::Loading,
                visit: Some(visit),
            })),
            worker: Worker {
                stopper: task.stopper(),
                ended: Arc::default(),
            },
        };
        let progress = Arc::downgrade(&job.progress);
        let run = move || {
            let awake = stay_awake();
            let work = || {
                transcribe(borrowed, &task, language, load, |percent| {
                    if let Some(progress) = progress.upgrade() {
                        let mut progress = lock(&progress);
                        if progress.visit.is_some() {
                            progress.status = Status::Transcribing { percent };
                        }
                    }
                })
            };
            let result =
                catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(TranscriptionError::Failed));
            let Some(progress) = progress.upgrade() else {
                return;
            };
            let mut progress = lock(&progress);
            let saved = result.and_then(|(entries, overlap)| {
                task.keep_going()?;
                let transcript = Transcript {
                    model: task.model(ModelKind::Speech),
                    language,
                    entries,
                    overlap,
                };
                let visit = progress.visit.as_ref();
                visit
                    .ok_or(TranscriptionError::Locked)?
                    .save_transcript(&transcript)
                    .map_err(|_| TranscriptionError::NotSaved)
            });
            // Before the interface can offer to start again.
            drop(task);
            drop(awake);
            progress.end(match saved {
                Ok(()) => Status::Done,
                Err(error) => Status::Failed { error },
            });
        };
        let ended = ReportsEnd(job.worker.ended.clone());
        thread::Builder::new()
            .name("transcription".into())
            .spawn(move || {
                let _ended = ended;
                // Drops everything it holds before `_ended`.
                run();
            })
            .map_err(|_| TranscriptionError::Failed)?;
        Ok(job)
    }

    pub fn status(&self) -> Status {
        lock(&self.progress).status
    }

    /// `None` once the work has ended.
    pub fn visit(&self) -> Option<Arc<UnlockedVisit>> {
        lock(&self.progress).visit.clone()
    }

    pub fn worker(&self) -> Worker {
        self.worker.clone()
    }

    /// Ends the work with `error`, or because of a recording if one stopped the
    /// model first. If the transcript is being saved at that moment, this waits
    /// for the write, so nothing changes in the visit's folder afterward.
    ///
    /// The key is gone once nobody holds the returned visit. If the work had
    /// already ended, this returns the outcome instead.
    pub fn stop(&self, error: TranscriptionError) -> Result<Weak<UnlockedVisit>, Status> {
        self.worker.stopper.stop(ModelError::Canceled);
        let mut progress = lock(&self.progress);
        let visit = progress.visit.as_ref().ok_or(progress.status)?;
        let visit = Arc::downgrade(visit);
        let error = match self.worker.stopper.reason() {
            Some(ModelError::Recording) => ModelError::Recording.into(),
            _ => error,
        };
        progress.end(Status::Failed { error });
        Ok(visit)
    }
}

fn lock(progress: &Mutex<Progress>) -> MutexGuard<'_, Progress> {
    progress.lock().unwrap_or_else(PoisonError::into_inner)
}

fn transcribe<R: Recognizer>(
    visit: Weak<UnlockedVisit>,
    task: &Task,
    language: SpokenLanguage,
    load: impl FnOnce(&Task) -> Result<(R, OverlapCheck), TranscriptionError>,
    report: impl Fn(u8),
) -> Result<(Vec<Entry>, Overlap), TranscriptionError> {
    let audio = SpeechAudio::new(visit)?;
    let total = audio.end().max(1);
    let (mut model, mut overlap) = load(task)?;
    report(0);
    let mut entries = Vec::new();
    for window in Windows::new(audio) {
        task.keep_going()?;
        let done = match window? {
            Window::Gap(gap) => {
                entries.push(Entry::Gap {
                    start_ms: gap.start / SAMPLES_PER_MS,
                    end_ms: gap.end / SAMPLES_PER_MS,
                });
                gap.end
            }
            Window::Audio { start, samples } => {
                let range = start..start + samples.len() as u64;
                let heard = model.recognize(&samples, language);
                // A stopped model reports an error of its own.
                task.keep_going()?;
                let spoken = heard?.into_iter().filter(|h| !h.text.trim().is_empty());
                entries.extend(spoken.map(|heard| place(heard, &range)));
                overlap.hear(start, &samples, || task.keep_going())?;
                range.end
            }
        };
        task.keep_going()?;
        report((done * 100 / total) as u8);
    }
    Ok((entries, overlap.finish()))
}

/// Whisper pads short audio, so its times can run past the real end.
fn place(heard: Heard, window: &Range<u64>) -> Entry {
    let at = |ticks: i64| {
        let offset = u64::try_from(ticks).unwrap_or(0) * SAMPLES_PER_TICK;
        (window.start + offset).min(window.end) / SAMPLES_PER_MS
    };
    let start_ms = at(heard.start);
    Entry::Speech {
        start_ms,
        end_ms: at(heard.end).max(start_ms),
        text: heard.text,
    }
}

#[derive(Debug, PartialEq)]
enum Window {
    Audio { start: u64, samples: Vec<f32> },
    Gap(Range<u64>),
}

/// Joins audio into windows of at most 30 seconds and joins neighbouring gaps.
/// No window reaches across a gap, and every sample is in exactly one window.
struct Windows<I: Iterator> {
    parts: Peekable<I>,
    start: u64,
    samples: Vec<f32>,
}

impl<I: Iterator<Item = Result<Part, SpeechError>>> Windows<I> {
    fn new(parts: I) -> Self {
        Self {
            parts: parts.peekable(),
            start: 0,
            samples: Vec::new(),
        }
    }

    fn take(&mut self, count: usize) -> Window {
        let rest = self.samples.split_off(count);
        let start = self.start;
        self.start += count as u64;
        Window::Audio {
            start,
            samples: std::mem::replace(&mut self.samples, rest),
        }
    }

    fn gap(&mut self, mut gap: Range<u64>) -> Window {
        while let Some(Ok(Part::Gap(next))) =
            self.parts.next_if(|part| matches!(part, Ok(Part::Gap(_))))
        {
            gap.end = next.end;
        }
        Window::Gap(gap)
    }
}

impl<I: Iterator<Item = Result<Part, SpeechError>>> Iterator for Windows<I> {
    type Item = Result<Window, SpeechError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.samples.len() > WINDOW {
                let cut = quietest_moment(&self.samples[..WINDOW]);
                return Some(Ok(self.take(cut)));
            }
            let ends_run = !matches!(self.parts.peek(), Some(Ok(Part::Audio { .. }) | Err(_)));
            if ends_run && !self.samples.is_empty() {
                return Some(Ok(self.take(self.samples.len())));
            }
            match self.parts.next()? {
                Ok(Part::Audio { start, samples }) => {
                    if self.samples.is_empty() {
                        self.start = start;
                    }
                    self.samples.extend(samples);
                }
                Ok(Part::Gap(gap)) => return Some(Ok(self.gap(gap))),
                Err(error) => return Some(Err(error)),
            }
        }
    }
}

/// Avoids cutting through a word. The latest of equally quiet moments wins.
fn quietest_moment(samples: &[f32]) -> usize {
    let energy = |at: &usize| -> f32 { samples[*at..at + CUT_STEP].iter().map(|s| s * s).sum() };
    // Leave at least 100 ms for Whisper even when only one extra sample follows.
    (samples.len() - CUT_RANGE..samples.len() - CUT_STEP)
        .step_by(CUT_STEP)
        .rev()
        .min_by(|a, b| energy(a).total_cmp(&energy(b)))
        .map_or(samples.len(), |at| at + CUT_STEP / 2)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SECOND: usize = SPEECH_RATE as usize;

    /// Audio in blocks of five seconds, as `SpeechAudio` yields it.
    fn blocks(start: u64, samples: &[f32]) -> Vec<Result<Part, SpeechError>> {
        let blocks = samples.chunks(5 * SECOND).enumerate();
        let part = |(index, block): (usize, &[f32])| {
            Ok(Part::Audio {
                start: start + (index * 5 * SECOND) as u64,
                samples: block.to_vec(),
            })
        };
        blocks.map(part).collect()
    }

    fn windows(parts: Vec<Result<Part, SpeechError>>) -> Vec<Window> {
        Windows::new(parts.into_iter())
            .map(Result::unwrap)
            .collect()
    }

    /// Every sample has its own value, so a lost or moved one shows.
    fn ramp(count: usize) -> Vec<f32> {
        (0..count).map(|n| 1.0 + n as f32).collect()
    }

    #[test]
    fn a_long_run_is_cut_where_it_is_quiet_and_loses_no_sample() {
        let mut run = ramp(70 * SECOND);
        // Quiet outside the range where a cut is allowed, and then inside it.
        run[10 * SECOND..11 * SECOND].fill(0.0);
        run[27 * SECOND..27 * SECOND + CUT_STEP].fill(0.0);
        let mut position = 0;
        let mut lengths = Vec::new();
        for window in windows(blocks(80_000, &run)) {
            let Window::Audio { start, samples } = window else {
                panic!("no gap was given");
            };
            assert_eq!(start, 80_000 + position as u64);
            assert!(samples == run[position..position + samples.len()]);
            position += samples.len();
            lengths.push(samples.len());
        }
        assert_eq!(position, run.len());
        assert_eq!(lengths[0], 27 * SECOND + CUT_STEP / 2);
        assert!(lengths.iter().all(|length| *length <= 30 * SECOND));
    }

    #[test]
    fn a_cut_never_leaves_a_tail_too_short_for_whisper() {
        let run = vec![0.25; WINDOW + 1];
        let chunks = windows(blocks(0, &run));
        assert_eq!(chunks.len(), 2);
        assert!(
            matches!(&chunks[1], Window::Audio { samples, .. } if samples.len() >= SECOND / 10)
        );
    }

    #[test]
    fn exactly_thirty_seconds_stay_in_one_window() {
        let run = ramp(30 * SECOND);
        assert_eq!(windows(blocks(0, &run)).len(), 1);
    }

    #[test]
    fn a_gap_ends_a_window_and_neighbouring_gaps_are_joined() {
        let run = ramp(5 * SECOND);
        let mut parts = vec![Ok(Part::Gap(0..80_000))];
        parts.extend(blocks(80_000, &run));
        parts.extend([
            Ok(Part::Gap(160_000..240_000)),
            Ok(Part::Gap(240_000..320_000)),
        ]);
        parts.extend(blocks(320_000, &run[..7]));
        let audio = |start, samples: &[f32]| Window::Audio {
            start,
            samples: samples.to_vec(),
        };
        let expected = [
            Window::Gap(0..80_000),
            audio(80_000, &run),
            Window::Gap(160_000..320_000),
            audio(320_000, &run[..7]),
        ];
        assert!(windows(parts) == expected);
    }

    #[test]
    fn a_lost_key_ends_the_windows_without_using_the_audio_before_it() {
        let mut parts = blocks(0, &ramp(SECOND));
        parts.push(Err(SpeechError::Locked));
        let mut windows = Windows::new(parts.into_iter());
        assert_eq!(windows.next(), Some(Err(SpeechError::Locked)));
    }

    #[test]
    fn times_are_absolute_and_stay_inside_the_window() {
        let window = 160_000..192_000;
        for ((start, end), (start_ms, end_ms)) in [
            ((0, 150), (10_000, 11_500)),
            ((123, 200), (11_230, 12_000)),
            // In the padding after the audio.
            ((150, 3000), (11_500, 12_000)),
            ((2500, 3000), (12_000, 12_000)),
            ((150, 100), (11_500, 11_500)),
            ((-5, i64::MAX / 200), (10_000, 12_000)),
        ] {
            let text = " Take 50 mg, not 15. ".to_string();
            let heard = Heard {
                start,
                end,
                text: text.clone(),
            };
            let expected = Entry::Speech {
                start_ms,
                end_ms,
                text,
            };
            assert_eq!(place(heard, &window), expected);
        }
    }

    #[test]
    fn the_interface_gets_the_shapes_it_expects() {
        let status = |status: Status| serde_json::to_value(status).unwrap();
        assert_eq!(status(Status::Done), json!({"state": "done"}));
        for (error, name) in [
            (TranscriptionError::NoAudio, "noAudio"),
            (TranscriptionError::NotSaved, "notSaved"),
            (ModelError::NotInstalled.into(), "notInstalled"),
        ] {
            let expected = json!({"state": "failed", "error": name});
            assert_eq!(status(Status::Failed { error }), expected);
        }
        assert_eq!(
            serde_json::from_value::<SpokenLanguage>(json!("auto")).unwrap(),
            SpokenLanguage::Auto
        );
    }
}
