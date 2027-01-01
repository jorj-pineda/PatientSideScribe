//! The one recording lifecycle. A recording starts only by using up a consent
//! prompt, and every way it can end closes the microphone for good. Nothing
//! restarts capture without a new prompt.
//!
//! The audio callback only copies samples into a fixed buffer. A separate
//! thread encrypts and saves them.

use std::{
    any::Any,
    io,
    panic::{catch_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use age::pq;
use rtrb::{Consumer, Producer, RingBuffer};
use serde::{Deserialize, Serialize};

use crate::{
    consent::{AttemptId, Confirmation, ConsentError, ConsentGate, ConsentPrompt, ConsentReceipt},
    library_key,
    visit_folder::{Summary, VisitFolder, SEGMENT_SECONDS},
};

/// About 21 seconds at 48 kHz, to ride out a slow disk.
const BUFFER_SAMPLES: usize = 1 << 20;
const TICK: Duration = Duration::from_millis(50);
/// A longer pause between two buffers means audio was lost, usually to sleep.
const GAP_LIMIT: Duration = Duration::from_secs(2);
/// Longer than a slow microphone needs to deliver its first buffer.
const STALL_LIMIT: Duration = Duration::from_secs(5);
const QUIET_SECONDS: u64 = 3;
/// About -60 dBFS. A working microphone in a quiet room is louder.
const QUIET_PEAK: u16 = 33;
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Interruption {
    PermissionDenied,
    NoMicrophone,
    DeviceLost,
    InputGap,
    /// The buffer filled up because saving fell too far behind.
    Overloaded,
    Storage,
    AppClosed,
    Reloaded,
    /// The patient stopped before any audio was saved.
    NothingRecorded,
    Unexpected,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StartError {
    AlreadyRecording,
    /// The key files that would let the patient open the recording are not all
    /// there, or do not belong together.
    LibraryNotReady,
    #[serde(untagged)]
    Consent(ConsentError),
}

impl From<ConsentError> for StartError {
    fn from(error: ConsentError) -> Self {
        Self::Consent(error)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "phase", rename_all = "camelCase")]
pub enum Status {
    Idle,
    Starting,
    Recording(Progress),
    Stopping(Progress),
    Finished {
        saved: SavedVisit,
    },
    Interrupted {
        reason: Interruption,
        saved: Option<SavedVisit>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    elapsed_ms: u64,
    /// Recent peak from 0 to 1.
    level: f32,
    /// No sound for a few seconds, as with a muted microphone.
    quiet: bool,
    possible_gaps: u32,
    /// The computer may go to sleep on its own, which ends the recording.
    may_sleep: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedVisit {
    folder: PathBuf,
    confirmed_at_unix_ms: u64,
    prompt_version: &'static str,
    duration_ms: u64,
    possible_gaps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivePhase {
    Starting,
    Recording,
    Stopping,
}

#[derive(Clone)]
pub struct ActiveRecording {
    phase: ActivePhase,
    signals: Arc<Signals>,
    shared: Arc<Shared>,
}

impl PartialEq for ActiveRecording {
    fn eq(&self, other: &Self) -> bool {
        self.phase == other.phase && self.is_same_recording(other)
    }
}

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
impl ActiveRecording {
    pub fn phase(&self) -> ActivePhase {
        self.phase
    }

    pub fn is_same_recording(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.signals, &other.signals)
    }

    pub fn stop(&self) {
        self.signals.end(Ending::Stopped);
        self.shared.close_if_ended();
    }
}

/// Opens an audio source. The receipt is the only way in.
pub trait Microphone: Send + Sync {
    /// May wait for the operating system's permission prompt. Must give up
    /// without listening once `sink.ended()`.
    fn open(&self, consent: &ConsentReceipt, sink: Sink) -> Result<OpenInput, Interruption>;
}

/// Asks the system not to sleep. Dropping the result ends the request, and
/// `None` means that the system refused.
type StayAwakeRequest = dyn Fn() -> Option<Box<dyn Any>> + Send + Sync;

/// Dropping this closes the microphone.
pub type OpenStream = Box<dyn Any + Send>;

pub struct OpenInput {
    pub sample_rate: u32,
    pub stream: OpenStream,
}

#[derive(Debug, Clone, Copy)]
enum Ending {
    Stopped,
    Interrupted(Interruption),
}

/// Written from the audio thread, so nothing here waits for other work.
#[derive(Default)]
pub struct Signals {
    /// Only the first ending counts.
    ending: OnceLock<Ending>,
    possible_gaps: AtomicU32,
}

impl Signals {
    pub fn interrupt(&self, reason: Interruption) {
        self.end(Ending::Interrupted(reason));
    }

    pub fn add_possible_gap(&self) {
        self.possible_gaps.fetch_add(1, Ordering::Relaxed);
    }

    fn end(&self, ending: Ending) {
        let _ = self.ending.set(ending);
    }

    pub fn ended(&self) -> bool {
        self.ending.get().is_some()
    }
}

/// Where the audio callback puts samples. Discards everything once the
/// recording has ended for any reason.
pub struct Sink {
    samples: Producer<i16>,
    signals: Arc<Signals>,
    last_input: Option<SystemTime>,
}

impl Sink {
    pub fn signals(&self) -> Arc<Signals> {
        self.signals.clone()
    }

    pub fn ended(&self) -> bool {
        self.signals.ended()
    }

    /// `at` comes from the wall clock because other clocks can stop in sleep.
    pub fn push(&mut self, at: SystemTime, samples: impl ExactSizeIterator<Item = i16>) {
        if self.ended() {
            return;
        }
        let previous = self.last_input.replace(at);
        let pause = previous.and_then(|previous| at.duration_since(previous).ok());
        if pause.is_some_and(|pause| pause > GAP_LIMIT) {
            self.signals.interrupt(Interruption::InputGap);
            return;
        }
        match self.samples.write_chunk_uninit(samples.len()) {
            Ok(chunk) => {
                chunk.fill_from_iter(samples);
            }
            Err(_) => self.signals.interrupt(Interruption::Overloaded),
        }
    }
}

struct Session {
    shutting_down: bool,
    status: Status,
    signals: Arc<Signals>,
    stream: Option<OpenStream>,
}

impl Session {
    fn ensure_available(&self) -> Result<(), StartError> {
        if self.shutting_down {
            return Err(ConsentError::Unavailable.into());
        }
        if self.is_active() {
            return Err(StartError::AlreadyRecording);
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        matches!(
            self.status,
            Status::Starting | Status::Recording(_) | Status::Stopping(_)
        )
    }

    /// Returns the microphone so the caller can close it after unlocking.
    #[must_use]
    fn wind_down(&mut self) -> Option<OpenStream> {
        match self.status {
            Status::Starting => self.status = Status::Stopping(Progress::default()),
            Status::Recording(progress) => self.status = Status::Stopping(progress),
            _ => {}
        }
        self.stream.take()
    }
}

struct Shared {
    session: Mutex<Session>,
    changed: Condvar,
}

impl Shared {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn end(&self, ending: Ending) {
        let session = self.session();
        if session.is_active() {
            session.signals.end(ending);
        }
        drop(session);
        self.close_if_ended();
    }

    /// The audio thread can only signal that the recording ended, so whoever
    /// notices first closes the microphone.
    fn close_if_ended(&self) {
        let mut session = self.session();
        if session.signals.ended() {
            let stream = session.wind_down();
            drop(session);
            self.changed.notify_all();
            drop(stream);
        }
    }

    fn active(self: &Arc<Self>, session: &Session) -> Option<ActiveRecording> {
        let phase = match session.status {
            Status::Starting => ActivePhase::Starting,
            Status::Recording(_) => ActivePhase::Recording,
            Status::Stopping(_) => ActivePhase::Stopping,
            Status::Idle | Status::Finished { .. } | Status::Interrupted { .. } => return None,
        };
        Some(ActiveRecording {
            phase,
            signals: session.signals.clone(),
            shared: self.clone(),
        })
    }
}

pub struct Recorder {
    gate: ConsentGate,
    microphone: Arc<dyn Microphone>,
    stay_awake: Arc<StayAwakeRequest>,
    shared: Arc<Shared>,
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop_watching();
    }
}

impl Recorder {
    fn stop_watching(&self) {
        self.shared.session().shutting_down = true;
        self.shared.changed.notify_all();
    }

    /// `stay_awake` runs on the recording thread, which holds the result only
    /// while it captures audio.
    pub fn new<A: 'static>(
        microphone: impl Microphone + 'static,
        stay_awake: impl Fn() -> Option<A> + Send + Sync + 'static,
    ) -> Self {
        Self {
            gate: ConsentGate::default(),
            microphone: Arc::new(microphone),
            stay_awake: Arc::new(move || Some(Box::new(stay_awake()?))),
            shared: Arc::new(Shared {
                session: Mutex::new(Session {
                    shutting_down: false,
                    status: Status::Idle,
                    signals: Arc::default(),
                    stream: None,
                }),
                changed: Condvar::new(),
            }),
        }
    }

    pub fn begin_consent(&self) -> Result<ConsentPrompt, StartError> {
        let session = self.shared.session();
        session.ensure_available()?;
        Ok(self.gate.begin()?)
    }

    pub fn cancel_consent(&self, attempt_id: &AttemptId) {
        self.gate.cancel(attempt_id);
    }

    /// Uses up the prompt and returns at once. A library that is not ready
    /// leaves the prompt valid. `lock_library` runs before the microphone can
    /// open, and after it runs `is_active` reports this recording.
    pub fn start(
        &self,
        home: PathBuf,
        confirmation: &Confirmation,
        lock_library: impl FnOnce(),
    ) -> Result<(), StartError> {
        // Held to the end, so a second start sees this one.
        let mut session = self.shared.session();
        session.ensure_available()?;
        let library = library_key::recording_key(&home).map_err(|_| StartError::LibraryNotReady)?;
        let consent = self.gate.confirm(confirmation)?;
        lock_library();

        let signals = Arc::<Signals>::default();
        *session = Session {
            shutting_down: false,
            status: Status::Starting,
            signals: signals.clone(),
            stream: None,
        };
        let shared = self.shared.clone();
        let microphone = self.microphone.clone();
        let stay_awake = self.stay_awake.clone();
        let spawned = thread::Builder::new()
            .name("recording".into())
            .spawn(move || {
                let work = || {
                    record(
                        &shared,
                        &signals,
                        &*microphone,
                        &*stay_awake,
                        &consent,
                        home,
                        &library,
                    )
                };
                let status = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Status::Interrupted {
                    reason: Interruption::Unexpected,
                    saved: None,
                });
                let mut session = shared.session();
                let stream = session.wind_down();
                session.status = status;
                drop(session);
                drop(stream);
                shared.changed.notify_all();
            });
        if spawned.is_err() {
            session.status = Status::Interrupted {
                reason: Interruption::Unexpected,
                saved: None,
            };
        }
        drop(session);
        self.shared.changed.notify_all();
        Ok(())
    }

    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    pub fn watch_latest(
        &self,
        show: impl Fn(Option<ActiveRecording>) + Send + 'static,
    ) -> io::Result<()> {
        let shared = self.shared.clone();
        thread::Builder::new()
            .name("recording-watch".into())
            .spawn(move || {
                let mut shown: Option<ActiveRecording> = None;
                loop {
                    let session = shared
                        .changed
                        .wait_while(shared.session(), |session| {
                            !session.shutting_down && shared.active(session) == shown
                        })
                        .unwrap_or_else(PoisonError::into_inner);
                    if session.shutting_down {
                        return;
                    }
                    shown = shared.active(&session);
                    drop(session);
                    show(shown.clone());
                }
            })?;
        Ok(())
    }

    /// Closes the microphone before returning. Saving finishes in the background.
    pub fn stop(&self) {
        self.shared.end(Ending::Stopped);
    }

    /// Like `stop`, but for endings the patient did not ask for. Also cancels an
    /// open prompt.
    pub fn interrupt(&self, reason: Interruption) {
        self.gate.clear();
        self.shared.end(Ending::Interrupted(reason));
    }

    /// Interrupts, then waits a limited time for the last audio to be saved.
    pub fn shut_down(&self) {
        self.stop_watching();
        self.interrupt(Interruption::AppClosed);
        let _ = self.shared.changed.wait_timeout_while(
            self.shared.session(),
            SHUTDOWN_LIMIT,
            |session| session.is_active(),
        );
    }

    pub fn is_active(&self) -> bool {
        self.shared.session().is_active()
    }

    pub fn status(&self) -> Status {
        // The recording may have ended while its thread is busy saving.
        self.shared.close_if_ended();
        self.shared.session().status.clone()
    }
}

/// Runs one recording from start to end on its own thread.
fn record(
    shared: &Shared,
    signals: &Arc<Signals>,
    microphone: &dyn Microphone,
    stay_awake: &StayAwakeRequest,
    consent: &ConsentReceipt,
    home: PathBuf,
    library: &pq::Recipient,
) -> Status {
    let failed = |reason| Status::Interrupted {
        reason,
        saved: None,
    };
    let Ok(mut visit) = VisitFolder::create(&home, library, consent) else {
        return failed(Interruption::Storage);
    };

    let (samples, buffer) = RingBuffer::new(BUFFER_SAMPLES);
    let sink = Sink {
        samples,
        signals: signals.clone(),
        last_input: None,
    };
    let mut captured = Capture::default();
    if !signals.ended() {
        match microphone.open(consent, sink) {
            Ok(input) => {
                captured = capture(shared, signals, stay_awake, input, buffer, &mut visit);
            }
            Err(reason) => signals.interrupt(reason),
        }
    }

    let interruption = match signals.ending.get() {
        // Saving can still fail after the patient stops.
        _ if captured.storage_failed => Some(Interruption::Storage),
        Some(Ending::Stopped) => None,
        Some(Ending::Interrupted(reason)) => Some(*reason),
        None => Some(Interruption::Unexpected),
    };
    if !visit.has_audio() {
        visit.discard();
        return failed(interruption.unwrap_or(Interruption::NothingRecorded));
    }

    let duration_ms = captured.duration_ms;
    let possible_gaps = signals.possible_gaps.load(Ordering::Relaxed);
    let finished = visit.finish(Summary {
        interruption,
        duration_ms,
        possible_gaps,
    });
    let saved = SavedVisit {
        folder: visit.path().to_path_buf(),
        confirmed_at_unix_ms: consent.confirmed_at_unix_ms(),
        prompt_version: consent.prompt_version(),
        duration_ms,
        possible_gaps,
    };
    match interruption.or(finished.err().map(|_| Interruption::Storage)) {
        None => Status::Finished { saved },
        Some(reason) => Status::Interrupted {
            reason,
            saved: Some(saved),
        },
    }
}

#[derive(Default)]
struct Capture {
    duration_ms: u64,
    storage_failed: bool,
}

fn capture(
    shared: &Shared,
    signals: &Signals,
    stay_awake: &StayAwakeRequest,
    input: OpenInput,
    mut buffer: Consumer<i16>,
    visit: &mut VisitFolder,
) -> Capture {
    let sample_rate = input.sample_rate;
    let segment_samples = SEGMENT_SECONDS * sample_rate as usize;
    let awake = stay_awake();
    let may_sleep = awake.is_none();
    {
        let mut session = shared.session();
        session.stream = Some(input.stream);
        // A stop during startup has already moved the status on.
        if session.status == Status::Starting {
            session.status = Status::Recording(Progress {
                may_sleep,
                ..Progress::default()
            });
        }
    }
    shared.changed.notify_all();

    let to_ms = |samples: u64| samples * 1000 / u64::from(sample_rate);
    let mut pending = Vec::with_capacity(segment_samples * 2);
    let mut meter = Meter::default();
    let mut last_input = Instant::now();
    loop {
        // Checked before emptying the buffer, so nothing captured before the end is missed.
        let ended = signals.ended();
        shared.close_if_ended();
        let received = drain(&mut buffer, &mut pending);
        if received > 0 {
            last_input = Instant::now();
            meter.add(&pending[pending.len() - received..]);
        } else if last_input.elapsed() > STALL_LIMIT {
            shared.end(Ending::Interrupted(Interruption::InputGap));
        }

        while pending.len() >= segment_samples || (ended && !pending.is_empty()) {
            let length = pending.len().min(segment_samples);
            if visit
                .write_segment(sample_rate, &pending[..length])
                .is_err()
            {
                shared.end(Ending::Interrupted(Interruption::Storage));
                return Capture {
                    duration_ms: to_ms(visit.published_samples()),
                    storage_failed: true,
                };
            }
            pending.drain(..length);
        }

        let progress = Progress {
            elapsed_ms: to_ms(meter.samples),
            level: meter.level,
            quiet: meter.quiet_samples > QUIET_SECONDS * u64::from(sample_rate),
            possible_gaps: signals.possible_gaps.load(Ordering::Relaxed),
            may_sleep,
        };
        if let Status::Recording(shown) | Status::Stopping(shown) = &mut shared.session().status {
            *shown = progress;
        }
        if ended {
            return Capture {
                duration_ms: to_ms(visit.published_samples()),
                storage_failed: false,
            };
        }
        thread::sleep(TICK);
    }
}

fn drain(buffer: &mut Consumer<i16>, pending: &mut Vec<i16>) -> usize {
    let available = buffer.slots();
    let Ok(chunk) = buffer.read_chunk(available) else {
        return 0;
    };
    let (first, second) = chunk.as_slices();
    pending.extend_from_slice(first);
    pending.extend_from_slice(second);
    chunk.commit_all();
    available
}

#[derive(Default)]
struct Meter {
    samples: u64,
    quiet_samples: u64,
    level: f32,
}

impl Meter {
    fn add(&mut self, samples: &[i16]) {
        let count = samples.len() as u64;
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        self.samples += count;
        self.quiet_samples = if peak < QUIET_PEAK {
            self.quiet_samples + count
        } else {
            0
        };
        // Falls slowly so that short sounds stay visible between updates.
        self.level = (f32::from(peak) / 32768.0).max(self.level * 0.8);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::{
        collections::HashSet,
        env, fs,
        path::Path,
        process::{self, Command, Stdio},
        sync::{
            atomic::{AtomicBool, AtomicUsize},
            mpsc::{channel, Receiver},
            Barrier,
        },
        time::UNIX_EPOCH,
    };

    use cpal::ErrorKind;
    use serde_json::{json, Value};
    use tempfile::{tempdir, tempdir_in, TempDir};

    use super::*;
    use crate::faults::{Effect, Fault, Stage};
    use crate::library_key::synthetic::{CODE, LIBRARY, PASSPHRASE};
    use crate::microphone;
    use crate::saved_visits::{self, synthetic::unlock, LibraryError};
    #[cfg(any(target_os = "macos", windows))]
    use crate::stay_awake::StayAwake;

    pub(crate) const RATE: u32 = 8000;

    pub(crate) fn record_visit(home: PathBuf, audio: &[i16]) {
        LIBRARY.install(&home);
        let rig = Rig::new();
        rig.recorder.start(home, &rig.answer(true), || ()).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        for (index, buffer) in audio.chunks(RATE as usize / 2).enumerate() {
            rig.hear(index as u64 * 500, buffer);
        }
        let duration = audio.len() as u64 * 1000 / u64::from(RATE);
        rig.wait_for(|status| matches!(status, Status::Recording(p) if p.elapsed_ms == duration));
        rig.recorder.stop();
        let Status::Finished { saved } = rig.wait_until_ended() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(open_visit(&saved.folder).visit["version"], 3);
    }

    /// Ends the process halfway through writing the second part.
    pub(crate) fn record_then_exit(home: PathBuf, audio: &[i16], code: i32) {
        let rig = Rig::with(FakeState {
            fault_on_recording_thread: Some(Fault::new(2, Stage::PartialWrite, Effect::Exit(code))),
            ..FakeState::default()
        });
        rig.recorder.start(home, &rig.answer(true), || ()).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        rig.hear(0, audio);
        rig.wait_until_ended();
    }

    /// Stands in for a microphone. The test decides when audio arrives.
    #[derive(Clone, Default)]
    struct FakeMicrophone(Arc<FakeState>);

    #[derive(Default)]
    struct FakeState {
        opened: AtomicUsize,
        listening: Arc<AtomicBool>,
        refusal: Option<Interruption>,
        fault_on_recording_thread: Option<Fault>,
        /// Holds `open` back, like an unanswered permission prompt.
        prompt_unanswered: AtomicBool,
        sink: Mutex<Option<Sink>>,
        refuses_to_stay_awake: bool,
        /// Requests to stay awake that have not ended.
        awake: Arc<AtomicUsize>,
    }

    /// Stands in for the request that keeps the computer awake.
    struct Awake(Arc<AtomicUsize>);

    impl Awake {
        fn begin(requests: Arc<AtomicUsize>) -> Self {
            requests.fetch_add(1, Ordering::SeqCst);
            Self(requests)
        }
    }

    impl Drop for Awake {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    struct Listening(Arc<AtomicBool>);

    impl Drop for Listening {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }

    impl Microphone for FakeMicrophone {
        fn open(&self, _: &ConsentReceipt, sink: Sink) -> Result<OpenInput, Interruption> {
            while self.0.prompt_unanswered.load(Ordering::SeqCst) {
                if sink.ended() {
                    return Err(Interruption::PermissionDenied);
                }
                thread::sleep(Duration::from_millis(5));
            }
            self.0.opened.fetch_add(1, Ordering::SeqCst);
            if let Some(refusal) = self.0.refusal {
                return Err(refusal);
            }
            if let Some(fault) = &self.0.fault_on_recording_thread {
                fault.install();
            }
            *self.0.sink.lock().unwrap() = Some(sink);
            self.0.listening.store(true, Ordering::SeqCst);
            Ok(OpenInput {
                sample_rate: RATE,
                stream: Box::new(Listening(self.0.listening.clone())),
            })
        }
    }

    struct Rig {
        home: TempDir,
        microphone: FakeMicrophone,
        recorder: Recorder,
    }

    impl Rig {
        fn new() -> Self {
            Self::with(FakeState::default())
        }

        fn with(state: FakeState) -> Self {
            let (refuses, awake) = (state.refuses_to_stay_awake, state.awake.clone());
            let stay_awake = move || (!refuses).then(|| Awake::begin(awake.clone()));
            Self::staying_awake_with(state, stay_awake)
        }

        fn staying_awake_with<A: 'static>(
            state: FakeState,
            stay_awake: impl Fn() -> Option<A> + Send + Sync + 'static,
        ) -> Self {
            let microphone = FakeMicrophone(Arc::new(state));
            Self {
                home: with_library(tempdir().unwrap()),
                recorder: Recorder::new(microphone.clone(), stay_awake),
                microphone,
            }
        }

        fn recording() -> Self {
            Self::recording_with(FakeState::default())
        }

        fn recording_with(state: FakeState) -> Self {
            Self::with(state).started()
        }

        fn started(self) -> Self {
            self.start(&self.answer(true)).unwrap();
            self.wait_for(|status| matches!(status, Status::Recording(_)));
            self
        }

        fn answer(&self, acknowledged: bool) -> Confirmation {
            answer(&self.recorder.begin_consent().unwrap(), acknowledged)
        }

        fn start(&self, confirmation: &Confirmation) -> Result<(), StartError> {
            let home = self.home.path().to_path_buf();
            self.recorder.start(home, confirmation, || ())
        }

        fn wait_for(&self, expected: impl Fn(&Status) -> bool) -> Status {
            let start = Instant::now();
            loop {
                let status = self.recorder.status();
                if expected(&status) {
                    return status;
                }
                assert!(start.elapsed() < Duration::from_secs(30), "{status:?}");
                thread::sleep(Duration::from_millis(5));
            }
        }

        fn wait_until_ended(&self) -> Status {
            self.wait_for(|status| {
                matches!(status, Status::Finished { .. } | Status::Interrupted { .. })
            })
        }

        fn hear(&self, at_ms: u64, samples: &[i16]) {
            self.microphone
                .0
                .sink
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .push(
                    UNIX_EPOCH + Duration::from_millis(at_ms),
                    samples.iter().copied(),
                );
        }

        fn signals(&self) -> Arc<Signals> {
            self.microphone
                .0
                .sink
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .signals()
        }

        fn is_listening(&self) -> bool {
            self.microphone.0.listening.load(Ordering::SeqCst)
        }

        fn times_opened(&self) -> usize {
            self.microphone.0.opened.load(Ordering::SeqCst)
        }

        /// Every visit folder. Empty if none were made.
        fn visits(&self) -> Vec<PathBuf> {
            fs::read_dir(self.home.path().join("Patient Side Scribe/visits"))
                .map(|entries| entries.map(|entry| entry.unwrap().path()).collect())
                .unwrap_or_default()
        }
    }

    fn with_library(home: TempDir) -> TempDir {
        LIBRARY.install(home.path());
        home
    }

    /// Goes through JSON, as the interface does.
    fn answer(prompt: &ConsentPrompt, acknowledged: bool) -> Confirmation {
        let mut request = serde_json::to_value(prompt).unwrap();
        request["acknowledged"] = acknowledged.into();
        serde_json::from_value(request).unwrap()
    }

    /// Quiet enough to tell apart, loud enough to count as sound.
    fn speech(samples: usize) -> Vec<i16> {
        (0..samples).map(|n| (n % 2000) as i16 - 1000).collect()
    }

    /// Reads a visit with only the library key and the files.
    struct OpenedVisit {
        visit: Value,
        end: Option<Value>,
        segments: Vec<Vec<i16>>,
    }

    fn open_key(folder: &Path) -> pq::Identity {
        let key = fs::read(folder.join("key.age")).unwrap();
        let key = String::from_utf8(age::decrypt(&LIBRARY.identity, &key).unwrap()).unwrap();
        key.lines()
            .find(|line| !line.starts_with('#'))
            .unwrap()
            .parse()
            .unwrap()
    }

    fn open_visit(folder: &Path) -> OpenedVisit {
        let identity = open_key(folder);
        let open = |path: PathBuf| age::decrypt(&identity, &fs::read(path).unwrap()).unwrap();

        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        let audio: Vec<_> = names.iter().filter(|n| n.starts_with("audio-")).collect();
        for (index, name) in audio.iter().enumerate() {
            assert_eq!(**name, format!("audio-{:06}.wav.age", index + 1));
        }
        let end = names.contains(&"end.age".to_string());
        assert_eq!(names.len(), audio.len() + 2 + usize::from(end), "{names:?}");

        OpenedVisit {
            visit: serde_json::from_slice(&open(folder.join("visit.age"))).unwrap(),
            end: end.then(|| serde_json::from_slice(&open(folder.join("end.age"))).unwrap()),
            segments: audio
                .iter()
                .map(|name| samples_in(&open(folder.join(name))))
                .collect(),
        }
    }

    fn samples_in(wav: &[u8]) -> Vec<i16> {
        let reader = hound::WavReader::new(wav).unwrap();
        let spec = reader.spec();
        assert_eq!((spec.channels, spec.sample_rate), (1, RATE));
        reader.into_samples().map(Result::unwrap).collect()
    }

    #[test]
    fn records_and_reopens_a_visit_under_a_long_unicode_path() {
        let root = tempdir().unwrap();
        let deep = root.path().join("Visitas de prueba 日本語/".repeat(13));
        fs::create_dir_all(&deep).unwrap();
        let mut rig = Rig::new();
        rig.home = with_library(tempdir_in(deep).unwrap());
        assert_eq!(rig.recorder.status(), Status::Idle);
        let confirmation = rig.answer(true);
        let before = unix_ms();
        rig.start(&confirmation).unwrap();
        let after = unix_ms();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        assert!(rig.is_listening());

        // 12 seconds, delivered in half-second buffers.
        let audio = speech(12 * RATE as usize);
        for (index, buffer) in audio.chunks(RATE as usize / 2).enumerate() {
            rig.hear(index as u64 * 500, buffer);
        }
        let status =
            rig.wait_for(|status| matches!(status, Status::Recording(p) if p.elapsed_ms == 12_000));
        let Status::Recording(progress) = status else {
            unreachable!()
        };
        assert!(progress.level > 0.0 && !progress.quiet);

        rig.recorder.stop();
        assert!(!rig.is_listening());
        rig.hear(12_000, &speech(100));
        let Status::Finished { saved } = rig.wait_until_ended() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(rig.visits(), std::slice::from_ref(&saved.folder));
        assert_eq!((saved.duration_ms, saved.possible_gaps), (12_000, 0));
        assert_eq!(saved.prompt_version, "recording-2");
        assert!((before..=after).contains(&saved.confirmed_at_unix_ms));

        let id = saved.folder.file_name().unwrap().to_str().unwrap();
        assert!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()));
        let opened = open_visit(&saved.folder);
        assert_eq!(
            opened.visit,
            json!({
                "format": "patient-side-scribe-visit",
                "version": 3,
                "profileId": "0f6d1b52-93c7-4d0e-8a41-5e7c2f9b6d38",
                "visitId": id,
                "consent": {
                    "confirmedAtUnixMs": saved.confirmed_at_unix_ms,
                    "promptVersion": "recording-2",
                },
            })
        );
        assert_eq!(
            opened.end,
            Some(json!({
                "format": "patient-side-scribe-recording-end",
                "version": 1,
                "visitId": id,
                "segments": 3,
                "interruption": null,
                "durationMs": 12_000,
                "possibleGaps": 0,
            }))
        );
        let lengths: Vec<_> = opened.segments.iter().map(Vec::len).collect();
        assert_eq!(lengths, [40_000, 40_000, 16_000]);
        assert_eq!(opened.segments.concat(), audio);
    }

    #[test]
    fn writes_only_ciphertext_and_only_for_the_owner() {
        let rig = Rig::recording();
        rig.hear(0, &speech(6 * RATE as usize));
        rig.recorder.stop();
        rig.wait_until_ended();

        let folder = &rig.visits()[0];
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            assert!(bytes.starts_with(b"age-encryption.org/v1\n"), "{path:?}");
            let id = folder.file_name().unwrap().to_str().unwrap();
            for secret in [
                PASSPHRASE,
                CODE,
                "AGE-SECRET-KEY",
                "RIFF",
                "WAVE",
                "recording-2",
                id,
            ] {
                let leaked = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
                assert!(!leaked, "{secret} is readable in {path:?}");
            }
            #[cfg(unix)]
            assert_eq!(mode(&path), 0o600);
        }
        #[cfg(unix)]
        assert_eq!(mode(folder), 0o700);
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        std::os::unix::fs::PermissionsExt::mode(&fs::metadata(path).unwrap().permissions()) & 0o777
    }

    #[test]
    fn never_opens_the_microphone_without_fresh_consent() {
        let rig = Rig::new();
        let not_pending = Err(StartError::Consent(ConsentError::NotPending));

        assert_eq!(
            rig.start(&rig.answer(false)),
            Err(StartError::Consent(ConsentError::NotAcknowledged))
        );

        let canceled = rig.recorder.begin_consent().unwrap();
        let replaced = answer(&canceled, true);
        let current = rig.recorder.begin_consent().unwrap();
        assert_eq!(rig.start(&replaced), not_pending);
        let id: AttemptId =
            serde_json::from_value(serde_json::to_value(&current).unwrap()["attemptId"].clone())
                .unwrap();
        rig.recorder.cancel_consent(&id);
        assert_eq!(rig.start(&answer(&current, true)), not_pending);

        let before_reload = rig.answer(true);
        rig.recorder.interrupt(Interruption::Reloaded);
        assert_eq!(rig.start(&before_reload), not_pending);

        assert_eq!(rig.recorder.status(), Status::Idle);
        assert_eq!(rig.times_opened(), 0);
        assert!(rig.visits().is_empty());
    }

    #[test]
    fn one_confirmation_starts_one_recording() {
        let rig = Rig::new();
        let confirmation = rig.answer(true);
        let barrier = Barrier::new(8);
        let started = thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        barrier.wait();
                        rig.start(&confirmation).is_ok()
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().unwrap())
                .filter(|started| *started)
                .count()
        });
        assert_eq!(started, 1);
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        assert_eq!(rig.start(&confirmation), Err(StartError::AlreadyRecording));
        assert_eq!(
            rig.recorder.begin_consent().err(),
            Some(StartError::AlreadyRecording)
        );

        rig.hear(0, &speech(100));
        rig.recorder.stop();
        rig.wait_until_ended();
        assert_eq!(
            rig.start(&confirmation),
            Err(StartError::Consent(ConsentError::NotPending))
        );
        assert_eq!(rig.times_opened(), 1);
    }

    #[test]
    fn locks_the_library_before_the_microphone_can_open() {
        let rig = Rig::new();
        let start = |confirmation: &Confirmation| {
            let mut opened_before = None;
            let home = rig.home.path().to_path_buf();
            let _ = rig.recorder.start(home, confirmation, || {
                opened_before = Some(rig.times_opened());
            });
            opened_before
        };
        assert_eq!(start(&rig.answer(false)), None);
        assert!(!rig.recorder.is_active());
        assert_eq!(start(&rig.answer(true)), Some(0));
        assert!(rig.recorder.is_active());
    }

    #[test]
    fn never_opens_the_microphone_without_the_whole_library() {
        let rig = Rig::new();
        let folder = rig.home.path().join("Patient Side Scribe");
        let keys: Vec<_> = file_names(&folder)
            .into_iter()
            .filter(|name| name.starts_with("library-"))
            .collect();
        assert_eq!(keys.len(), 3);
        let confirmation = rig.answer(true);
        for name in keys {
            let (file, aside) = (folder.join(name), rig.home.path().join("aside"));
            fs::rename(&file, &aside).unwrap();
            let home = rig.home.path().to_path_buf();
            let started = rig
                .recorder
                .start(home, &confirmation, || panic!("the library was locked"));
            assert_eq!(started, Err(StartError::LibraryNotReady));
            fs::rename(&aside, &file).unwrap();
        }
        assert_eq!(rig.recorder.status(), Status::Idle);
        assert_eq!(rig.times_opened(), 0);
        assert!(rig.visits().is_empty());

        // The prompt was not used up, and it still works only once.
        rig.start(&confirmation).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        rig.hear(0, &speech(100));
        rig.recorder.stop();
        rig.wait_until_ended();
        assert_eq!(
            rig.start(&confirmation),
            Err(StartError::Consent(ConsentError::NotPending))
        );
    }

    #[test]
    fn every_visit_has_its_own_key() {
        let rig = Rig::new();
        for _ in 0..2 {
            rig.start(&rig.answer(true)).unwrap();
            rig.wait_for(|status| matches!(status, Status::Recording(_)));
            rig.hear(0, &speech(100));
            rig.recorder.stop();
            rig.wait_until_ended();
        }
        let visits = rig.visits();
        let [first, second] = [&visits[0], &visits[1]].map(|folder| open_key(folder));
        assert!(first.to_public() != second.to_public());
        let audio = fs::read(visits[1].join("audio-000001.wav.age")).unwrap();
        assert!(age::decrypt(&second, &audio).is_ok());
        assert!(age::decrypt(&first, &audio).is_err());
        // The library's key opens each visit's key and nothing else.
        assert!(age::decrypt(&LIBRARY.identity, &audio).is_err());
    }

    #[test]
    fn a_refused_microphone_leaves_no_folder_behind() {
        for refusal in [Interruption::PermissionDenied, Interruption::NoMicrophone] {
            let rig = Rig::with(FakeState {
                refusal: Some(refusal),
                ..FakeState::default()
            });
            rig.start(&rig.answer(true)).unwrap();
            assert_eq!(
                rig.wait_until_ended(),
                Status::Interrupted {
                    reason: refusal,
                    saved: None
                }
            );
            assert!(rig.visits().is_empty());
        }
    }

    #[test]
    fn stopping_during_the_permission_prompt_opens_nothing() {
        let rig = Rig::with(FakeState {
            prompt_unanswered: true.into(),
            ..FakeState::default()
        });
        rig.start(&rig.answer(true)).unwrap();
        assert_eq!(rig.recorder.status(), Status::Starting);
        rig.recorder.stop();
        assert!(matches!(rig.recorder.status(), Status::Stopping(_)));
        assert_eq!(
            rig.wait_until_ended(),
            Status::Interrupted {
                reason: Interruption::NothingRecorded,
                saved: None
            }
        );
        assert_eq!(rig.times_opened(), 0);
        assert!(rig.visits().is_empty());
    }

    fn watch(rig: &Rig) -> Receiver<Option<ActiveRecording>> {
        let (shown, changes) = channel();
        rig.recorder
            .watch_latest(move |active| drop(shown.send(active)))
            .unwrap();
        changes
    }

    #[test]
    fn shutting_down_releases_the_indicator() {
        let rig = Rig::new();
        let changes = watch(&rig);
        let confirmation = rig.answer(true);
        rig.recorder.shut_down();
        assert!(rig.recorder.begin_consent().is_err());
        assert!(rig.start(&confirmation).is_err());
        assert_eq!(rig.times_opened(), 0);
        assert!(matches!(
            changes.recv_timeout(Duration::from_secs(2)),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    fn next(changes: &Receiver<Option<ActiveRecording>>) -> Option<ActiveRecording> {
        changes.recv_timeout(Duration::from_secs(30)).unwrap()
    }

    #[test]
    fn a_watcher_follows_the_recording_and_can_stop_it() {
        let rig = Rig::with(FakeState {
            prompt_unanswered: true.into(),
            ..FakeState::default()
        });
        let changes = watch(&rig);
        rig.start(&rig.answer(true)).unwrap();
        assert_eq!(next(&changes).unwrap().phase(), ActivePhase::Starting);

        let prompt = &rig.microphone.0.prompt_unanswered;
        prompt.store(false, Ordering::SeqCst);
        let recording = next(&changes).unwrap();
        assert_eq!(recording.phase(), ActivePhase::Recording);
        rig.hear(0, &speech(RATE as usize));

        recording.stop();
        assert!(!rig.is_listening());
        while let Some(active) = next(&changes) {
            assert_eq!(active.phase(), ActivePhase::Stopping);
        }
        let Status::Finished { saved } = rig.recorder.status() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(open_visit(&saved.folder).segments, [speech(RATE as usize)]);
        assert!(changes.recv_timeout(TICK * 4).is_err());
    }

    #[test]
    fn a_watcher_can_cancel_during_the_permission_prompt() {
        let rig = Rig::with(FakeState {
            prompt_unanswered: true.into(),
            ..FakeState::default()
        });
        let changes = watch(&rig);
        rig.start(&rig.answer(true)).unwrap();
        next(&changes).unwrap().stop();
        while next(&changes).is_some() {}
        assert_eq!(
            rig.recorder.status(),
            Status::Interrupted {
                reason: Interruption::NothingRecorded,
                saved: None
            }
        );
        assert_eq!(rig.times_opened(), 0);
    }

    #[test]
    fn a_watcher_sees_an_interruption_end() {
        let rig = Rig::recording();
        let changes = watch(&rig);
        assert_eq!(next(&changes).unwrap().phase(), ActivePhase::Recording);
        rig.hear(0, &speech(100));
        rig.signals().interrupt(Interruption::DeviceLost);
        while next(&changes).is_some() {}
        assert!(matches!(
            rig.recorder.status(),
            Status::Interrupted {
                reason: Interruption::DeviceLost,
                saved: Some(_)
            }
        ));
    }

    #[test]
    fn a_late_stop_leaves_the_next_recording_running() {
        let rig = Rig::recording();
        let changes = watch(&rig);
        let first = next(&changes).unwrap();
        rig.hear(0, &speech(100));
        rig.recorder.stop();
        rig.wait_until_ended();

        rig.start(&rig.answer(true)).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        first.stop();
        thread::sleep(TICK * 2);
        assert!(rig.is_listening());
        assert!(matches!(rig.recorder.status(), Status::Recording(_)));

        let second = loop {
            match next(&changes) {
                Some(active) if !active.is_same_recording(&first) => break active,
                _ => {}
            }
        };
        rig.hear(0, &speech(100));
        second.stop();
        assert!(matches!(rig.wait_until_ended(), Status::Finished { .. }));
    }

    /// Records one second, runs `event`, and checks that the audio before it
    /// survives and nothing after it is captured.
    fn interrupted_by(reason: Interruption, event: impl FnOnce(&Rig)) {
        let rig = Rig::recording();
        rig.hear(0, &speech(RATE as usize));
        event(&rig);
        let status = rig.wait_until_ended();
        let Status::Interrupted {
            reason: found,
            saved: Some(saved),
        } = status
        else {
            panic!("{status:?}");
        };
        assert_eq!(found, reason);
        assert!(!rig.is_listening());

        rig.hear(1000, &speech(100));
        thread::sleep(TICK * 2);
        assert_eq!(rig.times_opened(), 1);
        assert!(matches!(rig.recorder.status(), Status::Interrupted { .. }));
        let opened = open_visit(&saved.folder);
        assert_eq!(opened.segments, [speech(RATE as usize)]);
        assert_eq!(
            opened.end.unwrap()["interruption"],
            serde_json::to_value(reason).unwrap()
        );
    }

    #[test]
    fn losing_the_input_or_permission_stops_capture_before_the_next_buffer() {
        for (error, reason) in [
            (ErrorKind::DeviceNotAvailable, Interruption::DeviceLost),
            (ErrorKind::StreamInvalidated, Interruption::DeviceLost),
            (ErrorKind::PermissionDenied, Interruption::PermissionDenied),
        ] {
            interrupted_by(reason, |rig| {
                microphone::report(&rig.signals(), error);
                rig.hear(500, &speech(100));
            });
        }
    }

    #[test]
    fn changing_inputs_requires_fresh_consent_and_starts_a_separate_visit() {
        let rig = Rig::new();
        let consent = rig.answer(true);
        rig.start(&consent).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        let old = rig.signals();
        let first = speech(6 * RATE as usize);
        rig.hear(0, &first);
        microphone::report(&old, ErrorKind::DeviceChanged);
        rig.hear(500, &[123; 100]);
        let Status::Interrupted {
            reason: Interruption::DeviceLost,
            saved: Some(saved),
        } = rig.wait_until_ended()
        else {
            panic!("{:?}", rig.recorder.status());
        };
        assert!(!rig.is_listening());
        assert_eq!(saved.duration_ms, 6000);
        assert_eq!(
            rig.start(&consent),
            Err(StartError::Consent(ConsentError::NotPending))
        );
        assert_eq!(rig.times_opened(), 1);

        rig.start(&rig.answer(true)).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        microphone::report(&old, ErrorKind::DeviceNotAvailable);
        microphone::report(&old, ErrorKind::Xrun);
        let second = speech(500);
        rig.hear(0, &second);
        rig.recorder.stop();
        let Status::Finished { saved: next } = rig.wait_until_ended() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_ne!(saved.folder, next.folder);
        assert_eq!(next.possible_gaps, 0);
        assert!(open_visit(&saved.folder).segments.concat() == first);
        assert_eq!(open_visit(&next.folder).segments, [second]);
    }

    #[test]
    fn a_page_reload_ends_the_recording() {
        interrupted_by(Interruption::Reloaded, |rig| {
            rig.recorder.interrupt(Interruption::Reloaded);
            assert!(!rig.is_listening());
        });
    }

    #[test]
    fn quitting_saves_the_last_audio_before_returning() {
        interrupted_by(Interruption::AppClosed, |rig| {
            rig.recorder.shut_down();
            assert!(rig.visits()[0].join("end.age").exists());
        });
    }

    #[test]
    fn audio_after_sleep_is_not_joined_to_audio_before_it() {
        interrupted_by(Interruption::InputGap, |rig| {
            rig.hear(60_000, &speech(500));
        });
    }

    #[test]
    fn a_microphone_that_goes_silent_ends_the_recording() {
        interrupted_by(Interruption::InputGap, |_| {});
    }

    #[test]
    fn a_full_buffer_ends_the_recording() {
        interrupted_by(Interruption::Overloaded, |rig| {
            rig.hear(500, &vec![0; BUFFER_SAMPLES + 1]);
        });
    }

    #[test]
    fn a_folder_that_disappears_ends_the_recording() {
        let rig = Rig::recording();
        fs::remove_dir_all(&rig.visits()[0]).unwrap();
        rig.hear(0, &speech(6 * RATE as usize));
        assert_eq!(
            rig.wait_until_ended(),
            Status::Interrupted {
                reason: Interruption::Storage,
                saved: None
            }
        );
        assert!(!rig.is_listening());
    }

    #[cfg(any(windows, target_vendor = "apple"))]
    #[test]
    fn a_conflicting_segment_is_not_overwritten() {
        let rig = Rig::recording();
        let samples = speech(SEGMENT_SECONDS * RATE as usize);
        rig.hear(0, &samples);
        wait_for_first_saved_segment(&rig);
        let folder = &rig.visits()[0];
        let first = folder.join("audio-000001.wav.age");
        let second = folder.join("audio-000002.wav.age");
        let original = fs::read(&first).unwrap();
        fs::write(&second, &original).unwrap();
        rig.hear(500, &samples);
        let Status::Interrupted {
            reason: Interruption::Storage,
            saved: Some(saved),
        } = rig.wait_until_ended()
        else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(saved.duration_ms, SEGMENT_SECONDS as u64 * 1000);
        assert!(fs::read(first).unwrap() == original);
        assert!(fs::read(second).unwrap() == original);
        assert!(!folder.join("audio-000002.wav.age.partial").exists());
    }

    #[test]
    fn a_failed_save_after_stopping_is_not_reported_as_finished() {
        let rig = Rig::recording();
        rig.hear(0, &speech(7 * RATE as usize));
        let folder = rig.visits()[0].clone();
        rig.wait_for(|_| folder.join("audio-000001.wav.age").exists());
        // Blocks the next segment.
        fs::create_dir(folder.join("audio-000002.wav.age.partial")).unwrap();
        rig.recorder.stop();
        let status = rig.wait_until_ended();
        let Status::Interrupted {
            reason: Interruption::Storage,
            saved: Some(saved),
        } = status
        else {
            panic!("{status:?}");
        };
        assert_eq!(saved.duration_ms, 5000);
    }

    /// Permissions that let files be created and renamed in a folder but not
    /// let the folder be opened to sync it. `None` if this user bypasses them.
    #[cfg(unix)]
    fn unsyncable() -> Option<fs::Permissions> {
        use std::os::unix::fs::PermissionsExt;

        let restricted = fs::Permissions::from_mode(0o300);
        let probe = tempdir().unwrap();
        fs::set_permissions(probe.path(), restricted.clone()).unwrap();
        let bypassed = fs::File::open(probe.path()).is_ok();
        fs::set_permissions(probe.path(), fs::Permissions::from_mode(0o700)).unwrap();
        if bypassed {
            eprintln!("Skipping directory sync test because this user bypasses mode bits");
        }
        (!bypassed).then_some(restricted)
    }

    #[cfg(unix)]
    fn survives_sync_failure(
        rig: &Rig,
        restricted: fs::Permissions,
        event: impl FnOnce(),
        segments: &[&[i16]],
    ) {
        let folder = rig.visits()[0].clone();
        let permissions = fs::metadata(&folder).unwrap().permissions();
        fs::set_permissions(&folder, restricted).unwrap();
        event();
        let status = rig.wait_until_ended();
        fs::set_permissions(&folder, permissions).unwrap();

        assert!(!rig.is_listening());
        assert!(
            folder.join("key.age").is_file(),
            "published audio lost its key"
        );
        let Status::Interrupted {
            reason: Interruption::Storage,
            saved: Some(saved),
        } = status
        else {
            panic!("{status:?}");
        };
        assert_eq!(saved.folder, folder);
        assert_eq!(saved.duration_ms, duration_ms(segments));

        let opened = open_visit(&folder);
        assert_eq!(opened.segments, segments);
        assert_ended_by_storage(&opened.end.unwrap(), segments);
        assert_library_opens(rig.home.path(), segments, true);
    }

    fn duration_ms(segments: &[&[i16]]) -> u64 {
        segments.iter().map(|part| part.len() as u64).sum::<u64>() * 1000 / u64::from(RATE)
    }

    fn assert_ended_by_storage(end: &Value, segments: &[&[i16]]) {
        assert_eq!(end["segments"], segments.len());
        assert_eq!(end["durationMs"], duration_ms(segments));
        assert_eq!(end["interruption"], "storage");
    }

    fn assert_library_opens(home: &Path, segments: &[&[i16]], has_end: bool) {
        let listing = serde_json::to_value(saved_visits::list(home, &[]).unwrap()).unwrap();
        assert_eq!(listing["skipped"], 0);
        assert_eq!(listing["visits"].as_array().unwrap().len(), 1);
        let listed = &listing["visits"][0];
        assert_eq!(listed["audioFiles"], segments.len());
        assert_eq!(listed["hasEndFile"], has_end);

        let visit = unlock(home, listed["id"].as_str().unwrap()).unwrap();
        let details = serde_json::to_value(visit.details()).unwrap();
        let ending = if has_end {
            json!({ "kind": "interrupted", "reason": "storage" })
        } else {
            json!({ "kind": "noRecord" })
        };
        assert_eq!(details["ending"], ending);
        assert_eq!(details["durationMs"], duration_ms(segments));
        assert_eq!(details["playable"], true);
        assert_eq!(details["missingParts"], 0);
        assert_eq!(details["mismatched"], false);

        let mut position = 0;
        for segment in segments {
            assert!(
                visit.read_from(position).as_deref() == Some(*segment),
                "wrong audio at sample {position}"
            );
            position += segment.len() as u64;
        }
        assert_eq!(visit.total_samples(), position);
        assert!(visit.read_from(position).is_none_or(|rest| rest.is_empty()));
    }

    #[cfg(unix)]
    #[test]
    fn a_published_segment_survives_directory_sync_failure() {
        let Some(restricted) = unsyncable() else {
            return;
        };
        let rig = Rig::recording();
        let samples = speech(RATE as usize);
        let event = || {
            rig.hear(0, &samples);
            rig.recorder.stop();
        };
        survives_sync_failure(&rig, restricted, event, &[&samples]);
    }

    fn wait_for_first_saved_segment(rig: &Rig) {
        let segment_ms = SEGMENT_SECONDS as u64 * 1000;
        rig.wait_for(|status| matches!(status, Status::Recording(p) if p.elapsed_ms == segment_ms));
    }

    #[cfg(unix)]
    #[test]
    fn a_later_published_segment_survives_directory_sync_failure() {
        let Some(restricted) = unsyncable() else {
            return;
        };
        let rig = Rig::recording();
        let segment = SEGMENT_SECONDS * RATE as usize;
        let unsaved_tail = 500;
        let mut samples = speech(2 * segment + unsaved_tail);
        samples[segment..].reverse();
        rig.hear(0, &samples[..segment]);
        wait_for_first_saved_segment(&rig);
        let event = || rig.hear(500, &samples[segment..]);
        let expected = [&samples[..segment], &samples[segment..2 * segment]];
        survives_sync_failure(&rig, restricted, event, &expected);
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "mounts a temporary 16 MiB disk image with hdiutil"]
    fn a_full_volume_preserves_the_first_segment() {
        assert_eq!(assert_full_volume_recovery("HFS+", 16), (1, false));
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "mounts a temporary 64 MiB disk image with hdiutil"]
    fn a_full_apfs_volume_preserves_the_first_segment() {
        assert_full_volume_recovery("APFS", 64);
    }

    #[cfg(target_os = "macos")]
    fn assert_full_volume_recovery(filesystem: &str, size_mib: usize) -> (usize, bool) {
        use std::os::unix::fs::MetadataExt;

        let scratch = tempdir().unwrap();
        let image = scratch.path().join("test.dmg");
        let mount = scratch.path().join("volume");
        let create = Command::new("hdiutil")
            .args([
                "create",
                "-size",
                &format!("{size_mib}m"),
                "-fs",
                filesystem,
            ])
            .arg(&image)
            .status()
            .unwrap();
        assert!(create.success());
        let attach = Command::new("hdiutil")
            .args(["attach", "-nobrowse", "-mountpoint"])
            .arg(&mount)
            .arg(&image)
            .status()
            .unwrap();
        assert!(attach.success());

        let result = catch_unwind(|| {
            assert_ne!(
                fs::metadata(&mount).unwrap().dev(),
                fs::metadata(scratch.path()).unwrap().dev()
            );
            check_full_volume(&mount, size_mib)
        });
        let detach = Command::new("hdiutil")
            .arg("detach")
            .arg(&mount)
            .status()
            .unwrap();
        assert!(detach.success());
        result.unwrap_or_else(|error| std::panic::resume_unwind(error))
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires elevated DiskPart access to mount a temporary NTFS disk"]
    fn a_full_ntfs_volume_preserves_the_first_segment() {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};

        let scratch = tempdir().unwrap();
        let mount = scratch.path().join("volume");
        fs::create_dir(&mount).unwrap();
        let image = scratch.path().join("test.vhd");
        let script = scratch.path().join("diskpart.txt");
        let size_mib = 64;
        fs::write(
            &script,
            format!(
                "create vdisk file=\"{}\" maximum={size_mib} type=fixed\r\n\
                 select vdisk file=\"{}\"\r\nattach vdisk\r\ncreate partition primary\r\n\
                 format fs=ntfs quick label=ScribeTest\r\nassign mount=\"{}\"\r\n",
                image.display(),
                image.display(),
                mount.display()
            ),
        )
        .unwrap();
        let setup = Command::new("diskpart.exe")
            .arg("/s")
            .arg(&script)
            .status()
            .unwrap();
        let result = catch_unwind(|| {
            assert!(setup.success());
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            let attrs = fs::symlink_metadata(&mount).unwrap().file_attributes();
            assert_ne!(attrs & FILE_ATTRIBUTE_REPARSE_POINT, 0);
            check_full_volume(&mount, size_mib);
        });
        if image.exists() {
            let detach = Command::new("powershell.exe")
                .env("SCRIBE_TEST_VHD", &image)
                .args(["-NoProfile", "-NonInteractive", "-Command"])
                .arg(r#"
                    $ErrorActionPreference = 'Stop'
                    $path = $env:SCRIBE_TEST_VHD
                    if ((Get-DiskImage -ImagePath $path).Attached) {
                        Dismount-DiskImage -ImagePath $path
                    }
                    if ((Get-DiskImage -ImagePath $path).Attached) { throw 'Test VHD is still attached' }
                "#)
                .status()
                .unwrap();
            assert!(detach.success());
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                match fs::File::options().read(true).share_mode(0).open(&image) {
                    Ok(_) => break,
                    Err(e) if e.raw_os_error() == Some(32) && Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(100));
                    }
                    Err(e) => panic!("Cannot reopen detached test VHD exclusively: {e}"),
                }
            }
            fs::remove_file(&image).unwrap();
        }
        result.unwrap_or_else(|error| std::panic::resume_unwind(error));
    }

    #[cfg(any(target_os = "macos", windows))]
    fn check_full_volume(mount: &Path, size_mib: usize) -> (usize, bool) {
        use std::io::Write;

        let mut rig = Rig::new();
        rig.home = with_library(tempdir_in(mount).unwrap());
        let mut filler = tempfile::tempfile_in(mount).unwrap();
        rig.start(&rig.answer(true)).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        let segment = SEGMENT_SECONDS * RATE as usize;
        let audio: Vec<_> = (0..10 * segment).map(|n| n as i16).collect();
        let (first, rest) = audio.split_at(segment);
        rig.hear(0, first);
        wait_for_first_saved_segment(&rig);

        let block = [1; 4096];
        let blocks = size_mib * 1024 * 1024 / block.len();
        let full = (0..blocks).try_for_each(|_| filler.write_all(&block));
        assert_eq!(full.unwrap_err().kind(), io::ErrorKind::StorageFull);
        rig.hear(500, rest);
        let status = rig.wait_until_ended();
        let Status::Interrupted {
            reason: Interruption::Storage,
            saved: Some(saved),
        } = status
        else {
            panic!("{status:?}");
        };
        assert!(!rig.is_listening());
        assert_no_plaintext(rig.home.path(), &audio);
        let opened = open_visit(&saved.folder);
        let count = opened.segments.len();
        assert!((1..=audio.len() / segment).contains(&count));
        let expected: Vec<_> = audio.chunks_exact(segment).take(count).collect();
        assert_eq!(saved.duration_ms, duration_ms(&expected));
        if let Some(end) = &opened.end {
            assert_ended_by_storage(end, &expected);
        }
        let has_end = opened.end.is_some();
        assert_library_opens(rig.home.path(), &expected, has_end);
        (count, has_end)
    }

    pub(crate) fn assert_no_plaintext(folder: &Path, audio: &[i16]) {
        const STRETCH: usize = 16;
        let pcm: Vec<u8> = audio.iter().flat_map(|s| s.to_le_bytes()).collect();
        let stretches: HashSet<_> = pcm.as_chunks::<STRETCH>().0.iter().copied().collect();
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                assert_no_plaintext(&path, audio);
                continue;
            }
            let bytes = fs::read(&path).unwrap();
            let is_public = path.extension() == Some("txt".as_ref()) || bytes.is_empty();
            let is_locked = bytes.starts_with(b"age-encryption.org/v1\n");
            assert!(is_locked || is_public, "{path:?}");
            assert!(
                !bytes
                    .windows(12)
                    .any(|w| w.starts_with(b"RIFF") && w.ends_with(b"WAVE")),
                "WAV in {path:?}"
            );
            let leaked = bytes.windows(STRETCH).any(|w| stretches.contains(w));
            assert!(!leaked, "audio samples in {path:?}");
        }
    }

    fn assert_save_failure_keeps(kept: usize, failed_segment: u32, stage: Stage, effect: Effect) {
        let fault = Fault::new(failed_segment, stage, effect);
        let rig = Rig::recording_with(FakeState {
            fault_on_recording_thread: Some(fault.clone()),
            ..FakeState::default()
        });
        let audio = rising_audio_with_partial_tail();
        rig.hear(0, &audio);
        let status = rig.wait_until_ended();
        assert!(!rig.is_listening());
        rig.hear(500, &speech(100));
        thread::sleep(TICK * 2);
        assert_eq!(rig.recorder.status(), status);
        assert_eq!(rig.times_opened(), 1);
        assert_no_plaintext(rig.home.path(), &audio);

        let Status::Interrupted {
            reason: Interruption::Storage,
            saved,
        } = status
        else {
            panic!("{status:?}");
        };
        if kept == 0 {
            assert_eq!(fault.hits(), 1);
            assert_eq!(saved, None);
            let left: Vec<_> = rig.visits().iter().map(|v| file_names(v)).collect();
            assert!(left.is_empty(), "left a visit without audio: {left:?}");
            return;
        }

        let segments: Vec<_> = audio
            .chunks(SEGMENT_SECONDS * RATE as usize)
            .take(kept)
            .collect();
        let saved = saved.unwrap();
        assert_eq!(saved.duration_ms, duration_ms(&segments));
        let opened = open_visit(&saved.folder);
        assert!(opened.segments == segments, "wrong audio");
        let has_end = !matches!(effect, Effect::DiskStaysFull);
        let failed_writes = if has_end { 1 } else { 2 };
        assert_eq!(fault.hits(), failed_writes);
        assert_eq!(opened.end.is_some(), has_end);
        if let Some(end) = opened.end {
            assert_ended_by_storage(&end, &segments);
        }
        assert_library_opens(rig.home.path(), &segments, has_end);
    }

    fn file_names(folder: &Path) -> Vec<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    const DISK_FULL: Effect = Effect::FailOnce(io::ErrorKind::StorageFull);
    const DISK_ERROR: Effect = Effect::FailOnce(io::ErrorKind::Other);

    #[test]
    fn a_partly_written_segment_is_dropped() {
        assert_save_failure_keeps(0, 1, Stage::PartialWrite, DISK_FULL);
        assert_save_failure_keeps(1, 2, Stage::PartialWrite, DISK_FULL);
    }

    #[test]
    fn a_segment_that_cannot_be_synced_is_dropped() {
        assert_save_failure_keeps(0, 1, Stage::FileSync, DISK_FULL);
        assert_save_failure_keeps(1, 2, Stage::FileSync, DISK_ERROR);
    }

    #[test]
    fn a_first_segment_that_cannot_be_renamed_leaves_nothing_behind() {
        assert_save_failure_keeps(0, 1, Stage::Rename, DISK_FULL);
    }

    #[test]
    fn a_later_segment_that_cannot_be_renamed_is_dropped() {
        assert_save_failure_keeps(1, 2, Stage::Rename, DISK_ERROR);
    }

    #[test]
    fn a_renamed_segment_is_kept_when_the_folder_cannot_be_synced() {
        assert_save_failure_keeps(1, 1, Stage::FolderSync, DISK_ERROR);
        assert_save_failure_keeps(2, 2, Stage::FolderSync, DISK_FULL);
    }

    #[test]
    fn a_disk_that_stays_full_keeps_the_audio_without_an_end_record() {
        assert_save_failure_keeps(0, 1, Stage::PartialWrite, Effect::DiskStaysFull);
        assert_save_failure_keeps(2, 3, Stage::PartialWrite, Effect::DiskStaysFull);
    }

    const CRASH_CHILD_DIR: &str = "PATIENT_SIDE_SCRIBE_CRASH_TEST_DIR";
    const CRASH_EXIT_CODE: i32 = 86;
    const CRASH_SEGMENTS: usize = 3;
    const SAVED_SECONDS: usize = CRASH_SEGMENTS * SEGMENT_SECONDS;

    fn crash_child_args(test: &str) -> [String; 3] {
        let test = format!("recording::tests::{test}");
        [test, "--exact".into(), "--nocapture".into()]
    }

    fn rising_audio_with_partial_tail() -> Vec<i16> {
        let samples = SAVED_SECONDS * RATE as usize + RATE as usize / 2;
        (0..samples).map(|n| (n / 4) as i16).collect()
    }

    #[derive(Clone, Copy)]
    enum CrashAt {
        BetweenSegments,
        DuringThirdSegment(Stage),
    }

    fn record_then_die(test: &str, dir: &Path, crash: CrashAt) -> ! {
        assert!(
            env::args().skip(1).eq(crash_child_args(test))
                && same_file::is_same_file(env::current_dir().unwrap(), dir).unwrap(),
            "refusing to exit outside the isolated recording test child"
        );
        let fault = match crash {
            CrashAt::BetweenSegments => None,
            CrashAt::DuringThirdSegment(stage) => {
                Some(Fault::new(3, stage, Effect::Exit(CRASH_EXIT_CODE)))
            }
        };
        let rig = Rig {
            home: with_library(tempdir_in(dir).unwrap()),
            ..Rig::with(FakeState {
                fault_on_recording_thread: fault,
                ..FakeState::default()
            })
        };
        rig.start(&rig.answer(true)).unwrap();
        rig.wait_for(|status| matches!(status, Status::Recording(_)));
        let audio = rising_audio_with_partial_tail();
        rig.hear(0, &audio);
        let input_ms = audio.len() as u64 * 1000 / u64::from(RATE);
        rig.wait_for(|status| matches!(status, Status::Recording(p) if p.elapsed_ms == input_ms));
        assert!(
            matches!(crash, CrashAt::BetweenSegments),
            "the fault did not happen"
        );

        let id = only_entry(&rig.home.path().join("Patient Side Scribe/visits"));
        let unlocked = unlock(rig.home.path(), id.file_name().unwrap().to_str().unwrap());
        assert_eq!(unlocked.err(), Some(LibraryError::InUse));
        // process::exit skips Rust destructors, leaving the recording unfinished.
        process::exit(CRASH_EXIT_CODE)
    }

    fn only_entry(folder: &Path) -> PathBuf {
        let mut entries = fs::read_dir(folder).unwrap();
        let path = entries.next().unwrap().unwrap().path();
        assert!(entries.next().is_none());
        path
    }

    pub(crate) fn wait_for_recording_child(mut child: process::Child) -> process::ExitStatus {
        let start = Instant::now();
        loop {
            if let Some(exit) = child.try_wait().unwrap() {
                return exit;
            }
            if start.elapsed() > Duration::from_secs(90) {
                child.kill().unwrap();
                child.wait().unwrap();
                panic!("the recording process did not exit");
            }
            thread::sleep(TICK);
        }
    }

    fn run_crash_child(test: &str, crash: CrashAt) -> TempDir {
        if let Some(dir) = env::var_os(CRASH_CHILD_DIR) {
            record_then_die(test, Path::new(&dir), crash);
        }

        let dir = tempdir().unwrap();
        let child = Command::new(env::current_exe().unwrap())
            .args(crash_child_args(test))
            .current_dir(dir.path())
            .env(CRASH_CHILD_DIR, dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let exit = wait_for_recording_child(child);
        assert_eq!(exit.code(), Some(CRASH_EXIT_CODE), "{exit}");

        dir
    }

    fn assert_crash_keeps(kept: usize, test: &str, crash: CrashAt) -> (TempDir, PathBuf) {
        let dir = run_crash_child(test, crash);
        let home = only_entry(dir.path());
        let audio = rising_audio_with_partial_tail();
        assert_no_plaintext(&home, &audio);
        let segments: Vec<_> = audio
            .chunks(SEGMENT_SECONDS * RATE as usize)
            .take(kept)
            .collect();
        assert_library_opens(&home, &segments, false);
        let folder = only_entry(&home.join("Patient Side Scribe/visits"));
        (dir, folder)
    }

    fn decrypt_partial_third_segment(folder: &Path) -> Option<Vec<i16>> {
        assert!(!folder.join("audio-000003.wav.age").exists());
        let ciphertext = fs::read(folder.join("audio-000003.wav.age.partial")).unwrap();
        let wav = age::decrypt(&open_key(folder), &ciphertext).ok()?;
        Some(samples_in(&wav))
    }

    #[cfg(target_os = "macos")]
    fn keeps_computer_awake() -> bool {
        let owner = format!("pid {}(", process::id());
        system_report("pmset", &["-g", "assertions"])
            .lines()
            .any(|line| line.contains(&owner) && line.contains("PreventUserIdleSystemSleep"))
    }

    #[cfg(windows)]
    fn keeps_computer_awake() -> bool {
        let program = env::current_exe().unwrap();
        let name = program.file_name().unwrap().to_str().unwrap();
        system_report("powercfg", &["/requests"]).contains(name)
    }

    #[cfg(any(target_os = "macos", windows))]
    fn system_report(command: &str, args: &[&str]) -> String {
        let output = Command::new(command).args(args).output().unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Ends recordings in different ways and asks `is_awake` before, during,
    /// and after each one.
    fn assert_awake_only_while_recording(
        rig: impl Fn(FakeState) -> Rig,
        is_awake: impl Fn(&Rig) -> bool,
    ) {
        let waiting = rig(FakeState {
            prompt_unanswered: true.into(),
            ..FakeState::default()
        });
        waiting.start(&waiting.answer(true)).unwrap();
        assert!(!is_awake(&waiting));
        waiting.recorder.stop();
        waiting.wait_until_ended();
        assert!(!is_awake(&waiting));

        type End = fn(&Rig);
        let endings: [(&str, End); 5] = [
            ("stopped", |rig| rig.recorder.stop()),
            ("disconnected", |rig| {
                microphone::report(&rig.signals(), ErrorKind::DeviceNotAvailable);
            }),
            ("slept", |rig| rig.hear(60_000, &speech(RATE as usize))),
            ("closed", |rig| rig.recorder.shut_down()),
            ("storage failed", |rig| {
                rig.hear(500, &speech(SEGMENT_SECONDS * RATE as usize));
            }),
        ];
        for (name, end) in endings {
            let full_disk = Fault::new(1, Stage::PartialWrite, Effect::DiskStaysFull);
            let rig = rig(FakeState {
                fault_on_recording_thread: (name == "storage failed").then_some(full_disk),
                ..FakeState::default()
            })
            .started();
            rig.hear(0, &speech(RATE as usize / 2));
            let status = rig.wait_for(
                |status| matches!(status, Status::Recording(progress) if progress.elapsed_ms == 500),
            );
            assert!(
                matches!(status, Status::Recording(progress) if !progress.may_sleep),
                "{status:?}"
            );
            assert!(is_awake(&rig), "{name}");
            end(&rig);
            rig.wait_until_ended();
            assert!(!is_awake(&rig), "{name}");
        }
    }

    #[test]
    fn the_computer_stays_awake_only_while_recording() {
        assert_awake_only_while_recording(Rig::with, |rig| {
            rig.microphone.0.awake.load(Ordering::SeqCst) == 1
        });
    }

    #[test]
    #[cfg(any(target_os = "macos", windows))]
    #[ignore = "asks the system about this whole process, so run it alone, and as an administrator on Windows"]
    fn the_system_lists_the_request_only_while_recording() {
        assert_awake_only_while_recording(
            |state| Rig::staying_awake_with(state, StayAwake::begin),
            |rig| {
                if !matches!(rig.recorder.status(), Status::Recording(_)) {
                    return keeps_computer_awake();
                }
                // A slow OS query must not trip the recording's input stall timer.
                let query = thread::spawn(keeps_computer_awake);
                let mut at_ms = 500;
                while !query.is_finished() {
                    thread::sleep(Duration::from_millis(100));
                    rig.hear(at_ms, &[0; 8]);
                    at_ms += 1;
                }
                query.join().unwrap()
            },
        );
    }

    #[test]
    fn a_refusal_to_stay_awake_warns_throughout_and_keeps_the_recording() {
        let rig = Rig::with(FakeState {
            refuses_to_stay_awake: true,
            ..FakeState::default()
        });
        rig.start(&rig.answer(true)).unwrap();
        // Checks every status it sees, including the first.
        let recorded = |elapsed_ms| {
            rig.wait_for(|status| {
                let Status::Recording(progress) = status else {
                    assert_eq!(*status, Status::Starting);
                    return false;
                };
                assert!(progress.may_sleep, "{status:?}");
                progress.elapsed_ms == elapsed_ms
            });
        };
        recorded(0);
        let audio = speech(RATE as usize);
        for (index, buffer) in audio.chunks(RATE as usize / 2).enumerate() {
            let start = index as u64 * 500;
            rig.hear(start, buffer);
            recorded(start + 500);
        }

        rig.recorder.stop();
        let Status::Finished { saved } = rig.wait_until_ended() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(open_visit(&saved.folder).segments, [audio]);
    }

    #[test]
    fn completed_segments_survive_abrupt_process_death() {
        let test = "completed_segments_survive_abrupt_process_death";
        assert_crash_keeps(CRASH_SEGMENTS, test, CrashAt::BetweenSegments);
    }

    #[test]
    fn dying_during_a_write_keeps_the_segments_before_it() {
        let test = "dying_during_a_write_keeps_the_segments_before_it";
        let (_dir, folder) =
            assert_crash_keeps(2, test, CrashAt::DuringThirdSegment(Stage::PartialWrite));
        assert_eq!(decrypt_partial_third_segment(&folder), None);
    }

    #[test]
    fn dying_before_a_rename_keeps_the_segments_before_it() {
        let test = "dying_before_a_rename_keeps_the_segments_before_it";
        let (_dir, folder) =
            assert_crash_keeps(2, test, CrashAt::DuringThirdSegment(Stage::Rename));
        let segment = SEGMENT_SECONDS * RATE as usize;
        let third = &rising_audio_with_partial_tail()[2 * segment..3 * segment];
        assert!(decrypt_partial_third_segment(&folder).as_deref() == Some(third));
    }

    #[test]
    fn reports_silence_and_possible_gaps_while_recording() {
        let rig = Rig::recording();
        rig.hear(0, &vec![0; 4 * RATE as usize]);
        microphone::report(&rig.signals(), ErrorKind::RealtimeDenied);
        microphone::report(&rig.signals(), ErrorKind::Xrun);
        rig.wait_for(
            |status| matches!(status, Status::Recording(p) if p.quiet && p.possible_gaps == 1),
        );
        rig.hear(100, &speech(RATE as usize));
        rig.wait_for(|status| matches!(status, Status::Recording(p) if !p.quiet));
        rig.recorder.stop();
        let Status::Finished { saved } = rig.wait_until_ended() else {
            panic!("{:?}", rig.recorder.status());
        };
        assert_eq!(saved.possible_gaps, 1);
        assert_eq!(open_visit(&saved.folder).end.unwrap()["possibleGaps"], 1);
    }

    #[cfg(unix)]
    #[test]
    fn refuses_a_linked_folder_before_opening_the_microphone() {
        let rig = Rig::new();
        let elsewhere = tempdir().unwrap();
        let folder = rig.home.path().join("Patient Side Scribe");
        std::os::unix::fs::symlink(elsewhere.path(), folder.join("visits")).unwrap();
        rig.start(&rig.answer(true)).unwrap();
        assert_eq!(
            rig.wait_until_ended(),
            Status::Interrupted {
                reason: Interruption::Storage,
                saved: None
            }
        );
        assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);

        let target = elsewhere.path().join("target");
        fs::rename(&folder, &target).unwrap();
        std::os::unix::fs::symlink(&target, &folder).unwrap();
        let refused = Err(StartError::LibraryNotReady);
        assert_eq!(rig.start(&rig.answer(true)), refused);
        assert_eq!(rig.times_opened(), 0);
    }

    fn unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }
}
