//! Marks moments where voices may overlap, so the patient can listen again.
//!
//! This is optional and never decides whether a transcript is saved. It sees the
//! audio that Whisper sees, on the same thread, and changes none of the text. A
//! moment without a mark was not proven to be right.

use std::{
    ops::Range,
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
};

use serde::{Deserialize, Serialize};
use tract_onnx::prelude::*;

use crate::{
    models::{ModelError, ModelIdentity, ModelKind, Task},
    speech_audio::{SAMPLES_PER_MS, SPEECH_RATE},
};

/// The model takes in 10 seconds at a time.
const SLICE: usize = 10 * SPEECH_RATE as usize;
const STEP: usize = SLICE / 2;

/// One score for silence, three for a single voice, and three for two voices.
const CLASSES: usize = 7;
const FIRST_OVERLAP: usize = 4;
const FRAMES: usize = 589;
const FRAME_START: usize = 495;
const FRAME_STEP: usize = 270;
/// About 0.2 seconds. Anything shorter is not marked.
const FEWEST_FRAMES: usize = 12;

/// Times count from the start of the visit, like those of the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Interval {
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase", deny_unknown_fields)]
pub enum Overlap {
    /// The patient did not ask for it.
    Skipped,
    /// The patient asked for it, but it did not run to the end.
    Unavailable,
    /// Sorted intervals that do not touch each other. None does not mean that
    /// nobody spoke at the same time.
    Completed {
        model: ModelIdentity,
        intervals: Vec<Interval>,
    },
}

/// Finds overlaps in at most one slice of audio. `None` if the model failed.
type Detect = Box<dyn FnMut(&[f32]) -> Option<Vec<Range<usize>>>>;

pub enum OverlapCheck {
    Skipped,
    Unavailable,
    Running(Scan),
}

impl OverlapCheck {
    /// `Unavailable` if the model is missing, changed, or does not load.
    pub fn load(task: &Task, data: &Path) -> Self {
        let load = || load_model(task, data);
        match catch_unwind(AssertUnwindSafe(load)) {
            Ok(Some(detect)) => Self::running(task.model(ModelKind::Overlap), detect),
            _ => Self::Unavailable,
        }
    }

    pub fn running(model: ModelIdentity, detect: Detect) -> Self {
        Self::Running(Scan {
            detect,
            model,
            audio: Vec::new(),
            end: 0,
            found: Vec::new(),
        })
    }

    /// Takes the audio in order. Fails only if `keep_going` does.
    pub fn hear(
        &mut self,
        start: u64,
        samples: &[f32],
        keep_going: impl Fn() -> Result<(), ModelError>,
    ) -> Result<(), ModelError> {
        let Self::Running(scan) = self else {
            return Ok(());
        };
        let hear = || scan.hear(start, samples, keep_going);
        match catch_unwind(AssertUnwindSafe(hear)) {
            Ok(Ok(Some(()))) => {}
            Ok(Err(stopped)) => return Err(stopped),
            Ok(Ok(None)) | Err(_) => *self = Self::Unavailable,
        }
        Ok(())
    }

    pub fn finish(self) -> Overlap {
        match self {
            Self::Skipped => Overlap::Skipped,
            Self::Unavailable => Overlap::Unavailable,
            Self::Running(scan) => Overlap::Completed {
                model: scan.model,
                intervals: merge(scan.found),
            },
        }
    }
}

pub struct Scan {
    detect: Detect,
    model: ModelIdentity,
    /// Up to one step of audio before `end`, so a voice is heard across the
    /// place where the audio was cut for Whisper.
    audio: Vec<f32>,
    end: u64,
    found: Vec<Interval>,
}

impl Scan {
    fn hear(
        &mut self,
        start: u64,
        samples: &[f32],
        keep_going: impl Fn() -> Result<(), ModelError>,
    ) -> Result<Option<()>, ModelError> {
        if start != self.end {
            // After a gap. Nothing may reach across it.
            self.audio.clear();
        }
        let first = start - self.audio.len() as u64;
        self.audio.extend_from_slice(samples);
        self.end = start + samples.len() as u64;

        let last = self.audio.len().saturating_sub(SLICE);
        for at in (0..last).step_by(STEP).chain([last]) {
            keep_going()?;
            let slice = &self.audio[at..self.audio.len().min(at + SLICE)];
            let Some(ranges) = (self.detect)(slice) else {
                return Ok(None);
            };
            let ms =
                |offset: usize| (first + (at + offset.min(slice.len())) as u64) / SAMPLES_PER_MS;
            self.found.extend(ranges.into_iter().map(|range| Interval {
                start_ms: ms(range.start),
                end_ms: ms(range.end),
            }));
        }
        self.audio.drain(..self.audio.len().saturating_sub(STEP));
        Ok(Some(()))
    }
}

/// Joins intervals that overlap or touch.
fn merge(mut intervals: Vec<Interval>) -> Vec<Interval> {
    intervals.retain(|interval| interval.start_ms < interval.end_ms);
    intervals.sort_unstable_by_key(|interval| interval.start_ms);
    intervals.dedup_by(|next, last| {
        let joined = next.start_ms <= last.end_ms;
        if joined {
            last.end_ms = last.end_ms.max(next.end_ms);
        }
        joined
    });
    intervals
}

fn load_model(task: &Task, data: &Path) -> Option<Detect> {
    let mut bytes = Vec::new();
    task.read_verified(ModelKind::Overlap, data, &mut bytes)
        .ok()?;
    // The file names its shapes "N" and "T", which do not match the fixed input.
    let model = tract_onnx::onnx()
        .with_ignore_value_info(true)
        .with_ignore_output_shapes(true)
        .model_for_read(&mut &bytes[..])
        .and_then(|model| model.with_input_fact(0, f32::fact([1, 1, SLICE]).into()))
        .and_then(|model| model.into_optimized())
        .and_then(|model| model.into_runnable())
        .ok()?;
    Some(Box::new(move |samples| {
        let mut input = samples.to_vec();
        input.resize(SLICE, 0.0);
        let input = Tensor::from_shape(&[1, 1, SLICE], &input).ok()?;
        let output = model.run(tvec!(input.into())).ok()?;
        let scores = output.first()?.to_plain_array_view::<f32>().ok()?;
        if scores.shape() != [1, FRAMES, CLASSES] {
            return None;
        }
        overlaps(scores.as_slice()?, samples.len())
    }))
}

/// `scores` holds the logarithm of each class's probability, frame by frame.
/// Frames past `length` heard only padding.
fn overlaps(scores: &[f32], length: usize) -> Option<Vec<Range<usize>>> {
    let mut ranges = Vec::new();
    let mut frames = 0;
    let mut position = FRAME_START;
    for frame in scores.as_chunks::<CLASSES>().0 {
        let chance = |classes: &[f32]| classes.iter().map(|score| score.exp()).sum::<f32>();
        // Also false for NaN.
        let is_valid = (chance(frame) - 1.0).abs() < 1e-3;
        if !is_valid {
            return None;
        }
        if position < length && chance(&frame[FIRST_OVERLAP..]) >= 0.5 {
            frames += 1;
        } else {
            ranges.push(position - frames * FRAME_STEP..position);
            frames = 0;
        }
        position += FRAME_STEP;
    }
    ranges.push(position - frames * FRAME_STEP..position);
    ranges.retain(|range| range.len() >= FEWEST_FRAMES * FRAME_STEP);
    for range in &mut ranges {
        range.end = range.end.min(length);
    }
    Some(ranges)
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use std::{cell::RefCell, env, path::PathBuf, rc::Rc, time::Instant};

    use tempfile::tempdir;

    use super::*;
    use crate::models::ModelStore;

    const SECOND: usize = SPEECH_RATE as usize;

    fn identity() -> ModelIdentity {
        let store = ModelStore::pinned().unwrap();
        let task = store.begin(|| false).unwrap();
        task.model(ModelKind::Overlap)
    }

    fn interval(start_ms: u64, end_ms: u64) -> Interval {
        Interval { start_ms, end_ms }
    }

    /// Marks every run of samples above zero.
    fn loud(samples: &[f32]) -> Option<Vec<Range<usize>>> {
        let mut ranges = Vec::new();
        let mut at = 0;
        for run in samples.chunk_by(|a, b| (*a > 0.0) == (*b > 0.0)) {
            if run[0] > 0.0 {
                ranges.push(at..at + run.len());
            }
            at += run.len();
        }
        Some(ranges)
    }

    fn found(check: OverlapCheck) -> Vec<Interval> {
        match check.finish() {
            Overlap::Completed { intervals, .. } => intervals,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn covers_all_audio_in_slices_and_joins_what_two_of_them_found() {
        let slices = Rc::new(RefCell::new(Vec::new()));
        let seen = slices.clone();
        let detect = move |samples: &[f32]| {
            seen.borrow_mut().push(samples.len());
            loud(samples)
        };
        let mut check = OverlapCheck::running(identity(), Box::new(detect));
        let mut audio = vec![0.0; 47 * SECOND];
        audio[9 * SECOND..12 * SECOND].fill(1.0);
        // Across the place where the audio is cut below.
        audio[27 * SECOND..29 * SECOND].fill(1.0);
        audio[46 * SECOND..].fill(1.0);
        let (one, two) = audio.split_at(28 * SECOND);
        check.hear(0, one, || Ok(())).unwrap();
        check.hear(one.len() as u64, two, || Ok(())).unwrap();
        assert_eq!(
            found(check),
            [
                interval(9000, 12_000),
                interval(27_000, 29_000),
                interval(46_000, 47_000)
            ]
        );
        assert!(slices.borrow().iter().all(|length| *length == SLICE));
        // 0, 5, 10, 15, and 18. Then 23, 28, 33, and 37.
        assert_eq!(slices.borrow().len(), 9);
    }

    #[test]
    fn nothing_reaches_across_a_gap_or_past_the_end() {
        // Claims the padding too.
        let detect = |_: &[f32]| Some(vec![0..SLICE]);
        let mut check = OverlapCheck::running(identity(), Box::new(detect));
        let audio = vec![0.0; 3 * SECOND];
        check.hear(0, &audio, || Ok(())).unwrap();
        check.hear(8 * SECOND as u64, &audio, || Ok(())).unwrap();
        assert_eq!(found(check), [interval(0, 3000), interval(8000, 11_000)]);
    }

    #[test]
    fn a_failure_or_a_panic_gives_up_and_a_stop_does_not() {
        let failures: [Detect; 2] = [Box::new(|_| None), Box::new(|_| panic!("synthetic"))];
        for detect in failures {
            let mut check = OverlapCheck::running(identity(), detect);
            for start in [0, SECOND as u64] {
                assert_eq!(check.hear(start, &[0.0; SECOND], || Ok(())), Ok(()));
            }
            assert_eq!(check.finish(), Overlap::Unavailable);
        }

        let detect = |_: &[f32]| panic!("it was stopped before");
        let mut check = OverlapCheck::running(identity(), Box::new(detect));
        let stopped = Err(ModelError::Recording);
        assert_eq!(check.hear(0, &[0.0; SECOND], || stopped), stopped);
    }

    #[test]
    fn joins_intervals_that_touch_and_keeps_the_rest_apart() {
        let given = [(7, 9), (0, 5), (5, 6), (1, 2), (11, 11), (10, 12)];
        let merged = merge(given.map(|(start, end)| interval(start, end)).to_vec());
        assert_eq!(merged, [interval(0, 6), interval(7, 9), interval(10, 12)]);
    }

    /// Two voices in the given frames and one voice in the rest.
    fn scores(frames: Range<usize>) -> Vec<f32> {
        let frame = |index| {
            let mut frame = [f32::NEG_INFINITY; CLASSES];
            // The chances of all pairs count together.
            if frames.contains(&index) {
                (frame[1], frame[4], frame[6]) = (0.4_f32.ln(), 0.3_f32.ln(), 0.3_f32.ln());
            } else {
                frame[1] = 0.0;
            }
            frame
        };
        (0..FRAMES).flat_map(frame).collect()
    }

    #[test]
    fn reads_the_scores_of_the_model() {
        let at = |frame| FRAME_START + frame * FRAME_STEP;
        assert_eq!(
            overlaps(&scores(100..112), SLICE),
            Some(vec![at(100)..at(112)])
        );
        assert_eq!(overlaps(&scores(100..111), SLICE), Some(vec![]));
        let to_the_end = overlaps(&scores(500..FRAMES), SLICE);
        assert_eq!(to_the_end, Some(vec![at(500)..at(FRAMES).min(SLICE)]));
        // The audio ends inside frame 120. Later frames heard only padding.
        assert_eq!(
            overlaps(&scores(100..200), at(120) + 5),
            Some(vec![at(100)..at(120) + 5])
        );
        assert_eq!(overlaps(&scores(100..200), at(105)), Some(vec![]));

        for bad in [f32::NAN, 0.5] {
            let mut scores = scores(0..0);
            scores[1] = bad;
            assert_eq!(overlaps(&scores, SLICE), None);
        }
    }

    /// Imports the real detector into a temporary folder and runs it on two
    /// synthetic clips.
    #[test]
    #[ignore = "needs PSS_OVERLAP_MODEL, PSS_OVERLAP_WAV, and PSS_TURNS_WAV"]
    fn the_real_model_tells_overlapping_voices_from_turns() {
        let path = |name| PathBuf::from(env::var_os(name).expect(name));
        let data = tempdir().unwrap();
        let store = ModelStore::pinned().unwrap();
        let task = store.begin(|| false).unwrap();
        assert!(matches!(
            OverlapCheck::load(&task, data.path()),
            OverlapCheck::Unavailable
        ));
        task.import(ModelKind::Overlap, data.path(), &path("PSS_OVERLAP_MODEL"))
            .unwrap();
        let run = |name| {
            let reader = hound::WavReader::open(path(name)).unwrap();
            let spec = reader.spec();
            assert_eq!((spec.channels, spec.sample_rate), (1, SPEECH_RATE));
            let samples = reader.into_samples::<i16>();
            let samples: Vec<_> = samples.map(|s| f32::from(s.unwrap()) / 32768.0).collect();
            let began = Instant::now();
            let mut check = OverlapCheck::load(&task, data.path());
            println!("loaded in {:?}", began.elapsed());
            let began = Instant::now();
            check.hear(0, &samples, || Ok(())).unwrap();
            let found = found(check);
            println!("{name} in {:?}: {found:?}", began.elapsed());
            found
        };
        assert!(!run("PSS_OVERLAP_WAV").is_empty());
        assert_eq!(run("PSS_TURNS_WAV"), []);
    }
}
