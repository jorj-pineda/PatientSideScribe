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
}
