//! Holds the only visit that can be unlocked at a time. The key stays here.
//! The interface gets details and a position, never the key or the audio.

use std::{
    path::Path,
    sync::{
        mpsc::{self, RecvTimeoutError, Sender},
        Arc, Mutex, MutexGuard, PoisonError, TryLockError, Weak,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};

use age::secrecy::SecretString;

use crate::{
    playback::{Playback, Player, Speaker},
    saved_visits::{LibraryError, UnlockedVisit, VisitDetails, VisitId},
    transcript_file::SavedTranscript,
    transcription::{Job, Status, TranscriptionError},
};

const IDLE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// Timed waits can pause during sleep. Recheck the wall clock soon after wake.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);

pub struct Library {
    speaker: Box<dyn Speaker>,
    /// One passphrase check at a time, because each needs 256 MiB.
    unlocking: Mutex<()>,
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
    /// Goes up with every lock, so an unlock that was overtaken is thrown away.
    generation: u64,
    session: Option<Session>,
}

struct Session {
    player: Player,
    /// Ends with the session.
    transcription: Option<Job>,
    last_active: Moment,
    last_position_samples: u64,
    _watchdog_keepalive: Sender<()>,
}

impl Session {
    fn touch(&mut self, now: Moment) {
        self.last_position_samples = self.player.position_samples();
        self.last_active = now;
    }
}

impl State {
    /// Silences playback and cancels transcription before it returns. The model
    /// can still be finishing its last step, but without the key or the visit,
    /// so nothing more is saved.
    fn lock(&mut self) -> Option<UnlockedVisit> {
        self.generation += 1;
        let session = self.session.take()?;
        drop(session.transcription);
        Some(session.player.into_visit())
    }

    fn check_idle_time(&mut self, now: Moment) {
        let Some(session) = &mut self.session else {
            return;
        };
        if now.since(session.last_active) >= IDLE_LIMIT {
            self.lock();
        } else if session.player.position_samples() != session.last_position_samples {
            session.touch(now);
        }
    }

    fn session(&mut self, id: &VisitId) -> Result<&mut Session, LibraryError> {
        self.session
            .as_mut()
            .filter(|session| session.player.details().id == *id)
            .ok_or(LibraryError::Locked)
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
            unlocking: Mutex::default(),
            shared: Arc::new(Shared {
                clock: Box::new(clock),
                state: Mutex::default(),
            }),
        }
    }

    /// Stops playback, forgets the key, and cancels an unlock in progress.
    pub fn lock(&self) {
        self.shared.state_after_expiry().lock();
    }

    /// Locks the current visit, then unlocks this one. It starts paused.
    ///
    /// `is_recording` is asked only after this attempt has its generation. A
    /// recording that starts later locks the library and so cancels it.
    pub fn unlock(
        &self,
        home: &Path,
        id: &VisitId,
        passphrase: SecretString,
        is_recording: impl FnOnce() -> bool,
    ) -> Result<VisitDetails, LibraryError> {
        let _one_at_a_time = match self.unlocking.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return Err(LibraryError::Busy),
        };
        let generation = {
            let mut state = self.shared.state_after_expiry();
            state.lock();
            state.generation
        };
        if is_recording() {
            return Err(LibraryError::Recording);
        }
        let visit = UnlockedVisit::unlock(home, id, passphrase)?;

        let mut state = self.shared.state_after_expiry();
        if state.generation != generation {
            return Err(LibraryError::Locked);
        }
        let details = visit.details().clone();
        state.session = Some(Session {
            player: Player::new(visit),
            transcription: None,
            last_active: (self.shared.clock)(),
            last_position_samples: 0,
            _watchdog_keepalive: spawn_auto_lock(Arc::downgrade(&self.shared))?,
        });
        Ok(details)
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
        let session = state.session(id)?;
        action(&mut session.player);
        session.touch((self.shared.clock)());
        Ok(session.player.status())
    }

    pub fn pause(&self) {
        if let Some(session) = &mut self.shared.state_after_expiry().session {
            session.player.pause();
            session.touch((self.shared.clock)());
        }
    }

    pub fn status(&self, id: &VisitId) -> Result<Playback, LibraryError> {
        Ok(self
            .shared
            .state_after_expiry()
            .session(id)?
            .player
            .status())
    }

    /// The saved transcript stays until the new one replaces it. `start` must
    /// return at once, because it runs while the library is held.
    pub fn transcribe(
        &self,
        id: &VisitId,
        start: impl FnOnce(Weak<UnlockedVisit>) -> Result<Job, TranscriptionError>,
    ) -> Result<(), TranscriptionError> {
        let mut state = self.shared.state_after_expiry();
        let session = state.session(id).map_err(|_| TranscriptionError::Locked)?;
        session.transcription = Some(start(session.player.visit())?);
        session.touch((self.shared.clock)());
        Ok(())
    }

    /// `None` if nothing was started since the visit was unlocked.
    pub fn transcription(&self, id: &VisitId) -> Result<Option<Status>, LibraryError> {
        let mut state = self.shared.state_after_expiry();
        Ok(state.session(id)?.transcription.as_ref().map(Job::status))
    }

    /// Returns the outcome if the transcription had already ended.
    pub fn cancel_transcription(&self, id: &VisitId) -> Result<Option<Status>, LibraryError> {
        let mut state = self.shared.state_after_expiry();
        let session = state.session(id)?;
        let ended = session.transcription.take().and_then(|job| job.cancel());
        session.touch((self.shared.clock)());
        Ok(ended)
    }

    /// Reads the file every time, so the interface shows what was really saved.
    pub fn saved_transcript(&self, id: &VisitId) -> Result<SavedTranscript, LibraryError> {
        let mut state = self.shared.state_after_expiry();
        Ok(state.session(id)?.player.transcript())
    }

    /// Deletes the unlocked visit. It ends up locked even if that fails.
    pub fn delete(&self, id: &VisitId) -> Result<(), LibraryError> {
        let mut state = self.shared.state_after_expiry();
        state.session(id)?;
        state.lock().ok_or(LibraryError::Locked)?.delete()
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
        models::{ModelError, ModelStore},
        playback::{OutputStream, Source},
        saved_visits::{synthetic::*, LibraryError},
        transcription::{Entry, Heard, Recognizer, SpokenLanguage},
        visit_folder::{audio_file, TRANSCRIPT_FILE},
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
    }

    impl Rig {
        fn new() -> Self {
            Self::with(FakeState::default())
        }

        fn with(state: FakeState) -> Self {
            let home = tempdir().unwrap();
            let folder = save(home.path(), ID).folder;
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
            }
        }

        fn unlock(&self, name: &str) -> Result<VisitDetails, LibraryError> {
            self.library
                .unlock(self.home.path(), &id(name), PASSPHRASE.into(), || false)
        }

        fn unlocked() -> Self {
            let rig = Self::new();
            rig.unlock(ID).unwrap();
            rig
        }

        /// Short and already at 16 kHz, so transcribing it again and again is fast.
        fn brief() -> Self {
            let home = tempdir().unwrap();
            let writer = Writer::new(home.path(), ID);
            writer.write(&audio_file(1), &wav(16_000, &speech(1600)));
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

        let listing = to_value(list(home.path()).unwrap()).unwrap();
        assert_eq!(listing["visits"].as_array().unwrap().len(), 1);
        let visit = &listing["visits"][0];
        assert_eq!(visit["audioFiles"], 2);
        assert_eq!(visit["hasEndFile"], true);
        let name = visit["id"].as_str().unwrap();
        let id = id(name);
        let path = folder(home.path(), name);
        let rig = Rig::with_visit(home, path, FakeState::default());
        assert_eq!(rig.library.play(&id), Err(LibraryError::Locked));
        let details = to_value(rig.unlock(name).unwrap()).unwrap();
        assert_eq!(details["promptVersion"], "recording-1");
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
            to_value(list(rig.home.path()).unwrap()).unwrap(),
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
    fn switching_locks_the_first_visit_even_if_the_second_stays_locked() {
        let rig = Rig::playing();
        save(rig.home.path(), OTHER_ID);
        let wrong = rig.library.unlock(
            rig.home.path(),
            &id(OTHER_ID),
            "pretend hiccup diarY".into(),
            || false,
        );
        assert_eq!(wrong, Err(LibraryError::CannotUnlock));
        rig.assert_silent();
        assert_eq!(rig.status(), Err(LibraryError::Locked));

        rig.unlock(OTHER_ID).unwrap();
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
        let unlock = |is_recording: &dyn Fn() -> bool| {
            rig.library
                .unlock(rig.home.path(), &id(ID), PASSPHRASE.into(), is_recording)
        };
        assert_eq!(unlock(&|| true), Err(LibraryError::Recording));
        rig.assert_silent();
        // One that starts while the passphrase is being checked.
        let starts_now = || {
            rig.library.lock();
            false
        };
        assert_eq!(unlock(&starts_now), Err(LibraryError::Locked));
        assert_eq!(rig.status(), Err(LibraryError::Locked));
    }

    #[test]
    fn checks_one_passphrase_at_a_time() {
        let rig = Rig::new();
        let second = || {
            assert_eq!(rig.unlock(ID), Err(LibraryError::Busy));
            false
        };
        rig.library
            .unlock(rig.home.path(), &id(ID), PASSPHRASE.into(), second)
            .unwrap();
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
            let task = models.begin(|| false)?;
            let (reached, waiting) = mpsc::channel();
            self.library.transcribe(&id(ID), |visit| {
                Job::start(visit, task, SpokenLanguage::Spanish, move |_| {
                    Ok(FakeModel { gate, reached })
                })
            })?;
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

    fn ready(entries: Vec<Entry>) -> SavedTranscript {
        SavedTranscript::Ready {
            language: SpokenLanguage::Spanish,
            entries,
        }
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
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
        let second = rig.transcribe(&models, None).map(drop);
        assert_eq!(second, Err(ModelError::Busy.into()));
        running.finish(&models);
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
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
        assert_eq!(rig.library.cancel_transcription(&id(ID)), Ok(None));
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
        assert_eq!(ended, Ok(Some(Status::Done)));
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
                rig.library.cancel_transcription(&id(ID)).unwrap();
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
                rig.unlock(ID).unwrap();
            }
        }
        println!("saved before the stop in {saved} of 60 rounds");

        let running = rig.transcribing(&models);
        running.gate.send(()).unwrap();
        rig.library.delete(&id(ID)).unwrap();
        models.wait_until_idle();
        assert!(!rig.folder.exists());
    }

    #[test]
    fn deleting_mid_step_removes_the_visit() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        rig.library.delete(&id(ID)).unwrap();
        assert!(!rig.folder.exists());
        running.finish(&models);
    }

    #[test]
    fn canceling_keeps_the_visit_open_and_saves_nothing() {
        let (rig, models) = (Rig::unlocked(), models());
        let running = rig.transcribing(&models);
        rig.library.cancel_transcription(&id(ID)).unwrap();
        running.finish(&models);
        assert_eq!(rig.library.transcription(&id(ID)), Ok(None));
        assert_eq!(rig.transcript(), SavedTranscript::None);
        assert!(rig.status().is_ok());
    }

    #[test]
    fn transcribing_does_not_put_off_the_idle_lock() {
        let (rig, models) = (Rig::unlocked(), models());
        rig.clock.advance(4 * MINUTE);
        let running = rig.transcribing(&models);
        // Starting it was a use of the controls. Asking about it is not.
        rig.clock.advance(4 * MINUTE);
        assert!(rig.library.transcription(&id(ID)).is_ok());
        rig.clock.advance(MINUTE);
        assert_eq!(
            rig.library.transcription(&id(ID)),
            Err(LibraryError::Locked)
        );
        running.finish(&models);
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
