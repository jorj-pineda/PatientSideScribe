//! Holds everything that is unlocked: the library's private key, at most one
//! open visit, and at most one transcription. The keys stay here. The interface
//! gets details and a position, never a key or the audio.
//!
//! Going idle drops the library's key and the open visit. A transcription goes
//! on with the key for its own visit. Every other lock ends it too.

use std::{
    path::Path,
    sync::{
        mpsc::{self, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard, PoisonError, TryLockError, Weak,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use age::{pq, secrecy::SecretString};
use serde::Serialize;

use crate::{
    library_key::{self, KeyError, KeyState, Setup},
    models::{ModelError, Task},
    playback::{Playback, Player, Speaker},
    recovery_code::RecoveryCode,
    saved_visits::{
        self, ClaimedVisit, LibraryError, Listing, UnlockedVisit, VisitDetails, VisitId, VisitKey,
    },
    transcript_file::SavedTranscript,
    transcription::{Job, Status, TranscriptionError, Worker},
};

const IDLE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Timed waits can pause during sleep. Recheck the wall clock soon after wake.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);
const RELEASE_CHECK: Duration = Duration::from_millis(1);

pub struct Library {
    speaker: Box<dyn Speaker>,
    /// One passphrase or code at a time, because each check needs 256 MiB.
    checking: Mutex<()>,
    shared: Arc<Shared>,
}

struct Shared {
    clock: Box<dyn Fn() -> Moment + Send + Sync>,
    state: Mutex<State>,
}

/// `Instant` can stand still while the computer sleeps, and the patient can
/// change the system time.
#[derive(Clone, Copy)]
struct Moment {
    awake: Instant,
    wall: SystemTime,
}

impl Moment {
    fn now() -> Self {
        Self {
            awake: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    fn since(self, earlier: Self) -> Duration {
        let awake = self.awake.saturating_duration_since(earlier.awake);
        let wall = self.wall.duration_since(earlier.wall);
        awake.max(wall.unwrap_or_default())
    }
}

#[derive(Default)]
struct State {
    /// Goes up whenever something locks or closes, so an unlock that was
    /// overtaken is thrown away.
    generation: u64,
    session: Option<Session>,
    /// Stays after the work has ended, to say how it went.
    transcription: Option<Transcription>,
    /// The thread of the latest transcription, which can outlast it.
    worker: Option<(VisitId, Worker)>,
    /// Closed and waiting for that thread before their files go.
    deleting: Vec<(VisitId, VisitKey)>,
    setup: Option<Arc<Setup>>,
}

/// Holds the library's key, an open visit, or both. A visit from version 1 or 2
/// opens with its own passphrase, with or without the library.
struct Session {
    key: Option<pq::Identity>,
    player: Option<Player>,
    last_active: Moment,
    last_position_samples: u64,
    _watchdog_keepalive: Sender<()>,
}

struct Transcription {
    visit_id: VisitId,
    job: Job,
}

/// Nothing here comes from inside a visit.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryView {
    key_state: KeyState,
    unlocked: bool,
    transcription: Option<TranscriptionView>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct TranscriptionView {
    visit_id: VisitId,
    status: Status,
}

impl Session {
    fn touch(&mut self, now: Moment) {
        self.last_position_samples = self.position_samples();
        self.last_active = now;
    }

    fn position_samples(&mut self) -> u64 {
        self.player.as_mut().map_or(0, Player::position_samples)
    }
}

impl State {
    /// Silences playback and stops transcription before it returns. The model
    /// can still be finishing its last step, but without a key or the visit, so
    /// nothing more is saved. What stopped it stays, to tell the patient.
    fn lock(&mut self) {
        self.generation += 1;
        self.setup = None;
        let visits = [
            self.session
                .take()
                .and_then(|session| session.player)
                .map(|player| {
                    let visit = Arc::downgrade(player.visit());
                    drop(player);
                    visit
                }),
            self.stop_transcription(None),
        ];
        visits.into_iter().flatten().for_each(wait_until_dropped);
        self.transcription
            .take_if(|t| t.job.status() == Status::Done);
    }

    /// Stops the transcription of this visit, or any, if one is running. Its
    /// key is gone once nobody holds the returned visit.
    fn stop_transcription(&self, id: Option<&VisitId>) -> Option<Weak<UnlockedVisit>> {
        let running = self.transcription.as_ref();
        let running = running.filter(|t| id.is_none_or(|id| t.visit_id == *id))?;
        running.job.stop(TranscriptionError::Locked).ok()
    }

    fn forget_transcription(&mut self, id: &VisitId) -> Option<Transcription> {
        self.transcription.take_if(|t| t.visit_id == *id)
    }

    /// Closes the open visit. The library stays unlocked.
    fn close_visit(&mut self) {
        self.generation += 1;
        let Some(player) = self.take_player() else {
            return;
        };
        let details = player.details().clone();
        drop(player);
        // Closing a visit with its own passphrase locks it.
        if details.key == VisitKey::Passphrase {
            if let Some(visit) = self.stop_transcription(Some(&details.id)) {
                wait_until_dropped(visit);
            }
        }
    }

    fn take_player(&mut self) -> Option<Player> {
        let session = self.session.as_mut()?;
        let player = session.player.take();
        if session.key.is_none() {
            self.session = None;
        }
        player
    }

    fn check_idle_time(&mut self, now: Moment) {
        let Some(session) = &mut self.session else {
            return;
        };
        if now.since(session.last_active) >= IDLE_LIMIT {
            self.generation += 1;
            self.session = None;
        } else if session.position_samples() != session.last_position_samples {
            session.touch(now);
        }
    }

    fn player(&mut self, id: &VisitId) -> Result<&mut Player, LibraryError> {
        let player = self.session.as_mut().and_then(|s| s.player.as_mut());
        player
            .filter(|player| player.details().id == *id)
            .ok_or(LibraryError::Locked)
    }

    fn library_key(&self) -> Result<&pq::Identity, LibraryError> {
        let key = self.session.as_ref().and_then(|s| s.key.as_ref());
        key.ok_or(LibraryError::Locked)
    }

    /// The visit that is being transcribed right now, if it is this one.
    fn transcribing(&self, id: &VisitId) -> Option<Arc<UnlockedVisit>> {
        let transcription = self.transcription.as_ref()?;
        (transcription.visit_id == *id)
            .then(|| transcription.job.visit())
            .flatten()
    }

    fn held(&self) -> Vec<(VisitId, VisitKey)> {
        let player = self.session.as_ref().and_then(|s| s.player.as_ref());
        let open = player.map(|player| player.visit().clone());
        let transcribing = self.transcription.as_ref().and_then(|t| t.job.visit());
        [open, transcribing]
            .into_iter()
            .flatten()
            .map(|visit| (visit.details().id.clone(), visit.details().key))
            .chain(self.deleting.iter().cloned())
            .collect()
    }
}

/// The transcription thread can still be in the middle of one read.
fn wait_until_dropped(visit: Weak<UnlockedVisit>) {
    while visit.strong_count() > 0 {
        thread::sleep(RELEASE_CHECK);
    }
}

impl Shared {
    fn state_after_expiry(&self) -> MutexGuard<'_, State> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.check_idle_time((self.clock)());
        state
    }
}

fn spawn_auto_lock(shared: Weak<Shared>) -> std::io::Result<Sender<()>> {
    let (session, ended) = mpsc::channel();
    thread::Builder::new()
        .name("auto-lock".into())
        .spawn(move || {
            while ended.recv_timeout(WATCH_INTERVAL) == Err(RecvTimeoutError::Timeout) {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                drop(shared.state_after_expiry());
            }
        })?;
    Ok(session)
}

impl Library {
    pub fn new(speaker: impl Speaker + 'static) -> Self {
        Self::with_clock(speaker, Moment::now)
    }

    fn with_clock(
        speaker: impl Speaker + 'static,
        clock: impl Fn() -> Moment + Send + Sync + 'static,
    ) -> Self {
        Self {
            speaker: Box::new(speaker),
            checking: Mutex::default(),
            shared: Arc::new(Shared {
                clock: Box::new(clock),
                state: Mutex::default(),
            }),
        }
    }

    pub fn view(&self, home: &Path) -> Result<LibraryView, KeyError> {
        let (held, unlocked, transcription) = {
            let state = self.shared.state_after_expiry();
            let transcription = state.transcription.as_ref().map(|t| TranscriptionView {
                visit_id: t.visit_id.clone(),
                status: t.job.status(),
            });
            (state.held(), state.library_key().is_ok(), transcription)
        };
        Ok(LibraryView {
            key_state: library_key::state(home, &held)?,
            unlocked,
            transcription,
        })
    }

    pub fn list(&self, home: &Path) -> Result<Listing, LibraryError> {
        let held = self.shared.state_after_expiry().held();
        saved_visits::list(home, &held)
    }

    /// `None` while another passphrase or code is being checked.
    fn start_check(&self) -> Option<MutexGuard<'_, ()>> {
        match self.checking.try_lock() {
            Ok(guard) => Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// Returns the recovery code to show. An earlier setup is forgotten.
    pub fn begin_setup(
        &self,
        home: &Path,
        passphrase: SecretString,
    ) -> Result<SecretString, KeyError> {
        let mut state = self.shared.state_after_expiry();
        state.setup = None;
        let setup = Setup::begin(home, passphrase, &state.held())?;
        let code = setup.code().secret().clone();
        state.setup = Some(Arc::new(setup));
        Ok(code)
    }

    /// Creates the library once the patient has typed the code back. After an
    /// error that leaves nothing behind, the same code can be tried again.
    pub fn finish_setup(&self, home: &Path, typed_code: &str) -> Result<(), KeyError> {
        let _one_at_a_time = self.start_check().ok_or(KeyError::Busy)?;
        let (setup, held) = {
            let state = self.shared.state_after_expiry();
            (state.setup.clone().ok_or(KeyError::NoSetup)?, state.held())
        };
        setup.finish(home, typed_code, &held)?;
        self.cancel_setup();
        Ok(())
    }

    pub fn cancel_setup(&self) {
        self.shared.state_after_expiry().setup = None;
    }

    pub fn reset_passphrase(
        &self,
        home: &Path,
        code: SecretString,
        passphrase: SecretString,
        is_recording: impl FnOnce() -> bool,
    ) -> Result<(), KeyError> {
        let _one_at_a_time = self.start_check().ok_or(KeyError::Busy)?;
        if is_recording() {
            return Err(KeyError::Recording);
        }
        let code = RecoveryCode::parse(age::secrecy::ExposeSecret::expose_secret(&code))
            .ok_or(KeyError::CannotUnlock)?;
        library_key::reset_passphrase(home, &code, passphrase)
    }

    /// Forgets every key, stops playback, and cancels a transcription, a setup,
    /// or an unlock in progress.
    pub fn lock(&self) {
        self.shared.state_after_expiry().lock();
    }

    /// Unlocks the library once for all its visits.
    ///
    /// `is_recording` is asked only after this attempt has its generation. A
    /// recording that starts later locks the library and so cancels it.
    pub fn unlock(
        &self,
        home: &Path,
        passphrase: SecretString,
        is_recording: impl FnOnce() -> bool,
    ) -> Result<(), KeyError> {
        let _one_at_a_time = self.start_check().ok_or(KeyError::Busy)?;
        let generation = self.shared.state_after_expiry().generation;
        if is_recording() {
            return Err(KeyError::Recording);
        }
        let key = library_key::unlock(home, passphrase)?;
        let mut state = self.shared.state_after_expiry();
        if state.generation != generation {
            return Err(KeyError::Locked);
        }
        self.session(&mut state)?.key = Some(key);
        Ok(())
    }

    /// The current session or a new one. Counts as activity.
    fn session<'a>(&self, state: &'a mut State) -> std::io::Result<&'a mut Session> {
        let now = (self.shared.clock)();
        let session = match state.session.take() {
            Some(session) => session,
            None => Session {
                key: None,
                player: None,
                last_active: now,
                last_position_samples: 0,
                _watchdog_keepalive: spawn_auto_lock(Arc::downgrade(&self.shared))?,
            },
        };
        let session = state.session.insert(session);
        session.touch(now);
        Ok(session)
    }

    /// Closes the current visit, then opens this one. It starts paused. A visit
    /// from version 1 or 2 needs its own passphrase. Any other needs the
    /// library to be unlocked. `is_recording` works as in `unlock`.
    pub fn open(
        &self,
        home: &Path,
        id: &VisitId,
        passphrase: Option<SecretString>,
        is_recording: impl FnOnce() -> bool,
    ) -> Result<VisitDetails, LibraryError> {
        let _one_at_a_time = self.start_check().ok_or(LibraryError::Busy)?;
        let (generation, transcribing) = {
            let mut state = self.shared.state_after_expiry();
            state.close_visit();
            let visit = state.transcribing(id);
            (state.generation, visit.map(|v| v.locked_key().clone()))
        };
        if is_recording() {
            return Err(LibraryError::Recording);
        }
        let open_key = |locked: &saved_visits::LockedKey| match passphrase {
            Some(passphrase) => locked.open_with_passphrase(passphrase),
            None => locked.open_with_library(self.shared.state_after_expiry().library_key()?),
        };
        // A transcription already holds its visit, including the file lock.
        let (identity, opened) = match transcribing {
            Some(locked_key) => (open_key(&locked_key)?, None),
            None => {
                let claimed = ClaimedVisit::claim(home, id)?;
                let identity = open_key(claimed.locked_key())?;
                (identity.clone(), Some(claimed.unlock(identity)?))
            }
        };

        let mut state = self.shared.state_after_expiry();
        if state.generation != generation {
            return Err(LibraryError::Locked);
        }
        let visit = match opened.map(Arc::new).or_else(|| state.transcribing(id)) {
            Some(visit) => visit,
            // The transcription has just ended.
            None => Arc::new(ClaimedVisit::claim(home, id)?.unlock(identity)?),
        };
        let details = visit.details().clone();
        self.session(&mut state)?.player = Some(Player::new(visit));
        Ok(details)
    }

    /// Closes the open visit. If it has its own passphrase, that locks it and
    /// ends its transcription.
    pub fn close(&self) {
        self.shared.state_after_expiry().close_visit();
    }

    pub fn play(&self, id: &VisitId) -> Result<Playback, LibraryError> {
        self.control(id, |player| player.play(&*self.speaker))
    }

    pub fn seek(&self, id: &VisitId, position_ms: u64) -> Result<Playback, LibraryError> {
        self.control(id, |player| player.seek(position_ms, &*self.speaker))
    }

    fn control(
        &self,
        id: &VisitId,
        action: impl FnOnce(&mut Player),
    ) -> Result<Playback, LibraryError> {
        let mut state = self.shared.state_after_expiry();
        let player = state.player(id)?;
        action(player);
        let playback = player.status();
        self.session(&mut state)?;
        Ok(playback)
    }

    pub fn pause(&self) {
        let mut state = self.shared.state_after_expiry();
        let Some(session) = &mut state.session else {
            return;
        };
        if let Some(player) = &mut session.player {
            player.pause();
            session.touch((self.shared.clock)());
        }
    }

    /// Counts as activity. Too late once the visit has locked.
    pub fn keep_open(&self, id: &VisitId) -> Result<(), LibraryError> {
        let mut state = self.shared.state_after_expiry();
        state.player(id)?;
        self.session(&mut state)?;
        Ok(())
    }

    pub fn status(&self, id: &VisitId) -> Result<Playback, LibraryError> {
        Ok(self.shared.state_after_expiry().player(id)?.status())
    }

    /// Waits until a stopped transcription, of this visit or of any, has let go
    /// of everything. Does not wait for one that is still wanted. Nothing is
    /// held meanwhile, so the library can still lock.
    fn wait_until_stopped(&self, id: Option<&VisitId>) {
        let worker = {
            let state = self.shared.state_after_expiry();
            let worker = state.worker.as_ref();
            worker
                .filter(|(visit, worker)| id.is_none_or(|id| visit == id) && worker.is_stopped())
                .map(|(_, worker)| worker.clone())
        };
        if let Some(worker) = worker {
            worker.wait();
        }
    }

    /// The saved transcript stays until the new one replaces it. `begin` claims
    /// the model once a stopped transcription has released it. `start` must
    /// return at once, because it runs while the library is held.
    pub fn transcribe(
        &self,
        id: &VisitId,
        begin: impl FnOnce() -> Result<Task, ModelError>,
        start: impl FnOnce(Arc<UnlockedVisit>, Task) -> Result<Job, TranscriptionError>,
    ) -> Result<(), TranscriptionError> {
        self.wait_until_stopped(None);
        let task = begin()?;
        let mut state = self.shared.state_after_expiry();
        let player = state.player(id).map_err(|_| TranscriptionError::Locked)?;
        let visit = player.visit().clone();
        let job = start(visit, task)?;
        state.worker = Some((id.clone(), job.worker()));
        state.transcription = Some(Transcription {
            visit_id: id.clone(),
            job,
        });
        self.session(&mut state)
            .map_err(|_| TranscriptionError::Failed)?;
        Ok(())
    }

    /// `None` if this visit has nothing to report. A saved transcript is no
    /// longer news after a lock other than going idle.
    pub fn transcription(&self, id: &VisitId) -> Result<Option<Status>, LibraryError> {
        let mut state = self.shared.state_after_expiry();
        state.player(id)?;
        let found = state.transcription.as_ref().filter(|t| t.visit_id == *id);
        Ok(found.map(|t| t.job.status()))
    }

    /// Returns the outcome if the transcription had already ended. Works while
    /// the library is locked, because the transcription can outlast it.
    pub fn cancel_transcription(&self, id: &VisitId) -> Option<Status> {
        let mut state = self.shared.state_after_expiry();
        let transcription = state.forget_transcription(id)?;
        let ended = transcription.job.stop(ModelError::Canceled.into()).err();
        drop(transcription);
        if let Some(session) = &mut state.session {
            session.touch((self.shared.clock)());
        }
        ended
    }

    /// Reads the file every time, so the interface shows what was really saved.
    pub fn saved_transcript(&self, id: &VisitId) -> Result<SavedTranscript, LibraryError> {
        Ok(self.shared.state_after_expiry().player(id)?.transcript())
    }

    /// Deletes the open visit. It ends up closed even if that fails. Forgets
    /// its key first, and then waits for its transcription to end.
    pub fn delete(&self, id: &VisitId) -> Result<(), LibraryError> {
        let visit = {
            let mut state = self.shared.state_after_expiry();
            let key = state.player(id)?.details().key;
            state.stop_transcription(Some(id));
            state.forget_transcription(id);
            state.generation += 1;
            let player = state.take_player().ok_or(LibraryError::Locked)?;
            let visit = player.into_visit().lock();
            state.deleting.push((id.clone(), key));
            visit
        };
        self.wait_until_stopped(Some(id));
        let deleted = visit.delete();
        let mut state = self.shared.state_after_expiry();
        state.deleting.retain(|(deleting, _)| deleting != id);
        deleted
    }

    /// Deletes a visit that is not open. No secret is needed, so the interface
    /// asks for a separate confirmation.
    pub fn delete_locked(
        &self,
        home: &Path,
        id: &VisitId,
        is_recording: impl FnOnce() -> bool,
    ) -> Result<(), LibraryError> {
        self.wait_until_stopped(Some(id));
        if is_recording() {
            return Err(LibraryError::Recording);
        }
        saved_visits::delete_locked(home, id)?;
        self.shared.state_after_expiry().forget_transcription(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        thread,
    };

    use tempfile::{tempdir, TempDir};

    use super::*;
    use crate::{
        library_key::synthetic::{code, LIBRARY, PASSPHRASE as LIBRARY_PASSPHRASE},
        models::{ModelError, ModelIdentity, ModelKind, ModelStore},
        overlap::{Interval, Overlap, OverlapCheck},
        playback::{OutputStream, Source},
        saved_visits::{synthetic::*, LibraryError},
        transcription::{Entry, Heard, Recognizer, SpokenLanguage},
        visit_folder::{audio_file, numbered_wav, TRANSCRIPT_FILE},
    };

    /// Stands in for an audio output. The test decides when it pulls samples.
    #[derive(Clone, Default)]
    struct FakeSpeaker(Arc<FakeState>);

    #[derive(Default)]
    struct FakeState {
        opened: AtomicUsize,
        closed: Arc<AtomicUsize>,
        broken: bool,
        source: Mutex<Option<Source>>,
    }

    struct Open(Arc<AtomicUsize>);

    impl Drop for Open {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Speaker for FakeSpeaker {
        fn open(&self, source: Source) -> Option<OutputStream> {
            if self.0.broken {
                return None;
            }
            self.0.opened.fetch_add(1, Ordering::SeqCst);
            *self.0.source.lock().unwrap() = Some(source);
            Some(Box::new(Open(self.0.closed.clone())))
        }
    }

    const MINUTE: Duration = Duration::from_secs(60);

    #[derive(Clone)]
    struct FakeClock(Arc<Mutex<Moment>>);

    impl FakeClock {
        fn advance(&self, time: Duration) {
            self.0.lock().unwrap().awake += time;
            self.sleep(time);
        }

        fn sleep(&self, time: Duration) {
            self.0.lock().unwrap().wall += time;
        }
    }

    struct Rig {
        clock: FakeClock,
        home: TempDir,
        folder: PathBuf,
        speaker: FakeSpeaker,
        library: Library,
        /// How many requests keep the computer awake.
        awake: Arc<AtomicUsize>,
    }

    impl Rig {
        fn new() -> Self {
            Self::with(FakeState::default())
        }

        fn with(state: FakeState) -> Self {
            let home = tempdir().unwrap();
            LIBRARY.install(home.path());
            let folder = save_with(home.path(), ID, &LIBRARY.identity.to_public()).folder;
            Self::with_visit(home, folder, state)
        }

        fn with_visit(home: TempDir, folder: PathBuf, state: FakeState) -> Self {
            let speaker = FakeSpeaker(Arc::new(state));
            let clock = FakeClock(Arc::new(Mutex::new(Moment::now())));
            let time = clock.0.clone();
            Self {
                clock,
                folder,
                home,
                library: Library::with_clock(speaker.clone(), move || *time.lock().unwrap()),
                speaker,
                awake: Arc::default(),
            }
        }

        /// A visit with its own passphrase, beside a library.
        fn older() -> Self {
            let home = tempdir().unwrap();
            LIBRARY.install(home.path());
            let folder = save(home.path(), ID).folder;
            Self::with_visit(home, folder, FakeState::default())
        }

        fn unlock_library(&self, passphrase: &str) -> Result<(), KeyError> {
            let home = self.home.path();
            self.library.unlock(home, passphrase.into(), || false)
        }

        /// Skips the passphrase check, which takes most of a second.
        fn unlock_library_quickly(&self) {
            let mut state = self.library.shared.state_after_expiry();
            let session = self.library.session(&mut state).unwrap();
            session.key = Some(LIBRARY.identity.clone());
        }

        fn open(&self, name: &str) -> Result<VisitDetails, LibraryError> {
            let home = self.home.path();
            self.library.open(home, &id(name), None, || false)
        }

        fn open_older(&self, name: &str) -> Result<VisitDetails, LibraryError> {
            let passphrase = Some(PASSPHRASE.into());
            let home = self.home.path();
            self.library.open(home, &id(name), passphrase, || false)
        }

        fn unlock(&self, name: &str) -> Result<VisitDetails, LibraryError> {
            self.unlock_library_quickly();
            self.open(name)
        }

        fn view(&self) -> LibraryView {
            self.library.view(self.home.path()).unwrap()
        }

        /// No key, no audio, and no file lock is left for this visit.
        fn assert_released(&self, name: &str) {
            drop(ClaimedVisit::claim(self.home.path(), &id(name)).unwrap());
        }

        fn unlocked() -> Self {
            let rig = Self::new();
            rig.unlock(ID).unwrap();
            rig
        }

        /// Short and already at 16 kHz, so transcribing it again and again is fast.
        fn brief() -> Self {
            let home = tempdir().unwrap();
            LIBRARY.install(home.path());
            let library = LIBRARY.identity.to_public();
            let writer = Writer::for_library(home.path(), ID, &library);
            let audio = numbered_wav(1, 16_000, &speech(1600)).unwrap();
            writer.write(&audio_file(1), &audio);
            let rig = Self::with_visit(home, writer.folder, FakeState::default());
            rig.unlock(ID).unwrap();
            rig
        }

        fn playing() -> Self {
            let rig = Self::unlocked();
            let playing = rig.library.play(&id(ID));
            assert_eq!(playing, Ok(Playback::Playing { position_ms: 0 }));
            assert_eq!(rig.pull(1000), speech(1000));
            rig
        }

        fn status(&self) -> Result<Playback, LibraryError> {
            self.library.status(&id(ID))
        }

        /// Waits until these samples have come out, at the recording's rate.
        fn pull(&self, count: usize) -> Vec<i16> {
            self.pull_at(count, RATE)
        }

        fn pull_at(&self, count: usize, rate: u32) -> Vec<i16> {
            let mut source = self.speaker.0.source.lock().unwrap();
            let source = source.as_mut().unwrap();
            let mut heard = Vec::new();
            let start = Instant::now();
            while heard.len() < count {
                assert!(start.elapsed() < Duration::from_secs(30));
                match source.ready() {
                    0 => thread::sleep(Duration::from_millis(1)),
                    _ => {
                        source.next_sample(rate);
                        heard.push(source.latest());
                    }
                }
            }
            heard
        }

        fn wait_for(&self, expected: Playback) {
            let start = Instant::now();
            while self.status() != Ok(expected) {
                assert!(
                    start.elapsed() < Duration::from_secs(30),
                    "{:?}",
                    self.status()
                );
                thread::sleep(Duration::from_millis(5));
            }
        }

        fn times_opened(&self) -> usize {
            self.speaker.0.opened.load(Ordering::SeqCst)
        }

        fn assert_silent(&self) {
            let closed = self.speaker.0.closed.load(Ordering::SeqCst);
            assert_eq!(closed, self.times_opened());
            let mut source = self.speaker.0.source.lock().unwrap();
            let source = source.as_mut().unwrap();
            assert!((0..100).all(|_| source.next_sample(RATE) == 0.0));
        }
    }

    #[test]
    fn plays_locks_and_deletes_a_recording_after_restart() {
        use crate::recording::tests::{record_visit, wait_for_recording_child, RATE as INPUT_RATE};
        use crate::saved_visits::list;
        use serde_json::{json, to_value};
        use std::{env, process::Command};

        const CHILD_HOME: &str = "PATIENT_SIDE_SCRIBE_RESTART_TEST_HOME";
        let audio: Vec<_> = (0..6 * INPUT_RATE).map(|n| (n / 2) as i16).collect();
        if let Some(home) = env::var_os(CHILD_HOME) {
            return record_visit(home.into(), &audio);
        }

        let home = tempdir().unwrap();
        let child = Command::new(env::current_exe().unwrap())
            .args([
                "--exact",
                "library::tests::plays_locks_and_deletes_a_recording_after_restart",
            ])
            .env(CHILD_HOME, home.path())
            .spawn()
            .unwrap();
        let exit = wait_for_recording_child(child);
        assert!(exit.success(), "{exit}");

        let listing = to_value(list(home.path(), &[]).unwrap()).unwrap();
        assert_eq!(listing["visits"].as_array().unwrap().len(), 1);
        let visit = &listing["visits"][0];
        assert_eq!(visit["audioFiles"], 2);
        assert_eq!(visit["hasEndFile"], true);
        let name = visit["id"].as_str().unwrap();
        let id = id(name);
        let path = folder(home.path(), name);
        let rig = Rig::with_visit(home, path, FakeState::default());
        assert_eq!(rig.library.play(&id), Err(LibraryError::Locked));
        assert_eq!(rig.open(name), Err(LibraryError::Locked));
        rig.unlock_library(LIBRARY_PASSPHRASE).unwrap();
        let details = to_value(rig.open(name).unwrap()).unwrap();
        assert_eq!(details["promptVersion"], "recording-2");
        assert_eq!(details["ending"]["kind"], "stopped");
        assert_eq!(details["durationMs"], 6000);
        rig.library.play(&id).unwrap();
        assert!(rig.pull_at(audio.len(), INPUT_RATE) == audio);

        rig.library.pause();
        rig.clock.advance(4 * MINUTE);
        assert!(rig.library.status(&id).is_ok());
        rig.clock.advance(MINUTE);
        assert_eq!(rig.library.play(&id), Err(LibraryError::Locked));
        assert_eq!(rig.library.delete(&id), Err(LibraryError::Locked));
        rig.unlock(name).unwrap();
        rig.library.delete(&id).unwrap();
        assert!(!rig.folder.exists());
        assert_eq!(
            to_value(list(rig.home.path(), &[]).unwrap()).unwrap(),
            json!({"visits": [], "skipped": 0})
        );
    }

    #[test]
    fn plays_every_sample_across_parts_and_then_starts_over() {
        let rig = Rig::unlocked();
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 0 }));
        assert_eq!(rig.times_opened(), 0);

        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(6000), speech(12_000)[..6000]);
        assert_eq!(rig.status(), Ok(Playback::Playing { position_ms: 6000 }));
        assert_eq!(rig.pull(6000), speech(12_000)[6000..]);
        rig.wait_for(Playback::Finished {
            position_ms: 12_000,
        });
        rig.assert_silent();

        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(10), speech(10));
    }

    #[test]
    fn pauses_and_continues_where_it_stopped() {
        let rig = Rig::playing();
        rig.library.pause();
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 1000 }));
        rig.assert_silent();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(5000), speech(12_000)[1000..6000]);
        assert_eq!(rig.library.play(&id(ID)), rig.status());
        assert_eq!(rig.times_opened(), 2);
    }

    #[test]
    fn seeking_keeps_playing_only_if_it_was_playing() {
        let rig = Rig::unlocked();
        assert_eq!(
            rig.library.seek(&id(ID), 9500),
            Ok(Playback::Paused { position_ms: 9500 })
        );
        assert_eq!(rig.times_opened(), 0);

        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(1000), speech(12_000)[9500..10_500]);
        assert_eq!(
            rig.library.seek(&id(ID), 2000),
            Ok(Playback::Playing { position_ms: 2000 })
        );
        assert_eq!(rig.pull(1000), speech(12_000)[2000..3000]);

        assert_eq!(
            rig.library.seek(&id(ID), u64::MAX),
            Ok(Playback::Paused {
                position_ms: 12_000
            })
        );
        rig.assert_silent();
    }

    #[test]
    fn stops_in_front_of_missing_and_damaged_parts() {
        let rig = Rig::new();
        damage(&rig.folder.join(audio_file(2)));
        rig.unlock(ID).unwrap();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(5000), speech(5000));
        let stopped = Playback::Unreadable {
            position_ms: 5000,
            until_ms: 10_000,
        };
        rig.wait_for(stopped);
        rig.assert_silent();

        // Playing again does not jump ahead. Only the patient can skip.
        rig.library.play(&id(ID)).unwrap();
        rig.wait_for(stopped);
        rig.library.seek(&id(ID), 10_000).unwrap();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(2000), speech(12_000)[10_000..]);
        rig.wait_for(Playback::Finished {
            position_ms: 12_000,
        });
    }

    #[test]
    fn a_lost_or_missing_output_stops_and_keeps_the_place() {
        let rig = Rig::playing();
        let signals = rig
            .speaker
            .0
            .source
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .signals();
        signals.output_lost();
        assert_eq!(rig.status(), Ok(Playback::OutputLost { position_ms: 1000 }));
        rig.assert_silent();

        let rig = Rig::with(FakeState {
            broken: true,
            ..FakeState::default()
        });
        rig.unlock(ID).unwrap();
        assert_eq!(
            rig.library.play(&id(ID)),
            Ok(Playback::OutputLost { position_ms: 0 })
        );
    }

    #[test]
    fn locking_silences_playback_and_forgets_the_visit() {
        let rig = Rig::playing();
        rig.library.lock();
        rig.assert_silent();
        let locked = Err(LibraryError::Locked);
        assert_eq!(rig.status(), locked);
        assert_eq!(rig.library.play(&id(ID)), locked);
        assert_eq!(rig.library.seek(&id(ID), 0), locked);
        assert_eq!(rig.library.delete(&id(ID)), Err(LibraryError::Locked));
        assert!(rig.folder.exists());
        assert_eq!(rig.times_opened(), 1);
        // The file lock is gone too.
        rig.unlock(ID).unwrap();
    }

    #[test]
    fn unlocks_once_for_every_visit() {
        let rig = Rig::new();
        save_with(rig.home.path(), OTHER_ID, &LIBRARY.identity.to_public());
        assert_eq!(rig.open(ID), Err(LibraryError::Locked));
        let wrong = rig.unlock_library("imaginary teapot paradE");
        assert_eq!(wrong, Err(KeyError::CannotUnlock));
        assert!(!rig.view().unlocked);

        rig.unlock_library(LIBRARY_PASSPHRASE).unwrap();
        assert!(rig.view().unlocked);
        for name in [ID, OTHER_ID, ID] {
            rig.open(name).unwrap();
            assert!(rig.library.play(&id(name)).is_ok());
        }
        // Closing a visit and failing to open one leave the library unlocked.
        rig.library.close();
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        let missing = "a".repeat(32);
        assert_eq!(rig.open(&missing), Err(LibraryError::NotFound));
        rig.open(OTHER_ID).unwrap();

        rig.library.lock();
        assert!(!rig.view().unlocked);
        for name in [ID, OTHER_ID] {
            assert_eq!(rig.open(name), Err(LibraryError::Locked));
        }
    }

    #[test]
    fn visits_with_their_own_passphrases_open_with_or_without_the_library() {
        let rig = Rig::older();
        save_with(rig.home.path(), OTHER_ID, &LIBRARY.identity.to_public());
        let wrong = Some("pretend hiccup diarY".into());
        let wrong = rig.library.open(rig.home.path(), &id(ID), wrong, || false);
        assert_eq!(wrong, Err(LibraryError::CannotUnlock));
        assert_eq!(rig.open_older(ID).unwrap().key, VisitKey::Passphrase);
        assert!(!rig.view().unlocked);
        assert_eq!(rig.open(OTHER_ID), Err(LibraryError::Locked));

        rig.unlock_library_quickly();
        // The library key does not open it.
        assert!(rig.open(ID).is_err());
        rig.open_older(ID).unwrap();
        assert_eq!(rig.open(OTHER_ID).unwrap().key, VisitKey::Library);
        assert_eq!(rig.library.play(&id(ID)), Err(LibraryError::Locked));

        rig.open_older(ID).unwrap();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(1000), speech(1000));
        rig.library.delete(&id(ID)).unwrap();
        assert!(!rig.folder.exists());
        assert!(rig.view().unlocked);
    }

    #[test]
    fn unlocking_the_library_keeps_an_older_visit_open() {
        let rig = Rig::older();
        rig.open_older(ID).unwrap();
        rig.unlock_library(LIBRARY_PASSPHRASE).unwrap();
        assert!(rig.status().is_ok());
    }

    #[test]
    fn a_setup_ends_when_the_library_locks() {
        let rig = Rig::with_visit(tempdir().unwrap(), PathBuf::new(), FakeState::default());
        let home = rig.home.path();
        let code = |rig: &Rig| rig.library.begin_setup(home, LIBRARY_PASSPHRASE.into());
        use age::secrecy::ExposeSecret;
        let first = code(&rig).unwrap();
        rig.library.lock();
        let finished = rig.library.finish_setup(home, first.expose_secret());
        assert_eq!(finished, Err(KeyError::NoSetup));

        // Only the latest code counts.
        let second = code(&rig).unwrap();
        let third = code(&rig).unwrap();
        let finished = rig.library.finish_setup(home, second.expose_secret());
        assert_eq!(finished, Err(KeyError::WrongCode));
        rig.library
            .finish_setup(home, third.expose_secret())
            .unwrap();
        assert_eq!(rig.view().key_state, KeyState::Ready);
        rig.unlock_library(LIBRARY_PASSPHRASE).unwrap();
        assert_eq!(code(&rig).err(), Some(KeyError::AlreadySetUp));
    }

    #[test]
    fn resets_a_forgotten_passphrase_and_plays_a_visit() {
        let rig = Rig::new();
        let reset = |code: &str, is_recording: bool| {
            let new = "invented walnut ferry".into();
            let home = rig.home.path();
            rig.library
                .reset_passphrase(home, code.into(), new, || is_recording)
        };
        use age::secrecy::ExposeSecret;
        let code = code();
        let code = code.secret().expose_secret();
        assert_eq!(reset(code, true), Err(KeyError::Recording));
        assert_eq!(reset("not a code", false), Err(KeyError::CannotUnlock));
        reset(code, false).unwrap();
        rig.unlock_library("invented walnut ferry").unwrap();
        rig.open(ID).unwrap();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(1000), speech(1000));
    }

    #[test]
    fn opening_another_visit_silences_the_first_even_if_the_other_stays_locked() {
        let rig = Rig::playing();
        save(rig.home.path(), OTHER_ID);
        let wrong = Some("pretend hiccup diarY".into());
        let home = rig.home.path();
        let wrong = rig.library.open(home, &id(OTHER_ID), wrong, || false);
        assert_eq!(wrong, Err(LibraryError::CannotUnlock));
        rig.assert_silent();
        assert_eq!(rig.status(), Err(LibraryError::Locked));

        rig.open_older(OTHER_ID).unwrap();
        assert_eq!(rig.library.play(&id(ID)), Err(LibraryError::Locked));
        assert_eq!(rig.library.delete(&id(ID)), Err(LibraryError::Locked));
        assert!(rig.folder.exists());
    }

    #[test]
    fn deleting_silences_playback_first() {
        let rig = Rig::playing();
        rig.library.delete(&id(ID)).unwrap();
        rig.assert_silent();
        assert!(!rig.folder.exists());
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        assert_eq!(rig.unlock(ID), Err(LibraryError::NotFound));
    }

    #[test]
    fn a_recording_keeps_the_library_locked() {
        let rig = Rig::playing();
        let home = rig.home.path();
        // As when a recording starts.
        rig.library.lock();
        rig.assert_silent();
        rig.assert_released(ID);
        let unlock = |is_recording: &dyn Fn() -> bool| {
            rig.library
                .unlock(home, LIBRARY_PASSPHRASE.into(), is_recording)
        };
        assert_eq!(unlock(&|| true), Err(KeyError::Recording));
        // One that starts while the passphrase is being checked.
        let starts_now = || {
            rig.library.lock();
            false
        };
        assert_eq!(unlock(&starts_now), Err(KeyError::Locked));
        assert!(!rig.view().unlocked);

        let open = |is_recording: &dyn Fn() -> bool| {
            rig.unlock_library_quickly();
            rig.library.open(home, &id(ID), None, is_recording)
        };
        assert_eq!(open(&|| true), Err(LibraryError::Recording));
        assert_eq!(open(&starts_now), Err(LibraryError::Locked));
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        let deleted = rig.library.delete_locked(home, &id(ID), || true);
        assert_eq!(deleted, Err(LibraryError::Recording));
    }

    #[test]
    fn checks_one_passphrase_at_a_time() {
        let rig = Rig::older();
        let second = || {
            assert_eq!(rig.open_older(ID), Err(LibraryError::Busy));
            assert_eq!(rig.unlock_library(LIBRARY_PASSPHRASE), Err(KeyError::Busy));
            false
        };
        let passphrase = Some(PASSPHRASE.into());
        rig.library
            .open(rig.home.path(), &id(ID), passphrase, second)
            .unwrap();
    }

    #[test]
    fn an_idle_library_locks_after_five_minutes_even_without_a_visit() {
        for asleep in [false, true] {
            let rig = Rig::new();
            rig.unlock_library_quickly();
            rig.clock.advance(5 * MINUTE - Duration::from_millis(1));
            assert!(rig.view().unlocked);
            match asleep {
                true => rig.clock.sleep(Duration::from_millis(1)),
                false => rig.clock.advance(Duration::from_millis(1)),
            }
            assert!(!rig.view().unlocked);
            assert_eq!(rig.open(ID), Err(LibraryError::Locked));
        }
    }

    #[test]
    fn deletes_a_closed_visit_but_not_an_open_one() {
        let rig = Rig::playing();
        let home = rig.home.path();
        let delete = || rig.library.delete_locked(home, &id(ID), || false);
        assert_eq!(delete(), Err(LibraryError::InUse));
        assert!(rig.status().is_ok());
        rig.library.close();
        delete().unwrap();
        assert!(!rig.folder.exists());
        assert!(rig.view().unlocked);
    }

    #[test]
    fn an_idle_visit_locks_after_five_minutes() {
        let rig = Rig::unlocked();
        rig.clock.advance(5 * MINUTE - Duration::from_millis(1));
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 0 }));
        rig.clock.advance(Duration::from_millis(1));
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn an_expired_visit_cannot_be_used_or_deleted() {
        type Attempt = fn(&Rig) -> Result<(), LibraryError>;
        let attempts: [Attempt; 3] = [
            |rig| rig.library.delete(&id(ID)),
            |rig| rig.library.play(&id(ID)).map(drop),
            |rig| rig.library.seek(&id(ID), 2000).map(drop),
        ];
        for attempt in attempts {
            let rig = Rig::unlocked();
            rig.clock.advance(5 * MINUTE);
            assert_eq!(attempt(&rig), Err(LibraryError::Locked));
            assert_eq!(rig.times_opened(), 0);
            assert!(rig.folder.exists());
        }
    }

    #[test]
    fn using_the_controls_keeps_the_visit_open() {
        let rig = Rig::unlocked();
        let controls: [fn(&Rig); 3] = [
            |rig| assert!(rig.library.play(&id(ID)).is_ok()),
            |rig| rig.library.pause(),
            |rig| assert!(rig.library.seek(&id(ID), 2000).is_ok()),
        ];
        for control in controls {
            rig.clock.advance(4 * MINUTE);
            control(&rig);
        }
        rig.clock.advance(4 * MINUTE);
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 2000 }));
        rig.clock.advance(MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn reading_the_transcript_keeps_the_visit_open_until_it_locks() {
        let rig = Rig::unlocked();
        for _ in 0..2 {
            rig.clock.advance(4 * MINUTE);
            rig.library.keep_open(&id(ID)).unwrap();
        }
        rig.clock.advance(5 * MINUTE);
        let late = rig.library.keep_open(&id(ID));
        assert_eq!(late, Err(LibraryError::Locked));
        assert_eq!(rig.status(), Err(LibraryError::Locked));

        rig.unlock(ID).unwrap();
        let other = rig.library.keep_open(&id(OTHER_ID));
        assert_eq!(other, Err(LibraryError::Locked));
    }

    #[test]
    fn asking_how_things_are_does_not_keep_the_library_open() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        let ask = || {
            rig.view();
            rig.status().unwrap();
            rig.library.transcription(&id(ID)).unwrap();
            rig.transcript();
            rig.library.list(rig.home.path()).unwrap();
        };
        for _ in 0..4 {
            rig.clock.advance(MINUTE);
            ask();
        }
        running.finish(&models);
        assert_eq!(rig.result(), Status::Done);
        ask();
        rig.clock.advance(MINUTE);
        assert!(!rig.view().unlocked);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn only_audio_that_really_plays_keeps_the_visit_open() {
        let rig = Rig::playing();
        for position_ms in [2000, 3000, 4000] {
            rig.clock.advance(4 * MINUTE);
            rig.pull(1000);
            assert_eq!(rig.status(), Ok(Playback::Playing { position_ms }));
        }
        rig.clock.advance(4 * MINUTE);
        assert_eq!(rig.status(), Ok(Playback::Playing { position_ms: 4000 }));
        rig.clock.advance(MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        rig.assert_silent();
    }

    #[test]
    fn time_asleep_counts_even_right_after_playing() {
        let rig = Rig::playing();
        rig.clock.sleep(5 * MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        rig.assert_silent();
    }

    #[test]
    fn setting_the_system_time_back_does_not_extend_the_time() {
        let rig = Rig::unlocked();
        rig.clock.0.lock().unwrap().wall -= 60 * MINUTE;
        rig.clock.advance(5 * MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn locks_without_anyone_asking() {
        let rig = Rig::playing();
        rig.status().unwrap();
        rig.clock.advance(5 * MINUTE);
        let start = Instant::now();
        while rig.speaker.0.closed.load(Ordering::SeqCst) == 0 {
            assert!(start.elapsed() < Duration::from_secs(30));
            thread::sleep(Duration::from_millis(5));
        }
        rig.assert_silent();
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn unlocking_again_starts_a_new_five_minutes() {
        let rig = Rig::unlocked();
        rig.clock.advance(4 * MINUTE);
        rig.unlock(ID).unwrap();
        rig.clock.advance(4 * MINUTE);
        thread::sleep(2 * WATCH_INTERVAL);
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 0 }));

        rig.clock.advance(MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        rig.unlock(ID).unwrap();
        assert_eq!(rig.status(), Ok(Playback::Paused { position_ms: 0 }));
    }

    #[test]
    fn converts_to_the_rate_of_the_output() {
        let rig = Rig::unlocked();
        rig.library.play(&id(ID)).unwrap();
        while rig
            .speaker
            .0
            .source
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .ready()
            < 1000
        {
            thread::sleep(Duration::from_millis(1));
        }
        let mut source = rig.speaker.0.source.lock().unwrap();
        let source = source.as_mut().unwrap();
        // Two outputs per recorded sample. The first pair rises from silence.
        let heard: Vec<_> = (0..200)
            .map(|_| source.next_sample(2 * RATE) * 32768.0)
            .collect();
        for (index, sample) in heard.iter().enumerate().skip(4) {
            let expected = -1000.0 + (index as f32 - 3.0) / 2.0;
            assert!(
                (sample - expected).abs() < 0.01,
                "{index}: {sample} {expected}"
            );
        }
        assert_eq!(rig.status(), Ok(Playback::Playing { position_ms: 100 }));
    }

    /// Stands in for Whisper. With a gate, it waits there as a long step would,
    /// without noticing that it was stopped.
    struct FakeModel {
        gate: Option<mpsc::Receiver<()>>,
        reached: Sender<()>,
    }

    impl Recognizer for FakeModel {
        fn recognize(
            &mut self,
            samples: &[f32],
            language: SpokenLanguage,
        ) -> Result<Vec<Heard>, TranscriptionError> {
            assert_eq!(language, SpokenLanguage::Spanish);
            let _ = self.reached.send(());
            if let Some(gate) = &self.gate {
                gate.recv().unwrap();
            }
            Ok(vec![Heard {
                start: 100,
                end: 9999,
                text: format!(" {} samples", samples.len()),
            }])
        }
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

    /// Opens the gate when dropped, so a failed test cannot leave it waiting.
    struct Running {
        gate: Sender<()>,
        reached: mpsc::Receiver<()>,
    }

    impl Rig {
        fn transcribe(
            &self,
            models: &ModelStore,
            gate: Option<mpsc::Receiver<()>>,
        ) -> Result<mpsc::Receiver<()>, TranscriptionError> {
            self.transcribe_checking(models, gate, || OverlapCheck::Skipped)
        }

        fn transcribe_checking(
            &self,
            models: &ModelStore,
            gate: Option<mpsc::Receiver<()>>,
            check: impl FnOnce() -> OverlapCheck + Send + 'static,
        ) -> Result<mpsc::Receiver<()>, TranscriptionError> {
            let (reached, waiting) = mpsc::channel();
            let awake = self.awake.clone();
            self.library.transcribe(
                &id(ID),
                || models.begin(|| false),
                |visit, task| {
                    let load = move |_: &Task| Ok((FakeModel { gate, reached }, check()));
                    let stay_awake = move || Awake::begin(awake);
                    Job::start(visit, task, SpokenLanguage::Spanish, stay_awake, load)
                },
            )?;
            Ok(waiting)
        }

        /// Returns once the model is in the middle of a step.
        fn transcribing(&self, models: &ModelStore) -> Running {
            let (gate, receiver) = mpsc::channel();
            let reached = self.transcribe(models, Some(receiver)).unwrap();
            reached.recv().unwrap();
            Running { gate, reached }
        }

        fn result(&self) -> Status {
            let start = Instant::now();
            loop {
                match self.library.transcription(&id(ID)).unwrap().unwrap() {
                    Status::Loading | Status::Transcribing { .. } => {}
                    ended => return ended,
                }
                assert!(start.elapsed() < Duration::from_secs(30));
                thread::sleep(Duration::from_millis(1));
            }
        }
    }

    impl Rig {
        fn transcript(&self) -> SavedTranscript {
            self.library.saved_transcript(&id(ID)).unwrap()
        }

        fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
            files(&self.folder)
        }
    }

    impl Running {
        /// Lets the step end and waits for the thread to let go of the model.
        fn finish(self, models: &ModelStore) {
            let _ = self.gate.send(());
            drop(self.gate);
            models.wait_until_idle();
            assert!(self.reached.try_recv().is_err(), "it started another step");
        }
    }

    fn models() -> ModelStore {
        ModelStore::pinned().unwrap()
    }

    fn failed(error: TranscriptionError) -> Status {
        Status::Failed { error }
    }

    fn ready(entries: Vec<Entry>) -> SavedTranscript {
        ready_with(entries, Overlap::Skipped)
    }

    fn ready_with(entries: Vec<Entry>, overlap: Overlap) -> SavedTranscript {
        SavedTranscript::Ready {
            language: SpokenLanguage::Spanish,
            entries,
            overlap,
        }
    }

    fn detector(models: &ModelStore) -> ModelIdentity {
        models.begin(|| false).unwrap().model(ModelKind::Overlap)
    }

    fn heard(start_ms: u64, end_ms: u64, samples: usize) -> Entry {
        Entry::Speech {
            start_ms,
            end_ms,
            text: format!(" {samples} samples"),
        }
    }

    #[test]
    fn transcribes_around_a_damaged_part_at_the_times_playback_uses() {
        let (rig, models) = (Rig::new(), models());
        damage(&rig.folder.join(audio_file(2)));
        rig.unlock(ID).unwrap();
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
        rig.library.play(&id(ID)).unwrap();
        rig.transcribe(&models, None).unwrap();
        let entries = vec![
            heard(1000, 5000, 80_000),
            Entry::Gap {
                start_ms: 5000,
                end_ms: 10_000,
            },
            heard(11_000, 12_000, 32_000),
        ];
        assert_eq!(rig.result(), Status::Done);
        assert_eq!(rig.transcript(), ready(entries));
        // The model is free again, and playback was not disturbed.
        assert!(models.begin(|| false).is_ok());
        assert_eq!(rig.pull(5000), speech(5000));
    }

    #[test]
    fn saves_overlaps_beside_the_untouched_text_and_reopens_them() {
        let (rig, models) = (Rig::new(), models());
        damage(&rig.folder.join(audio_file(2)));
        rig.unlock(ID).unwrap();
        rig.transcribe(&models, None).unwrap();
        assert_eq!(rig.result(), Status::Done);
        let SavedTranscript::Ready { entries, .. } = rig.transcript() else {
            panic!("no transcript");
        };

        let model = detector(&models);
        let checked = model.clone();
        let everywhere = || {
            OverlapCheck::running(
                checked,
                Box::new(|_| Some(std::iter::once(0..160_000).collect())),
            )
        };
        rig.transcribe_checking(&models, None, everywhere).unwrap();
        assert_eq!(rig.result(), Status::Done);
        rig.library.lock();
        rig.unlock(ID).unwrap();
        // Neither reaches into the damaged part or past the end.
        let intervals = [(0, 5000), (10_000, 12_000)]
            .map(|(start_ms, end_ms)| Interval { start_ms, end_ms })
            .to_vec();
        let overlap = Overlap::Completed { model, intervals };
        assert_eq!(rig.transcript(), ready_with(entries, overlap));
    }

    #[test]
    fn a_detector_that_fails_does_not_lose_the_text() {
        let checks: [fn(ModelIdentity) -> OverlapCheck; 3] = [
            |_| OverlapCheck::Unavailable,
            |model| OverlapCheck::running(model, Box::new(|_| None)),
            |model| OverlapCheck::running(model, Box::new(|_| panic!("synthetic"))),
        ];
        for check in checks {
            let (rig, models) = (Rig::unlocked(), models());
            let model = detector(&models);
            rig.transcribe_checking(&models, None, move || check(model))
                .unwrap();
            assert_eq!(rig.result(), Status::Done);
            let entries = vec![heard(1000, 12_000, 192_000)];
            assert_eq!(rig.transcript(), ready_with(entries, Overlap::Unavailable));
        }
    }

    #[test]
    fn stopping_while_the_detector_runs_saves_nothing() {
        let stops: [fn(&Rig, &ModelStore); 3] = [
            |rig, _| assert_eq!(rig.library.cancel_transcription(&id(ID)), None),
            |rig, _| rig.library.lock(),
            |_, models| models.interrupt(ModelError::Recording),
        ];
        for stop in stops {
            let (rig, models) = (Rig::unlocked(), models());
            let before = rig.files();
            let model = detector(&models);
            let (reached, waiting) = mpsc::channel();
            let (gate, release) = mpsc::channel::<()>();
            let check = move || {
                let detect = move |_: &[f32]| {
                    let _ = reached.send(());
                    let _ = release.recv();
                    Some(vec![])
                };
                OverlapCheck::running(model, Box::new(detect))
            };
            rig.transcribe_checking(&models, None, check).unwrap();
            waiting.recv().unwrap();
            stop(&rig, &models);
            drop(gate);
            models.wait_until_idle();
            // The visit is 12 seconds long, so a second slice was still due.
            assert!(waiting.try_recv().is_err(), "it started another slice");
            assert_eq!(rig.files(), before);
        }
    }

    #[test]
    fn locking_mid_step_returns_at_once_and_a_late_result_never_shows() {
        let (rig, models) = (Rig::unlocked(), models());
        let before = rig.files();
        let running = rig.transcribing(&models);
        rig.library.lock();
        assert_eq!(
            rig.library.transcription(&id(ID)),
            Err(LibraryError::Locked)
        );
        // The same visit opens again while the old step still runs.
        rig.unlock(ID).unwrap();
        let stopped = Ok(Some(failed(TranscriptionError::Locked)));
        assert_eq!(rig.library.transcription(&id(ID)), stopped);
        running.finish(&models);
        assert_eq!(rig.library.transcription(&id(ID)), stopped);
        assert_eq!(rig.transcript(), SavedTranscript::None);
        assert_eq!(rig.files(), before);

        rig.transcribe(&models, None).unwrap();
        assert_eq!(rig.result(), Status::Done);
        rig.library.lock();
        assert_eq!(
            rig.library.saved_transcript(&id(ID)),
            Err(LibraryError::Locked)
        );
        rig.unlock(ID).unwrap();
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
        assert_eq!(rig.transcript(), ready(vec![heard(1000, 12_000, 192_000)]));
    }

    #[test]
    fn reopens_after_a_restart_and_plays_the_line_after_a_gap() {
        let (rig, models) = (Rig::new(), models());
        damage(&rig.folder.join(audio_file(2)));
        rig.unlock(ID).unwrap();
        rig.transcribe(&models, None).unwrap();
        assert_eq!(rig.result(), Status::Done);
        let Rig {
            home,
            folder,
            library,
            ..
        } = rig;
        drop(library);

        let rig = Rig::with_visit(home, folder, FakeState::default());
        for (path, bytes) in rig.files() {
            let leaked = bytes.windows(8).any(|w| w == b" samples");
            assert!(!leaked, "{path:?}");
        }
        rig.unlock(ID).unwrap();
        let SavedTranscript::Ready { entries, .. } = rig.transcript() else {
            panic!("no transcript");
        };
        let Entry::Speech { start_ms, .. } = entries[2] else {
            panic!("no speech after the gap");
        };
        assert_eq!(start_ms, 11_000);
        rig.library.seek(&id(ID), start_ms).unwrap();
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(1000), speech(12_000)[11_000..]);

        // A line whose audio was lost later stops there and plays nothing else.
        rig.library.pause();
        rig.library.seek(&id(ID), 5000).unwrap();
        rig.library.play(&id(ID)).unwrap();
        rig.wait_for(Playback::Unreadable {
            position_ms: 5000,
            until_ms: 10_000,
        });

        let partial = format!("{TRANSCRIPT_FILE}.partial");
        fs::write(rig.folder.join(partial), "cut").unwrap();
        rig.library.delete(&id(ID)).unwrap();
        assert!(!rig.folder.exists());
    }

    #[test]
    fn a_second_try_replaces_the_transcript_only_if_it_succeeds() {
        let (rig, models) = (Rig::brief(), models());
        rig.transcribe(&models, None).unwrap();
        assert_eq!(rig.result(), Status::Done);
        let (before, transcript) = (rig.files(), rig.transcript());

        let running = rig.transcribing(&models);
        assert_eq!(rig.library.cancel_transcription(&id(ID)), None);
        running.finish(&models);
        assert_eq!(rig.files(), before);

        rig.transcribe(&models, Some(mpsc::channel().1)).unwrap();
        let error = TranscriptionError::Failed;
        assert_eq!(rig.result(), Status::Failed { error });
        assert_eq!(rig.files(), before);
        assert_eq!(rig.transcript(), transcript);

        rig.transcribe(&models, None).unwrap();
        assert_eq!(rig.result(), Status::Done);
        assert_ne!(rig.files(), before);
        assert_eq!(rig.transcript(), transcript);
        // Too late to cancel, so the answer says that it was saved.
        let ended = rig.library.cancel_transcription(&id(ID));
        assert_eq!(ended, Some(Status::Done));
        assert_eq!(rig.transcript(), transcript);
    }

    #[test]
    fn reports_a_transcript_that_cannot_be_saved() {
        let (rig, models) = (Rig::unlocked(), models());
        fs::create_dir(rig.folder.join(TRANSCRIPT_FILE)).unwrap();
        rig.transcribe(&models, None).unwrap();
        let error = TranscriptionError::NotSaved;
        assert_eq!(rig.result(), Status::Failed { error });
        assert_eq!(rig.transcript(), SavedTranscript::Unreadable);
        assert!(models.begin(|| false).is_ok());
    }

    /// Stops at many moments around the save. Whichever side wins, the folder
    /// must not change once the call has returned.
    #[test]
    fn nothing_is_written_after_locking_canceling_or_deleting() {
        let (rig, models) = (Rig::brief(), models());
        let mut saved = 0;
        for round in 0..60_u32 {
            let running = rig.transcribing(&models);
            running.gate.send(()).unwrap();
            let sent = Instant::now();
            while sent.elapsed() < Duration::from_micros(5) * round {
                std::hint::spin_loop();
            }
            if round % 2 == 0 {
                rig.library.lock();
            } else {
                rig.library.cancel_transcription(&id(ID));
            }
            let after = rig.files();
            models.wait_until_idle();
            assert!(rig.files() == after, "round {round}");
            assert!(after
                .iter()
                .all(|(path, _)| path.extension() != Some("partial".as_ref())));
            let transcript = rig.folder.join(TRANSCRIPT_FILE);
            if transcript.exists() {
                saved += 1;
                fs::remove_file(transcript).unwrap();
            }
            if round % 2 == 0 {
                // Other tests start processes. On macOS, a process that is
                // starting holds on to our file locks for a few milliseconds.
                let started = Instant::now();
                while let Err(error) = rig.unlock(ID) {
                    assert_eq!(error, LibraryError::InUse);
                    assert!(started.elapsed() < Duration::from_secs(5));
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
        println!("saved before the stop in {saved} of 60 rounds");

        let running = rig.transcribing(&models);
        running.gate.send(()).unwrap();
        rig.library.delete(&id(ID)).unwrap();
        models.wait_until_idle();
        assert!(!rig.folder.exists());
    }

    /// Deletes in the background, and returns once the visit is closed.
    fn deleting<'a>(
        rig: &'a Rig,
        scope: &'a thread::Scope<'a, '_>,
        delete: impl FnOnce(&Rig) -> Result<(), LibraryError> + Send + 'a,
    ) -> thread::ScopedJoinHandle<'a, Result<(), LibraryError>> {
        let deleting = scope.spawn(|| delete(rig));
        while rig.status().is_ok() {
            thread::sleep(Duration::from_millis(1));
        }
        // Long enough for a deletion that does not wait.
        thread::sleep(Duration::from_millis(100));
        assert!(!deleting.is_finished());
        assert!(rig.folder.join(audio_file(1)).exists());
        deleting
    }

    #[test]
    fn deleting_mid_step_waits_for_the_model_without_holding_up_the_library() {
        let (rig, models) = (Rig::unlocked(), models());
        let home = rig.home.path();
        save_with(home, OTHER_ID, &LIBRARY.identity.to_public());
        let running = rig.transcribing(&models);
        thread::scope(|scope| {
            let deleting = deleting(&rig, scope, |rig| rig.library.delete(&id(ID)));
            assert_eq!(rig.view().transcription, None);
            assert_eq!(rig.view().key_state, KeyState::Ready);
            // Nobody else gets the visit, but everything else goes on.
            assert_eq!(rig.open(ID), Err(LibraryError::InUse));
            let again = saved_visits::delete_locked(home, &id(ID));
            assert_eq!(again, Err(LibraryError::InUse));
            rig.open(OTHER_ID).unwrap();
            rig.library.play(&id(OTHER_ID)).unwrap();
            // As when a recording starts, which never waits for a deletion.
            rig.library.lock();
            assert!(!rig.view().unlocked && !deleting.is_finished());
            running.finish(&models);
            deleting.join().unwrap().unwrap();
        });
        assert!(!rig.folder.exists());
        assert_eq!(rig.awake.load(Ordering::SeqCst), 0);
        rig.unlock(OTHER_ID).unwrap();
    }

    #[test]
    fn deleting_also_waits_for_a_transcription_stopped_earlier() {
        type Stop = fn(&Rig);
        type Delete = fn(&Rig) -> Result<(), LibraryError>;
        let cases: [(Stop, Delete); 2] = [
            (
                |rig| assert_eq!(rig.library.cancel_transcription(&id(ID)), None),
                |rig| rig.library.delete(&id(ID)),
            ),
            (
                |rig| rig.library.lock(),
                |rig| {
                    let home = rig.home.path();
                    rig.library.delete_locked(home, &id(ID), || false)
                },
            ),
        ];
        for (stop, delete) in cases {
            let (rig, models) = (Rig::unlocked(), models());
            let running = rig.transcribing(&models);
            stop(&rig);
            thread::scope(|scope| {
                let deleting = deleting(&rig, scope, delete);
                running.finish(&models);
                deleting.join().unwrap().unwrap();
            });
            assert!(!rig.folder.exists());
            assert_eq!(rig.view().transcription, None);
        }
    }

    #[test]
    fn a_retry_starts_once_the_stopped_model_is_released() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        // One that is still wanted is not replaced.
        let second = rig.transcribe(&models, None).map(drop);
        assert_eq!(second, Err(ModelError::Busy.into()));
        assert_eq!(rig.library.cancel_transcription(&id(ID)), None);
        thread::scope(|scope| {
            let retry = scope.spawn(|| rig.transcribe(&models, None).map(drop));
            thread::sleep(Duration::from_millis(100));
            assert!(!retry.is_finished());
            // Waiting does not keep the library from being used.
            assert!(rig.library.play(&id(ID)).is_ok());
            running.finish(&models);
            assert_eq!(retry.join().unwrap(), Ok(()));
        });
        assert_eq!(rig.result(), Status::Done);
        assert_eq!(rig.transcript(), ready(vec![heard(1000, 12_000, 192_000)]));
    }

    #[test]
    fn a_retry_that_waits_gives_way_to_a_lock() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        rig.library.cancel_transcription(&id(ID));
        thread::scope(|scope| {
            let retry = scope.spawn(|| rig.transcribe(&models, None).map(drop));
            thread::sleep(Duration::from_millis(100));
            rig.library.lock();
            running.finish(&models);
            assert_eq!(retry.join().unwrap(), Err(TranscriptionError::Locked));
        });
        assert!(models.begin(|| false).is_ok());
        assert_eq!(rig.awake.load(Ordering::SeqCst), 0);
        assert!(!rig.folder.join(TRANSCRIPT_FILE).exists());
    }

    #[test]
    fn canceling_keeps_the_visit_open_and_saves_nothing() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        assert_eq!(rig.library.cancel_transcription(&id(ID)), None);
        running.finish(&models);
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
        assert_eq!(rig.transcript(), SavedTranscript::None);
        assert!(rig.status().is_ok());
    }

    /// Lets the library go idle in the middle of a transcription.
    fn idle_while_transcribing(models: &ModelStore) -> (Rig, Running) {
        let rig = Rig::unlocked();
        let running = rig.transcribing(models);
        rig.clock.advance(5 * MINUTE);
        assert!(!rig.view().unlocked);
        (rig, running)
    }

    fn transcribing_view(status: Status) -> Option<TranscriptionView> {
        let visit_id = id(ID);
        Some(TranscriptionView { visit_id, status })
    }

    #[test]
    fn a_transcription_outlasts_the_idle_lock_and_shows_nothing_until_unlock() {
        let models = models();
        let (rig, running) = idle_while_transcribing(&models);
        // It holds the key for its own visit and nothing else.
        assert!(rig
            .library
            .shared
            .state_after_expiry()
            .library_key()
            .is_err());
        let status = Status::Transcribing { percent: 0 };
        assert_eq!(rig.view().transcription, transcribing_view(status));
        assert_eq!(rig.awake.load(Ordering::SeqCst), 1);
        for attempt in [rig.open(ID).map(drop), rig.status().map(drop)] {
            assert_eq!(attempt, Err(LibraryError::Locked));
        }
        let home = rig.home.path();
        let deleted = rig.library.delete_locked(home, &id(ID), || false);
        assert_eq!(deleted, Err(LibraryError::InUse));

        running.finish(&models);
        assert_eq!(rig.view().transcription, transcribing_view(Status::Done));
        assert_eq!(rig.awake.load(Ordering::SeqCst), 0);
        // The key went as soon as the work was done.
        rig.assert_released(ID);
        let saved = fs::read(rig.folder.join(TRANSCRIPT_FILE)).unwrap();
        assert!(saved.starts_with(b"age-encryption.org/v1\n"));
        assert!(!saved.windows(8).any(|w| w == b" samples"));
        let text = serde_json::to_string(&rig.view()).unwrap();
        assert!(!text.contains("samples"), "{text}");
        let locked = LibraryError::Locked;
        assert_eq!(rig.library.saved_transcript(&id(ID)), Err(locked));
        assert_eq!(rig.library.transcription(&id(ID)), Err(locked));

        rig.unlock(ID).unwrap();
        assert_eq!(rig.library.transcription(&id(ID)), Ok(Some(Status::Done)));
        assert_eq!(rig.transcript(), ready(vec![heard(1000, 12_000, 192_000)]));
    }

    #[test]
    fn a_visit_opens_again_while_its_transcription_goes_on() {
        let models = models();
        let (rig, running) = idle_while_transcribing(&models);
        rig.unlock(ID).unwrap();
        let status = Status::Transcribing { percent: 0 };
        assert_eq!(rig.library.transcription(&id(ID)), Ok(Some(status)));
        rig.library.play(&id(ID)).unwrap();
        assert_eq!(rig.pull(1000), speech(1000));
        running.finish(&models);
        assert_eq!(rig.result(), Status::Done);
        assert_eq!(rig.transcript(), ready(vec![heard(1000, 12_000, 192_000)]));
        rig.library.lock();
        rig.assert_released(ID);
    }

    #[test]
    fn an_older_visit_needs_its_passphrase_again_while_it_is_transcribed() {
        let models = models();
        let rig = Rig::older();
        rig.open_older(ID).unwrap();
        let running = rig.transcribing(&models);
        rig.clock.advance(5 * MINUTE);
        assert_eq!(rig.status(), Err(LibraryError::Locked));
        let wrong = Some("pretend hiccup diarY".into());
        let home = rig.home.path();
        let wrong = rig.library.open(home, &id(ID), wrong, || false);
        assert_eq!(wrong, Err(LibraryError::CannotUnlock));
        rig.open_older(ID).unwrap();
        // Closing it locks it, so its transcription ends too.
        rig.library.close();
        rig.assert_released(ID);
        running.finish(&models);
        assert!(!rig.folder.join(TRANSCRIPT_FILE).exists());
    }

    #[test]
    fn a_lock_or_cancel_after_going_idle_ends_the_transcription() {
        // Locking is also what a reload and quitting do.
        type End = fn(&Rig, &ModelStore);
        let ends: [(End, Option<TranscriptionError>); 3] = [
            (
                |rig, _| rig.library.lock(),
                Some(TranscriptionError::Locked),
            ),
            (
                // As when a recording starts.
                |rig, models| {
                    models.interrupt(ModelError::Recording);
                    rig.library.lock();
                },
                Some(ModelError::Recording.into()),
            ),
            (
                |rig, _| assert_eq!(rig.library.cancel_transcription(&id(ID)), None),
                None,
            ),
        ];
        for (end, reason) in ends {
            let models = models();
            let (rig, running) = idle_while_transcribing(&models);
            let before = rig.files();
            end(&rig, &models);
            rig.assert_released(ID);
            let told = reason.and_then(|error| transcribing_view(failed(error)));
            assert_eq!(rig.view().transcription, told);
            running.finish(&models);
            // The late result changes neither the folder nor what the patient sees.
            assert!(rig.files() == before);
            assert_eq!(rig.view().transcription, told);
            assert_eq!(rig.awake.load(Ordering::SeqCst), 0);

            // The reason stays through another lock, until the patient tries again.
            rig.library.lock();
            assert_eq!(rig.view().transcription, told);
            rig.unlock(ID).unwrap();
            rig.transcribe(&models, None).unwrap();
            assert_eq!(rig.result(), Status::Done);
        }
    }

    #[test]
    fn a_transcription_goes_on_while_another_visit_is_open() {
        let (rig, models) = (Rig::unlocked(), models());
        save_with(rig.home.path(), OTHER_ID, &LIBRARY.identity.to_public());
        let running = rig.transcribing(&models);
        rig.open(OTHER_ID).unwrap();
        assert_eq!(rig.library.transcription(&id(OTHER_ID)), Ok(None));
        assert_eq!(rig.library.cancel_transcription(&id(OTHER_ID)), None);
        rig.library.delete(&id(OTHER_ID)).unwrap();
        running.finish(&models);
        assert_eq!(rig.view().transcription, transcribing_view(Status::Done));
        rig.open(ID).unwrap();
        assert_eq!(rig.transcript(), ready(vec![heard(1000, 12_000, 192_000)]));
    }

    #[test]
    fn stopping_the_model_for_a_recording_ends_with_that_reason() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        models.interrupt(ModelError::Recording);
        running.finish(&models);
        let error = ModelError::Recording.into();
        assert_eq!(rig.result(), Status::Failed { error });
    }

    #[test]
    fn a_locked_visit_cannot_be_transcribed_and_frees_the_model() {
        let (rig, models) = (Rig::new(), models());
        let refused = rig.transcribe(&models, None).map(drop);
        assert_eq!(refused, Err(TranscriptionError::Locked));
        assert!(models.begin(|| false).is_ok());
    }

    #[test]
    fn a_crash_in_the_model_is_reported_and_frees_it() {
        let (rig, models) = (Rig::unlocked(), models());
        // Dropping the gate makes the fake panic.
        rig.transcribe(&models, Some(mpsc::channel().1)).unwrap();
        let error = TranscriptionError::Failed;
        assert_eq!(rig.result(), Status::Failed { error });
        assert!(models.begin(|| false).is_ok());
        assert!(rig.status().is_ok());
    }
}
