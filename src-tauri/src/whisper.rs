//! Runs the pinned Whisper model on the CPU. Nothing here writes to a file or a
//! log, and the model never learns which visit the audio came from.

use std::{ffi::c_void, path::Path};

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError,
    WhisperState,
};

use crate::{
    models::{ModelKind, Stopper, Task},
    speech_audio::SPEECH_RATE,
    transcription::{Heard, Recognizer, SpokenLanguage, TranscriptionError},
};

const THREADS: i32 = 4;
/// Whisper ignores anything shorter than 100 ms, and whisper.cpp 1.8.3 reads
/// past the end of a buffer with fewer than 201 samples.
const SHORTEST: usize = SPEECH_RATE as usize / 10;

impl From<WhisperError> for TranscriptionError {
    fn from(_: WhisperError) -> Self {
        Self::Failed
    }
}

pub struct Whisper {
    state: WhisperState,
    stopper: Stopper,
}

impl Whisper {
    /// Loads the bytes that were checked, not the file they came from. For a
    /// moment that takes about twice the size of the model.
    pub fn load(task: &Task, data: &Path) -> Result<Self, TranscriptionError> {
        // Without a logging feature in whisper-rs, this discards every message.
        whisper_rs::install_logging_hooks();
        let mut model = Vec::new();
        usize::try_from(task.model_bytes(ModelKind::Speech))
            .ok()
            .and_then(|bytes| model.try_reserve_exact(bytes).ok())
            .ok_or(TranscriptionError::OutOfMemory)?;
        task.read_verified(ModelKind::Speech, data, &mut model)?;
        let settings = WhisperContextParameters {
            use_gpu: false,
            ..WhisperContextParameters::default()
        };
        let context = WhisperContext::new_from_buffer_with_params(&model, settings)?;
        drop(model);
        task.keep_going()?;
        Ok(Self {
            state: context.create_state()?,
            stopper: task.stopper(),
        })
    }

    /// The likelier of the two languages the app supports.
    fn detect(&mut self, samples: &[f32]) -> Result<&'static str, TranscriptionError> {
        self.state.pcm_to_mel(samples, THREADS as usize)?;
        let (_, probabilities) = self.state.lang_detect(0, THREADS as usize)?;
        let probability = |code| {
            let id = whisper_rs::get_lang_id(code).and_then(|id| usize::try_from(id).ok());
            id.and_then(|id| probabilities.get(id).copied())
                .ok_or(TranscriptionError::Failed)
        };
        Ok(if probability("es")? > probability("en")? {
            "es"
        } else {
            "en"
        })
    }
}

impl Recognizer for Whisper {
    /// Can take one more pass through the encoder to notice a stop.
    fn recognize(
        &mut self,
        samples: &[f32],
        language: SpokenLanguage,
    ) -> Result<Vec<Heard>, TranscriptionError> {
        if samples.len() < SHORTEST {
            return Ok(Vec::new());
        }
        let language = match language {
            SpokenLanguage::English => "en",
            SpokenLanguage::Spanish => "es",
            SpokenLanguage::Auto => self.detect(samples)?,
        };
        // The decoding settings from the study in `models/screen`.
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_temperature_inc(0.0);
        params.set_n_threads(THREADS);
        params.set_language(Some(language));
        params.set_translate(false);
        params.set_no_context(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        // `set_abort_callback_safe` in whisper-rs 0.16 casts its closure to the
        // wrong type.
        // SAFETY: `should_stop` gets the type it expects. Only the call to `full`
        // below uses the pointer, and `self.stopper` outlives that call.
        unsafe {
            params.set_abort_callback(Some(should_stop));
            params.set_abort_callback_user_data((&raw const self.stopper).cast_mut().cast());
        }
        self.state.full(params, samples)?;
        self.state
            .as_iter()
            .map(|segment| {
                Ok(Heard {
                    start: segment.start_timestamp(),
                    end: segment.end_timestamp(),
                    text: segment.to_str_lossy()?.into_owned(),
                })
            })
            .collect()
    }
}

/// # Safety
/// `stopper` must point to a live `Stopper`.
unsafe extern "C" fn should_stop(stopper: *mut c_void) -> bool {
    (*stopper.cast::<Stopper>().cast_const()).is_stopped()
}

#[cfg(test)]
mod tests {
    use std::{
        env, fs,
        path::PathBuf,
        thread,
        time::{Duration, Instant},
    };

    use tempfile::tempdir;

    use super::*;
    use crate::{
        library::Library,
        library_key::synthetic::{LIBRARY, PASSPHRASE as LIBRARY_PASSPHRASE},
        models::ModelStore,
        overlap::{Overlap, OverlapCheck},
        playback::{OutputStream, Source, Speaker},
        saved_visits::{synthetic::*, VisitId},
        stay_awake::StayAwake,
        transcript_file::SavedTranscript,
        transcription::{Entry, Job, Status},
        visit_folder::{audio_file, numbered_wav},
    };

    struct NoSpeaker;

    impl Speaker for NoSpeaker {
        fn open(&self, _: Source) -> Option<OutputStream> {
            None
        }
    }

    fn path(variable: &str) -> PathBuf {
        env::var_os(variable).expect(variable).into()
    }

    fn clip(variable: &str) -> Vec<i16> {
        let reader = hound::WavReader::open(path(variable)).unwrap();
        assert_eq!(
            (reader.spec().channels, reader.spec().sample_rate),
            (1, 16_000)
        );
        reader.into_samples().map(Result::unwrap).collect()
    }

    fn padded(number: u32, clip: &[i16]) -> Vec<u8> {
        assert!(clip.len() <= 80_000, "the clip must fit in one part");
        let mut part = clip.to_vec();
        part.resize(80_000, 0);
        numbered_wav(number, 16_000, &part).unwrap()
    }

    /// Speech, five missing seconds, and speech again, through the library and
    /// the real model. Prints the text, which comes from synthetic clips.
    #[test]
    #[ignore = "needs PSS_TURBO_MODEL, PSS_ENGLISH_WAV, and PSS_SPANISH_WAV"]
    fn transcribes_a_synthetic_visit_with_the_real_model() {
        let (english, spanish) = (clip("PSS_ENGLISH_WAV"), clip("PSS_SPANISH_WAV"));
        let temporary = tempdir().unwrap();
        let (home, data) = (temporary.path(), temporary.path().join("data"));
        fs::create_dir_all(data.join("models")).unwrap();
        let model = data.join("models/ggml-large-v3-turbo.bin");
        fs::copy(path("PSS_TURBO_MODEL"), model).unwrap();

        LIBRARY.install(home);
        for (name, clips) in [(ID, [&english, &spanish]), (OTHER_ID, [&spanish, &english])] {
            let writer = Writer::for_library(home, name, &LIBRARY.identity.to_public());
            writer.write(&audio_file(1), &padded(1, clips[0]));
            writer.write(&audio_file(2), &padded(2, clips[0]));
            writer.write(&audio_file(3), &padded(3, clips[1]));
            damage(&writer.folder.join(audio_file(2)));
        }

        let models = ModelStore::pinned().unwrap();
        let library = Library::new(NoSpeaker);
        let unlock = || {
            library
                .unlock(home, LIBRARY_PASSPHRASE.into(), || false)
                .unwrap()
        };
        unlock();
        let start = |visit: &VisitId, language| {
            library.open(home, visit, None, || false).unwrap();
            let data = data.clone();
            let load = move |task: &Task| {
                Whisper::load(task, &data).map(|whisper| (whisper, OverlapCheck::Skipped))
            };
            library
                .transcribe(
                    visit,
                    || models.begin(|| false),
                    |unlocked, task| Job::start(unlocked, task, language, StayAwake::begin, load),
                )
                .unwrap();
        };
        let status = |visit: &VisitId| library.transcription(visit).unwrap().unwrap();

        // From the file, after locking and unlocking.
        let saved = |visit: &VisitId, chosen| {
            library.lock();
            unlock();
            library.open(home, visit, None, || false).unwrap();
            match library.saved_transcript(visit).unwrap() {
                SavedTranscript::Ready {
                    language, entries, ..
                } if language == chosen => entries,
                other => panic!("{other:?}"),
            }
        };

        for (name, language) in [
            (ID, SpokenLanguage::Auto),
            (ID, SpokenLanguage::English),
            (OTHER_ID, SpokenLanguage::Spanish),
        ] {
            let visit = id(name);
            let began = Instant::now();
            start(&visit, language);
            let entries = loop {
                match status(&visit) {
                    Status::Done => break saved(&visit, language),
                    Status::Failed { error } => panic!("{error:?}"),
                    _ => thread::sleep(Duration::from_millis(20)),
                }
            };
            println!("{language:?} in {:?}: {entries:#?}", began.elapsed());
            let gap = Entry::Gap {
                start_ms: 5000,
                end_ms: 10_000,
            };
            let at = entries.iter().position(|entry| *entry == gap).unwrap();
            assert!(at > 0 && at + 1 < entries.len(), "speech on both sides");
            for (index, entry) in entries.iter().enumerate().filter(|(index, _)| *index != at) {
                let Entry::Speech {
                    start_ms, end_ms, ..
                } = entry
                else {
                    panic!("a second gap");
                };
                let part = if index < at {
                    0..=5000
                } else {
                    10_000..=15_000
                };
                assert!(part.contains(start_ms) && part.contains(end_ms));
            }
        }

        // Stops during the model's work, not only between windows.
        let visit = id(ID);
        start(&visit, SpokenLanguage::English);
        while matches!(status(&visit), Status::Loading) {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(500));
        assert!(models.begin(|| false).is_err(), "already finished");
        let began = Instant::now();
        library.lock();
        println!("locked in {:?}", began.elapsed());
        // The stopped run left the English transcript from before.
        saved(&visit, SpokenLanguage::English);
        library.delete(&visit).unwrap();
        println!("deleted in {:?}", began.elapsed());
        assert!(models.begin(|| false).is_ok(), "the model was still loaded");
        assert!(!folder(home, ID).exists());
    }

    /// Overlapping voices, five missing seconds, and voices in turns, through the
    /// library and both real models. Prints what comes from the synthetic clips.
    #[test]
    #[ignore = "needs PSS_TURBO_MODEL, PSS_OVERLAP_MODEL, PSS_OVERLAP_WAV, and PSS_TURNS_WAV"]
    fn marks_overlapping_voices_in_a_synthetic_visit_with_the_real_models() {
        let temporary = tempdir().unwrap();
        let (home, data) = (temporary.path(), temporary.path().join("data"));
        fs::create_dir_all(data.join("models")).unwrap();
        for (variable, file) in [
            ("PSS_TURBO_MODEL", "ggml-large-v3-turbo.bin"),
            ("PSS_OVERLAP_MODEL", "pyannote-segmentation-3.0.onnx"),
        ] {
            fs::copy(path(variable), data.join("models").join(file)).unwrap();
        }
        LIBRARY.install(home);
        let writer = Writer::for_library(home, ID, &LIBRARY.identity.to_public());
        let (overlap, turns) = (clip("PSS_OVERLAP_WAV"), clip("PSS_TURNS_WAV"));
        for (number, clip) in [(1, &overlap), (4, &turns)] {
            let (one, two) = clip.split_at(clip.len().min(80_000));
            writer.write(&audio_file(number), &padded(number, one));
            writer.write(&audio_file(number + 1), &padded(number + 1, two));
        }
        writer.write(&audio_file(3), &padded(3, &[]));
        damage(&writer.folder.join(audio_file(3)));

        let models = ModelStore::pinned().unwrap();
        let library = Library::new(NoSpeaker);
        let visit = id(ID);
        let mut texts = Vec::new();
        for check in [false, true] {
            let open = || {
                let passphrase = LIBRARY_PASSPHRASE.into();
                library.unlock(home, passphrase, || false).unwrap();
                library.open(home, &visit, None, || false).unwrap();
            };
            open();
            let data = data.clone();
            let load = move |task: &Task| {
                let whisper = Whisper::load(task, &data)?;
                let overlap = if check {
                    OverlapCheck::load(task, &data)
                } else {
                    OverlapCheck::Skipped
                };
                Ok((whisper, overlap))
            };
            let start = |unlocked, task| {
                Job::start(unlocked, task, SpokenLanguage::Auto, StayAwake::begin, load)
            };
            let began = Instant::now();
            library
                .transcribe(&visit, || models.begin(|| false), start)
                .unwrap();
            loop {
                match library.transcription(&visit).unwrap().unwrap() {
                    Status::Done => break,
                    Status::Failed { error } => panic!("{error:?}"),
                    _ => thread::sleep(Duration::from_millis(20)),
                }
            }
            println!("check: {check}, {:?}", began.elapsed());
            library.lock();
            open();
            let SavedTranscript::Ready {
                entries, overlap, ..
            } = library.saved_transcript(&visit).unwrap()
            else {
                panic!("no transcript");
            };
            println!("{entries:#?} {overlap:?}");
            texts.push(entries);
            match overlap {
                Overlap::Skipped => assert!(!check),
                Overlap::Completed { intervals, .. } => {
                    assert!(check && !intervals.is_empty());
                    // None in the turns after the gap.
                    assert!(intervals.iter().all(|interval| interval.end_ms <= 10_000));
                }
                Overlap::Unavailable => panic!("the check did not run"),
            }
            library.lock();
        }
        assert_eq!(texts[0], texts[1], "the check changed the text");
    }

    #[cfg(target_os = "macos")]
    mod hour {
        use std::time::SystemTime;

        use sha2::{Digest, Sha256};

        use super::*;

        /// The clips of the two-voice study, checked against
        /// `models/screen/mixed-counts.csv`. Each neighbour has another pair of
        /// languages, and turns alternate with overlapping voices.
        fn study_clips(folder: &Path) -> Vec<PathBuf> {
            let rows: Vec<Vec<&str>> = include_str!("../../models/screen/mixed-counts.csv")
                .lines()
                .skip(1)
                .map(|row| row.split(',').collect())
                .collect();
            assert_eq!(rows.len(), 96);
            (0..rows.len())
                .map(|n| {
                    let row = &rows[n * 25 % rows.len()];
                    assert_eq!(row[2], ["turns", "overlap"][n % 2]);
                    let clip = folder.join(row[0]);
                    let digest = Sha256::digest(fs::read(&clip).unwrap());
                    assert_eq!(hex(&digest), row[12], "{} changed", row[0]);
                    clip
                })
                .collect()
        }

        fn hex(bytes: &[u8]) -> String {
            bytes.iter().map(|byte| format!("{byte:02x}")).collect()
        }

        struct Usage {
            /// The most memory this process has had in RAM, in bytes. Leaves out
            /// what macOS compressed or moved to disk.
            peak_rss: i64,
            /// The same with those pages, as Activity Monitor counts memory.
            peak_footprint: u64,
            cpu_seconds: f64,
        }

        fn usage() -> Usage {
            // SAFETY: Each call fills in the zeroed struct of the type it expects.
            let (usage, info) = unsafe {
                let mut usage: libc::rusage = std::mem::zeroed();
                assert_eq!(libc::getrusage(libc::RUSAGE_SELF, &mut usage), 0);
                let mut info: libc::rusage_info_v4 = std::mem::zeroed();
                let buffer = (&raw mut info).cast();
                let flavor = libc::RUSAGE_INFO_V4;
                assert_eq!(libc::proc_pid_rusage(libc::getpid(), flavor, buffer), 0);
                (usage, info)
            };
            let seconds = |time: libc::timeval| time.tv_sec as f64 + f64::from(time.tv_usec) / 1e6;
            Usage {
                peak_rss: usage.ru_maxrss,
                peak_footprint: info.ri_lifetime_max_phys_footprint,
                cpu_seconds: seconds(usage.ru_utime) + seconds(usage.ru_stime),
            }
        }

        /// Measures one transcription of synthetic voices, an hour long unless
        /// `PSS_HOUR_SECONDS` says otherwise. Run it alone, because the peak covers the
        /// whole process. Prints numbers and digests, never text, and prints `MEASURED`
        /// only after the saved transcript passed every check.
        #[test]
        #[ignore = "needs PSS_TURBO_MODEL, PSS_OVERLAP_MODEL, PSS_VOICES, and PSS_CHECK_OVERLAP"]
        fn measures_an_hour_of_synthetic_voices_with_the_real_models() {
            const PART: usize = 5 * SPEECH_RATE as usize;
            let check = match env::var("PSS_CHECK_OVERLAP").as_deref() {
                Ok("on") => true,
                Ok("off") => false,
                other => panic!("PSS_CHECK_OVERLAP is {other:?}, not on or off"),
            };
            let seconds: u32 = env::var("PSS_HOUR_SECONDS").map_or(3600, |s| s.parse().unwrap());
            assert!(seconds > 0 && seconds.is_multiple_of(5));

            let temporary = tempdir().unwrap();
            let (home, data) = (temporary.path(), temporary.path().join("data"));
            fs::create_dir_all(data.join("models")).unwrap();
            // On APFS these copies share their blocks with the originals.
            for (variable, file) in [
                ("PSS_TURBO_MODEL", "ggml-large-v3-turbo.bin"),
                ("PSS_OVERLAP_MODEL", "pyannote-segmentation-3.0.onnx"),
            ] {
                fs::copy(path(variable), data.join("models").join(file)).unwrap();
            }
            LIBRARY.install(home);
            let writer = Writer::for_library(home, ID, &LIBRARY.identity.to_public());
            let clips = study_clips(&path("PSS_VOICES"));
            let mut samples = clips.iter().cycle().flat_map(|clip| {
                let reader = hound::WavReader::open(clip).unwrap();
                let spec = reader.spec();
                assert_eq!((spec.channels, spec.sample_rate), (1, SPEECH_RATE));
                reader.into_samples::<i16>().map(Result::unwrap)
            });
            let mut input = Sha256::new();
            let mut written = 0;
            for number in 1..=seconds / 5 {
                let part: Vec<i16> = samples.by_ref().take(PART).collect();
                assert_eq!(part.len(), PART);
                for sample in &part {
                    input.update(sample.to_le_bytes());
                }
                written += part.len();
                let wav = numbered_wav(number, SPEECH_RATE, &part).unwrap();
                writer.write(&audio_file(number), &wav);
            }
            assert_eq!(written, (seconds * SPEECH_RATE) as usize);
            let input = hex(&input.finalize());

            let models = ModelStore::pinned().unwrap();
            let library = Library::new(NoSpeaker);
            let visit = id(ID);
            let open = || {
                let passphrase = LIBRARY_PASSPHRASE.into();
                library.unlock(home, passphrase, || false).unwrap();
                library.open(home, &visit, None, || false).unwrap();
            };
            open();
            let load = move |task: &Task| {
                let whisper = Whisper::load(task, &data)?;
                let overlap = if check {
                    OverlapCheck::load(task, &data)
                } else {
                    OverlapCheck::Skipped
                };
                Ok((whisper, overlap))
            };
            let start = |unlocked, task| {
                Job::start(unlocked, task, SpokenLanguage::Auto, StayAwake::begin, load)
            };

            let before = usage();
            println!("start: overlap {check}, {seconds} s, input {input}");
            let clock = SystemTime::now();
            let began = Instant::now();
            library
                .transcribe(&visit, || models.begin(|| false), start)
                .unwrap();
            let mut shown = None;
            loop {
                // The idle lock would only hide the status, not stop the job.
                library.keep_open(&visit).unwrap();
                match library.transcription(&visit).unwrap().unwrap() {
                    Status::Done => break,
                    Status::Failed { error } => panic!("{error:?}"),
                    Status::Transcribing { percent } if shown != Some(percent / 5) => {
                        shown = Some(percent / 5);
                        println!("{percent}% after {:.1} s", began.elapsed().as_secs_f64());
                    }
                    _ => thread::sleep(Duration::from_millis(20)),
                }
            }
            let elapsed = began.elapsed().as_secs_f64();
            let after = usage();
            let by_clock = clock.elapsed().unwrap().as_secs_f64();
            // `Instant` stands still while a Mac sleeps.
            assert!((by_clock - elapsed).abs() < 2.0, "the computer slept");

            library.lock();
            open();
            let SavedTranscript::Ready {
                entries, overlap, ..
            } = library.saved_transcript(&visit).unwrap()
            else {
                panic!("no transcript");
            };
            let mut heard_until = 0;
            let mut longest_pause = 0;
            let mut characters = 0;
            for entry in &entries {
                let Entry::Speech {
                    start_ms,
                    end_ms,
                    text,
                } = entry
                else {
                    panic!("a gap in whole audio");
                };
                longest_pause = longest_pause.max(start_ms.saturating_sub(heard_until));
                heard_until = heard_until.max(*end_ms);
                characters += text.chars().count();
            }
            let end = u64::from(seconds) * 1000;
            assert!(heard_until <= end);
            longest_pause = longest_pause.max(end - heard_until);
            // Whisper hears 30 seconds at a time, so no window came back empty.
            assert!(longest_pause < 30_000, "{longest_pause} ms without speech");
            let text = hex(&Sha256::digest(serde_json::to_vec(&entries).unwrap()));
            let (marks, marked_ms) = match &overlap {
                Overlap::Skipped if !check => (0, 0),
                Overlap::Completed { intervals, .. } if check && !intervals.is_empty() => (
                    intervals.len(),
                    intervals.iter().map(|i| i.end_ms - i.start_ms).sum::<u64>(),
                ),
                other => panic!("overlap {check} ended as {other:?}"),
            };
            let measured = serde_json::json!({
                "overlap": check,
                "audioSeconds": seconds,
                "seconds": elapsed,
                "cpuSeconds": after.cpu_seconds - before.cpu_seconds,
                "peakRssBytes": after.peak_rss,
                "baselineRssBytes": before.peak_rss,
                "peakFootprintBytes": after.peak_footprint,
                "baselineFootprintBytes": before.peak_footprint,
                "inputSha256": input,
                "entriesSha256": text,
                "lines": entries.len(),
                "characters": characters,
                "longestPauseMs": longest_pause,
                "marks": marks,
                "markedMs": marked_ms,
            });
            println!("MEASURED {measured}");
        }
    }
}
