//! Takes one synthetic visit from recording to deletion, with a process for each
//! stage. After every stage it looks for audio, transcript text, and secrets in
//! all the files that are left and in everything the process printed.
//!
//! The microphone, the speaker, and Whisper are stand-ins, and no webview runs.
//! Files that come and go within a stage, memory, swap, and the system's own
//! crash reports are out of reach here. So is audio in another form than 16-bit
//! samples, such as numbers printed as text.

use std::{
    env, fs,
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use tempfile::{tempdir, TempDir};

use crate::{
    faults::{Effect, Fault, Stage},
    library::Library,
    library_key::synthetic::{CODE, PASSPHRASE},
    models::{ModelStore, Task},
    overlap::OverlapCheck,
    playback::{OutputStream, Source, Speaker},
    recording::tests::{
        assert_no_plaintext, has_audio, record_then_exit, record_visit, wait_for_recording_child,
        RATE,
    },
    saved_visits::{
        synthetic::{id, wav},
        VisitId,
    },
    transcript_file::SavedTranscript,
    transcription::{Entry, Heard, Job, Recognizer, SpokenLanguage, Status, TranscriptionError},
    visit_folder::TRANSCRIPT_FILE,
};

const TEXT: &str = " Pat Example takes zero imaginary teaspoons";
const CRASHED: i32 = 86;
const CHILD_STAGE: &str = "PATIENT_SIDE_SCRIBE_AUDIT_STAGE";
const CHILD_HOME: &str = "PATIENT_SIDE_SCRIBE_AUDIT_HOME";

/// 12 seconds, which fills two parts and starts a third.
fn audio() -> Vec<i16> {
    (0..12 * RATE).map(|n| (n / 4) as i16).collect()
}

/// Everything a stage can write to without a path of its own choosing.
struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self(tempdir().unwrap());
        for folder in ["home", "temp", "data", "work"] {
            fs::create_dir(sandbox.folder(folder)).unwrap();
        }
        sandbox
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn run(&self, stage: &str, exit_code: i32) {
        let (temp, data) = (self.folder("temp"), self.folder("data"));
        let printed = self.folder("printed");
        let out = fs::File::create(&printed).unwrap();
        let child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "plaintext_audit::a_visit_leaves_nothing_readable_at_any_stage",
                "--nocapture",
            ])
            .current_dir(self.folder("work"))
            .env(CHILD_STAGE, stage)
            .env(CHILD_HOME, self.folder("home"))
            .envs(["HOME", "USERPROFILE"].map(|name| (name, self.folder("home"))))
            .envs(["TMPDIR", "TEMP", "TMP"].map(|name| (name, &temp)))
            .envs(["APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME"].map(|name| (name, &data)))
            .stdin(Stdio::null())
            .stderr(out.try_clone().unwrap())
            .stdout(out)
            .spawn()
            .unwrap();
        let exit = wait_for_recording_child(child);
        let output = fs::read(&printed).unwrap();
        fs::remove_file(printed).unwrap();
        let shown = String::from_utf8_lossy(&output);
        assert_eq!(exit.code(), Some(exit_code), "{stage}: {shown}");
        assert!(shown.contains("running 1 test"), "{stage}: {shown}");
        self.audit(&output);
    }

    fn audit(&self, output: &[u8]) {
        assert_no_plaintext(self.0.path(), &audio());
        assert_no_text(self.0.path());
        assert_eq!(text_in(output), None, "printed");
        assert!(!has_audio(output, &audio()), "printed audio");
        let folder = self.0.path().file_name().unwrap().to_str().unwrap();
        assert!(!contains(output, folder), "printed a path");
    }

    fn visits(&self) -> Vec<PathBuf> {
        visits(&self.folder("home"))
    }
}

fn visits(home: &Path) -> Vec<PathBuf> {
    fs::read_dir(home.join("Patient Side Scribe/visits"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

fn assert_no_text(folder: &Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(text_in(name.as_bytes()), None, "file name");
        if path.is_dir() {
            assert_no_text(&path);
        } else {
            assert_eq!(text_in(&fs::read(&path).unwrap()), None, "{path:?}");
        }
    }
}

fn text_in(bytes: &[u8]) -> Option<&'static str> {
    let words = ["Pat Example", "imaginary teaspoons"];
    words
        .into_iter()
        .chain([PASSPHRASE, CODE, "AGE-SECRET-KEY"])
        .find(|text| contains(bytes, text))
}

fn contains(bytes: &[u8], text: &str) -> bool {
    let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    [text.as_bytes(), &utf16]
        .iter()
        .any(|text| bytes.windows(text.len()).any(|w| w == *text))
}

struct SilentSpeaker;

impl Speaker for SilentSpeaker {
    fn open(&self, _: Source) -> Option<OutputStream> {
        Some(Box::new(()))
    }
}

/// Stands in for Whisper. The fault hits when the transcript is saved.
struct FakeModel(Option<Fault>);

impl Recognizer for FakeModel {
    fn recognize(
        &mut self,
        _: &[f32],
        _: SpokenLanguage,
    ) -> Result<Vec<Heard>, TranscriptionError> {
        if let Some(fault) = &self.0 {
            fault.install();
        }
        Ok(vec![Heard {
            start: 100,
            end: 200,
            text: TEXT.into(),
        }])
    }
}

fn run_stage(stage: &str, home: &Path) {
    match stage {
        "record" => record_visit(home.into(), &audio()),
        "transcribe" => transcribe(home, None),
        "crash while saving a transcript" => {
            let crash = Fault::new(0, Stage::Rename, Effect::Exit(CRASHED));
            transcribe(home, Some(crash));
        }
        "crash while recording" => record_then_exit(home.into(), &audio(), CRASHED),
        "delete" => {
            for visit in visits(home) {
                let (library, id) = open(home, &visit);
                library.delete(&id).unwrap();
            }
        }
        _ => panic!("no such stage"),
    }
}

fn open(home: &Path, visit: &Path) -> (Library, VisitId) {
    let id = id(visit.file_name().unwrap().to_str().unwrap());
    let library = Library::new(SilentSpeaker);
    library.unlock(home, PASSPHRASE.into(), || false).unwrap();
    library.open(home, &id, None, || false).unwrap();
    (library, id)
}

/// Plays the visit at the same time, so that its audio is decrypted too.
fn transcribe(home: &Path, fault: Option<Fault>) {
    let (library, id) = open(home, &visits(home)[0]);
    library.play(&id).unwrap();
    let models = ModelStore::pinned().unwrap();
    library
        .transcribe(
            &id,
            || models.begin(|| false),
            |visit, task| {
                let load = move |_: &Task| Ok((FakeModel(fault), OverlapCheck::Skipped));
                Job::start(visit, task, SpokenLanguage::English, || (), load)
            },
        )
        .unwrap();
    let start = Instant::now();
    while library.transcription(&id).unwrap() != Some(Status::Done) {
        assert!(start.elapsed() < Duration::from_secs(30));
        thread::sleep(Duration::from_millis(5));
    }
    let SavedTranscript::Ready { entries, .. } = library.saved_transcript(&id).unwrap() else {
        panic!("no transcript");
    };
    assert!(matches!(&entries[0], Entry::Speech { text, .. } if text == TEXT));
}

#[test]
fn a_visit_leaves_nothing_readable_at_any_stage() {
    if let Some(stage) = env::var_os(CHILD_STAGE) {
        let home = PathBuf::from(env::var_os(CHILD_HOME).unwrap());
        return run_stage(stage.to_str().unwrap(), &home);
    }
    let sandbox = Sandbox::new();

    sandbox.run("record", 0);
    let visit = sandbox.visits().remove(0);
    assert!(visit.join("audio-000003.wav.age").exists());

    sandbox.run("transcribe", 0);
    assert!(visit.join(TRANSCRIPT_FILE).exists());

    let partial = visit.join(format!("{TRANSCRIPT_FILE}.partial"));
    sandbox.run("crash while saving a transcript", CRASHED);
    assert!(partial.exists());

    sandbox.run("crash while recording", CRASHED);
    let mut others = sandbox.visits();
    others.retain(|other| *other != visit);
    assert_eq!(others.len(), 1);
    assert!(others[0].join("audio-000002.wav.age.partial").exists());

    sandbox.run("delete", 0);
    assert!(sandbox.visits().is_empty());
}

#[test]
fn the_audit_notices_readable_files_and_output() {
    let pcm: Vec<_> = audio().iter().flat_map(|s| s.to_le_bytes()).collect();
    let locked = |secret: &[u8]| [b"age-encryption.org/v1\n".as_slice(), secret].concat();
    let utf16 = TEXT.encode_utf16().flat_map(u16::to_le_bytes).collect();
    Sandbox::new().audit(b"running 1 test");
    for (name, bytes) in [
        ("temp/upload.wav", wav(RATE, &audio())),
        ("temp/raw.age", locked(&pcm)),
        ("work/transcript.age", locked(TEXT.as_bytes())),
        ("home/library.txt", PASSPHRASE.into()),
        ("home/utf16.txt", utf16),
        ("temp/Pat Example.txt", vec![]),
        ("data/app.log", b"started".to_vec()),
    ] {
        let sandbox = Sandbox::new();
        fs::write(sandbox.folder(name), bytes).unwrap();
        let audit = catch_unwind(AssertUnwindSafe(|| sandbox.audit(b"")));
        assert!(audit.is_err(), "missed {name}");
    }
    let sandbox = Sandbox::new();
    let path = sandbox.folder("home").display().to_string();
    for (kind, output) in [
        ("text", TEXT.into()),
        ("path", path.into_bytes()),
        ("samples", pcm),
        ("WAV", wav(RATE, &[])),
    ] {
        let audit = catch_unwind(AssertUnwindSafe(|| sandbox.audit(&output)));
        assert!(audit.is_err(), "missed {kind} in the output");
    }
}
