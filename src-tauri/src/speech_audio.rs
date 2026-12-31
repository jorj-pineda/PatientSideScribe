//! Streams one unlocked visit as the mono 16 kHz audio that Whisper takes.
//!
//! Decrypted audio exists only in memory, about one segment at a time. Offsets
//! count 16 kHz samples from the start of the visit, so they stay aligned with
//! playback after a gap.

use std::{ops::Range, sync::Weak};

use rubato::{
    audioadapter_buffers::direct::InterleavedSlice, calculate_cutoff, Async, FixedAsync,
    Resampler as _, Resizable as _, SincInterpolationParameters, WindowFunction,
};

use crate::saved_visits::UnlockedVisit;

pub const SPEECH_RATE: u32 = 16_000;
pub const SAMPLES_PER_MS: u64 = SPEECH_RATE as u64 / 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechError {
    /// The visit was locked, so its key is gone.
    Locked,
    /// No audio in the visit can be read.
    Unreadable,
    /// The resampler refused its settings or a buffer.
    Resampler,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Audio {
        start: u64,
        samples: Vec<f32>,
    },
    /// Missing or damaged audio. Another gap can follow directly.
    Gap(Range<u64>),
}

/// Yields parts in order, without holes or overlaps, from 0 to the end of the
/// visit. Reads one segment at a time. Ends after the first error.
pub struct SpeechAudio {
    /// Never keeps the key alive between reads.
    visit: Weak<UnlockedVisit>,
    source_rate: u32,
    /// Recorded samples in the visit.
    total: u64,
    /// The next recorded sample to read.
    position: u64,
    /// The next 16 kHz sample to yield.
    offset: u64,
    /// A gap to yield once the audio before it is out.
    gap: Option<Range<u64>>,
    /// `None` when the recording is already at 16 kHz.
    resampler: Option<Resampler>,
}

impl SpeechAudio {
    pub fn new(visit: Weak<UnlockedVisit>) -> Result<Self, SpeechError> {
        let unlocked = visit.upgrade().ok_or(SpeechError::Locked)?;
        let source_rate = unlocked.sample_rate().ok_or(SpeechError::Unreadable)?;
        let resampler = (source_rate != SPEECH_RATE)
            .then(|| Resampler::new(source_rate))
            .transpose()?;
        Ok(Self {
            visit,
            source_rate,
            total: unlocked.total_samples(),
            position: 0,
            offset: 0,
            gap: None,
            resampler,
        })
    }

    /// The offset where the visit ends.
    pub fn end(&self) -> u64 {
        self.to_speech(self.total)
    }

    /// The first 16 kHz sample at or after a recorded sample. Exact at the start
    /// of every segment, because segments last whole seconds.
    fn to_speech(&self, position: u64) -> u64 {
        (position * u64::from(SPEECH_RATE)).div_ceil(u64::from(self.source_rate))
    }

    /// The rest of the segment at `position`, or where the audio continues.
    fn read(&self) -> Result<Result<Vec<i16>, u64>, SpeechError> {
        let visit = self.visit.upgrade().ok_or(SpeechError::Locked)?;
        let samples = visit.read_from(self.position);
        Ok(samples.ok_or_else(|| visit.next_present(self.position)))
    }

    /// Reads one segment, or finishes the audio before a gap or the end.
    fn advance(&mut self) -> Result<Vec<f32>, SpeechError> {
        let run_end = self.to_speech(self.position);
        if self.position < self.total {
            match self.read()? {
                Ok(samples) => {
                    self.position += samples.len() as u64;
                    let samples = samples.into_iter().map(|s| f32::from(s) / 32768.0);
                    return match &mut self.resampler {
                        Some(resampler) => resampler.push(&samples.collect::<Vec<_>>()),
                        None => Ok(samples.collect()),
                    };
                }
                Err(next) => {
                    self.position = next;
                    self.gap = Some(run_end..self.to_speech(next));
                }
            }
        }
        match &mut self.resampler {
            Some(resampler) if self.offset < run_end => {
                resampler.finish((run_end - self.offset) as usize)
            }
            _ => Ok(Vec::new()),
        }
    }
}

impl Iterator for SpeechAudio {
    type Item = Result<Part, SpeechError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(gap) = self.gap.take() {
                self.offset = gap.end;
                return Some(Ok(Part::Gap(gap)));
            }
            let end = self.end();
            if self.offset >= end {
                return None;
            }
            match self.advance() {
                // Too little audio so far to fill the filter.
                Ok(samples) if samples.is_empty() => {}
                Ok(samples) => {
                    let start = self.offset;
                    self.offset += samples.len() as u64;
                    return Some(Ok(Part::Audio { start, samples }));
                }
                Err(error) => {
                    self.offset = end;
                    return Some(Err(error));
                }
            }
        }
    }
}

/// Length of the filter in samples at the lower of the two rates. From sources
/// above 16 kHz it passes 7 kHz and removes everything from 8 kHz up.
const FILTER_LENGTH: usize = 256;
/// Filter positions per sample at the lower of the two rates.
const FILTER_STEPS: usize = 128;
const WINDOW: WindowFunction = WindowFunction::BlackmanHarris2;

struct Resampler {
    inner: Async<f32>,
    /// Input samples per call, about a sixteenth of a second.
    chunk: usize,
    /// Zeros fed before a run so that `delay` is a whole number.
    padding: usize,
    /// Output samples before the one that matches the first input sample.
    delay: usize,
    /// How much of `delay` is still to be dropped. `None` before a run.
    skip: Option<usize>,
    output: Vec<f32>,
}

impl Resampler {
    fn new(source_rate: u32) -> Result<Self, SpeechError> {
        let (from, to) = (source_rate as usize, SPEECH_RATE as usize);
        // The filter is as long in time as one at the lower rate, so its number
        // of taps grows with the source rate and its steps shrink to match.
        let scale = from.div_ceil(to);
        let taps = FILTER_LENGTH * scale;
        let settings = SincInterpolationParameters::new(taps, WINDOW)
            .f_cutoff(calculate_cutoff(FILTER_LENGTH, WINDOW))
            .oversampling_factor(FILTER_STEPS.div_ceil(scale));
        let chunk = from.div_ceil(16);
        let ratio = to as f64 / from as f64;
        let inner = Async::new_sinc(ratio, 1.0, &settings, chunk, 1, FixedAsync::Input)
            .map_err(|_| SpeechError::Resampler)?;

        // Half the filter plus the padding spans a whole number of input
        // periods, each of which matches a whole number of output samples.
        let period = from / gcd(from, to);
        let centre = (taps / 2).next_multiple_of(period);
        Ok(Self {
            output: vec![0.0; inner.output_frames_max()],
            inner,
            chunk,
            padding: centre - taps / 2,
            // The first output is already one step in. `output_delay` ignores
            // that and rounds down.
            delay: centre * to / from - 1,
            skip: None,
        })
    }

    /// Continues the current run, or starts one.
    fn push(&mut self, samples: &[f32]) -> Result<Vec<f32>, SpeechError> {
        let mut ready = Vec::new();
        if self.skip.is_none() {
            self.skip = Some(self.delay);
            self.feed(&vec![0.0; self.padding], &mut ready)?;
        }
        self.feed(samples, &mut ready)?;
        Ok(ready)
    }

    /// Returns the last `count` samples of the run and forgets its audio.
    fn finish(&mut self, count: usize) -> Result<Vec<f32>, SpeechError> {
        let mut ready = Vec::new();
        let silence = vec![0.0; self.chunk];
        while ready.len() < count {
            self.feed(&silence, &mut ready)?;
        }
        ready.truncate(count);
        self.inner.reset();
        self.skip = None;
        Ok(ready)
    }

    fn feed(&mut self, samples: &[f32], ready: &mut Vec<f32>) -> Result<(), SpeechError> {
        for chunk in samples.chunks(self.chunk) {
            let capacity = self.output.len();
            let input =
                InterleavedSlice::new(chunk, 1, chunk.len()).map_err(|_| SpeechError::Resampler)?;
            let mut output = InterleavedSlice::new_mut(&mut self.output, 1, capacity)
                .map_err(|_| SpeechError::Resampler)?;
            self.inner
                .set_chunk_size(chunk.len())
                .map_err(|_| SpeechError::Resampler)?;
            let (_, written) = self
                .inner
                .process_into_buffer(&input, &mut output, None)
                .map_err(|_| SpeechError::Resampler)?;
            let skip = self.skip.get_or_insert(self.delay);
            let dropped = written.min(*skip);
            *skip -= dropped;
            ready.extend_from_slice(&self.output[dropped..written]);
        }
        Ok(())
    }
}

fn gcd(a: usize, b: usize) -> usize {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        alloc::{GlobalAlloc, Layout, System},
        cell::Cell,
        f64::consts::TAU,
        fs,
        path::Path,
        sync::Arc,
    };

    use tempfile::{tempdir, TempDir};

    use super::*;
    use crate::{
        saved_visits::synthetic::{self, damage, end_json, wav, Writer, ID},
        visit_folder::{audio_file, END_FILE, SEGMENT_SECONDS},
    };

    /// Samples near the edge of a run, where the filter reaches past it.
    const EDGE: usize = 200;

    /// Tracks the memory each thread holds, so other tests do not interfere.
    struct Counting;

    thread_local! {
        static HELD: Cell<isize> = const { Cell::new(0) };
        static PEAK: Cell<isize> = const { Cell::new(0) };
    }

    fn count(bytes: isize) {
        let _ = HELD.try_with(|held| {
            held.set(held.get() + bytes);
            let _ = PEAK.try_with(|peak| peak.set(peak.get().max(held.get())));
        });
    }

    // SAFETY: Every call goes to the system allocator unchanged.
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            count(layout.size() as isize);
            System.alloc(layout)
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            count(-(layout.size() as isize));
            System.dealloc(pointer, layout);
        }
    }

    #[global_allocator]
    static ALLOCATOR: Counting = Counting;

    fn tone(rate: u32, frequency: f64, samples: usize) -> Vec<i16> {
        (0..samples)
            .map(|n| (16384.0 * (TAU * frequency * n as f64 / f64::from(rate)).sin()) as i16)
            .collect()
    }

    fn segment_length(rate: u32) -> usize {
        SEGMENT_SECONDS * rate as usize
    }

    fn save(rate: u32, samples: &[i16]) -> (TempDir, Writer) {
        let home = tempdir().unwrap();
        let writer = Writer::new(home.path(), ID);
        for (index, part) in samples.chunks(segment_length(rate)).enumerate() {
            writer.write(&audio_file(index as u32 + 1), &wav(rate, part));
        }
        (home, writer)
    }

    fn unlock(home: &Path) -> Arc<UnlockedVisit> {
        unlock_named(home, ID)
    }

    fn unlock_named(home: &Path, name: &str) -> Arc<UnlockedVisit> {
        Arc::new(synthetic::unlock(home, name).unwrap())
    }

    fn stream(visit: &Arc<UnlockedVisit>) -> Result<SpeechAudio, SpeechError> {
        SpeechAudio::new(Arc::downgrade(visit))
    }

    fn delete(visit: Arc<UnlockedVisit>) {
        Arc::into_inner(visit).unwrap().lock().delete().unwrap();
    }

    fn parts(home: &Path) -> Vec<Part> {
        let visit = unlock(home);
        let parts = stream(&visit).unwrap();
        parts.collect::<Result<_, _>>().unwrap()
    }

    /// Joins neighbouring audio and checks that the parts leave no holes.
    fn joined(parts: Vec<Part>) -> Vec<Part> {
        let mut offset = 0;
        let mut joined: Vec<Part> = Vec::new();
        for part in parts {
            match part {
                Part::Audio { start, samples } => {
                    assert_eq!(start, offset);
                    assert!(!samples.is_empty());
                    offset += samples.len() as u64;
                    match joined.last_mut() {
                        Some(Part::Audio { samples: run, .. }) => run.extend(samples),
                        _ => joined.push(Part::Audio { start, samples }),
                    }
                }
                Part::Gap(range) => {
                    assert_eq!(range.start, offset);
                    assert!(!range.is_empty());
                    offset = range.end;
                    joined.push(Part::Gap(range));
                }
            }
        }
        joined
    }

    fn only_run(home: &Path) -> Vec<f32> {
        match joined(parts(home)).as_slice() {
            [Part::Audio { start: 0, samples }] => samples.clone(),
            other => panic!("expected one run, found {} parts", other.len()),
        }
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    #[test]
    fn a_tone_keeps_its_timing_across_segments_and_a_short_tail() {
        for rate in [8000, 11_025, 16_000, 22_050, 44_100, 48_000, 96_000] {
            let length = 2 * segment_length(rate) + 777;
            let (home, _) = save(rate, &tone(rate, 440.0, length));
            let run = only_run(home.path());
            assert_eq!(
                run.len(),
                (length * 16_000).div_ceil(rate as usize),
                "{rate}"
            );
            for (n, sample) in run.iter().enumerate().take(run.len() - EDGE).skip(EDGE) {
                let expected = 0.5 * (TAU * 440.0 * n as f64 / 16_000.0).sin();
                let error = (f64::from(*sample) - expected).abs();
                assert!(error < 0.002, "{rate} Hz, sample {n}, error {error}");
            }
        }
    }

    #[test]
    fn audio_at_16_khz_passes_through_unchanged() {
        let recorded = tone(16_000, 3000.0, 80_000 + 3);
        let (home, _) = save(16_000, &recorded);
        let expected: Vec<f32> = recorded.iter().map(|s| f32::from(*s) / 32768.0).collect();
        assert_eq!(only_run(home.path()), expected);
    }

    #[test]
    fn keeps_speech_frequencies_and_removes_aliases() {
        for rate in [44_100, 48_000] {
            let level = |frequency| {
                let (home, _) = save(rate, &tone(rate, frequency, rate as usize));
                let run = only_run(home.path());
                peak(&run[EDGE..run.len() - EDGE])
            };
            for frequency in [100.0, 1000.0, 4000.0, 7000.0] {
                let level = level(frequency);
                assert!(
                    (level - 0.5).abs() < 0.005,
                    "{rate}: {frequency} Hz {level}"
                );
            }
            // Without a filter these would fold to 7.95, 4, and 1 kHz.
            for frequency in [8050.0, 12_000.0, 17_000.0] {
                let level = level(frequency);
                assert!(level < 0.0001, "{rate}: {frequency} Hz {level}");
            }
        }
    }

    #[test]
    fn marks_gaps_and_never_mixes_the_audio_around_them() {
        for rate in [16_000, 44_100] {
            let full = segment_length(rate);
            let recorded = tone(rate, 440.0, 7 * full + 1001);
            let (home, writer) = save(rate, &recorded);
            let path = |number| writer.folder.join(audio_file(number));
            fs::remove_file(path(1)).unwrap();
            damage(&path(4));
            fs::remove_file(path(5)).unwrap();
            // Readable, but too short for its place.
            writer.write(&audio_file(7), &wav(rate, &recorded[..full - 1]));

            let alone = |range: Range<usize>| {
                let (home, _) = save(rate, &recorded[range]);
                only_run(home.path())
            };
            let run = |start, range| Part::Audio {
                start,
                samples: alone(range),
            };
            let expected = vec![
                Part::Gap(0..80_000),
                run(80_000, full..3 * full),
                Part::Gap(240_000..400_000),
                run(400_000, 5 * full..6 * full),
                Part::Gap(480_000..560_000),
                run(560_000, 7 * full..recorded.len()),
            ];
            assert!(joined(parts(home.path())) == expected, "{rate}");
        }
    }

    #[test]
    fn a_misplaced_numbered_segment_leaves_later_audio_at_its_recorded_time() {
        use crate::{
            consent::confirmed_receipt, library_key::synthetic::LIBRARY, visit_folder::VisitFolder,
        };

        let home = tempdir().unwrap();
        let mut recording = VisitFolder::create(
            home.path(),
            &LIBRARY.identity.to_public(),
            &confirmed_receipt(),
        )
        .unwrap();
        let folder = recording.path().to_owned();
        let rate = 44_100;
        let full = tone(rate, 440.0, segment_length(rate));
        recording.write_segment(rate, &full).unwrap();
        recording.write_segment(rate, &full).unwrap();
        recording.write_segment(rate, &full[..11_025]).unwrap();
        drop(recording);

        fs::copy(folder.join(audio_file(1)), folder.join(audio_file(2))).unwrap();
        let name = folder.file_name().unwrap().to_str().unwrap();
        let visit = unlock_named(home.path(), name);
        let parts = stream(&visit).unwrap();
        let parts = joined(parts.collect::<Result<_, _>>().unwrap());
        assert_eq!(parts.len(), 3);
        assert!(matches!(&parts[0], Part::Audio { start: 0, samples } if samples.len() == 80_000));
        assert_eq!(parts[1], Part::Gap(80_000..160_000));
        assert!(
            matches!(&parts[2], Part::Audio { start: 160_000, samples } if samples.len() == 4000)
        );
        delete(visit);
        assert!(!folder.exists());
    }

    #[test]
    fn a_lost_last_part_keeps_the_length_from_the_end_record() {
        let (home, writer) = save(48_000, &tone(48_000, 440.0, 2 * 240_000));
        writer.json(END_FILE, &end_json(ID, 2, 7250));
        fs::remove_file(writer.folder.join(audio_file(2))).unwrap();
        let parts = joined(parts(home.path()));
        assert!(matches!(&parts[0], Part::Audio { start: 0, samples } if samples.len() == 80_000));
        assert_eq!(parts[1..], [Part::Gap(80_000..116_000)]);
    }

    #[test]
    fn a_visit_without_readable_audio_is_an_error() {
        let (home, writer) = save(48_000, &tone(48_000, 440.0, 1000));
        damage(&writer.folder.join(audio_file(1)));
        let visit = unlock(home.path());
        assert_eq!(stream(&visit).err(), Some(SpeechError::Unreadable));
    }

    #[test]
    fn unusual_rates_and_tiny_recordings_keep_their_length() {
        for (rate, length) in [
            (1, 7),
            (3, 16),
            (7999, 1),
            (15_999, 80_000),
            (16_001, 80_006),
            (44_101, 5),
            (767_999, 100_000),
            (768_000, 1),
            (192_000, segment_length(192_000) + 1),
            (768_000, 200_000),
        ] {
            let (home, _) = save(rate, &vec![1000; length]);
            let run = only_run(home.path());
            assert_eq!(
                run.len(),
                (length * 16_000).div_ceil(rate as usize),
                "{rate}"
            );
            assert!(run.iter().all(|sample| sample.abs() < 0.1), "{rate}");
        }
    }

    #[test]
    fn reads_only_what_was_asked_for_and_can_stop_early() {
        let full = segment_length(48_000);
        let (home, writer) = save(48_000, &tone(48_000, 440.0, 4 * full));
        let visit = unlock(home.path());
        let mut speech = stream(&visit).unwrap();
        assert!(matches!(
            speech.next(),
            Some(Ok(Part::Audio { start: 0, .. }))
        ));
        // A segment that was already read would not notice this.
        damage(&writer.folder.join(audio_file(2)));
        let rest = speech.next().unwrap().unwrap();
        assert!(matches!(rest, Part::Audio { samples, .. } if samples.len() < EDGE));
        assert_eq!(speech.next(), Some(Ok(Part::Gap(80_000..160_000))));
        drop(speech);
        assert_eq!(visit.read_from(3 * full as u64).unwrap().len(), full);
        delete(visit);
    }

    #[test]
    fn locking_partway_is_an_error_and_never_a_gap() {
        let (home, _) = save(16_000, &tone(16_000, 440.0, 160_000));
        let visit = unlock(home.path());
        let mut speech = stream(&visit).unwrap();
        assert!(matches!(speech.next(), Some(Ok(Part::Audio { .. }))));
        // Nothing in the stream keeps the visit open between reads.
        delete(visit);
        assert_eq!(speech.next(), Some(Err(SpeechError::Locked)));
        assert_eq!(speech.next(), None);
    }

    #[test]
    fn memory_does_not_grow_with_the_length_of_the_visit() {
        let rate = 48_000;
        let segment = wav(rate, &tone(rate, 440.0, segment_length(rate)));
        let peak_for = |segments: u32| {
            let home = tempdir().unwrap();
            let writer = Writer::new(home.path(), ID);
            writer.write(&audio_file(1), &segment);
            for number in 2..=segments {
                let first = writer.folder.join(audio_file(1));
                fs::hard_link(first, writer.folder.join(audio_file(number))).unwrap();
            }
            let visit = unlock(home.path());
            let before = HELD.get();
            PEAK.set(before);
            let mut samples = 0;
            for part in stream(&visit).unwrap() {
                match part.unwrap() {
                    Part::Audio { samples: block, .. } => samples += block.len(),
                    Part::Gap(range) => panic!("unexpected gap at {}", range.start),
                }
            }
            assert_eq!(samples, segments as usize * 80_000);
            PEAK.get() - before
        };
        let (short, long) = (peak_for(3), peak_for(24));
        println!("peak bytes: {short} for 15 seconds, {long} for 2 minutes");
        assert!(short > 80_000 * 4, "the counter missed a block: {short}");
        assert!(long < short + 64 * 1024, "{short} grew to {long}");
    }
}
