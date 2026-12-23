//! Holds the only visit that can be unlocked at a time. The key stays here.
//! The interface gets details and a position, never the key or the audio.

use std::{
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError, TryLockError},
};

use age::secrecy::SecretString;

use crate::{
    playback::{Playback, Player, Speaker},
    saved_visits::{LibraryError, UnlockedVisit, VisitDetails, VisitId},
};

pub struct Library {
    speaker: Box<dyn Speaker>,
    /// One passphrase check at a time, because each needs 256 MiB.
    unlocking: Mutex<()>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Goes up with every lock, so an unlock that was overtaken is thrown away.
    generation: u64,
    player: Option<Player>,
}

impl State {
    /// Silences playback before it returns.
    fn lock(&mut self) -> Option<UnlockedVisit> {
        self.generation += 1;
        self.player.take().and_then(Player::into_visit)
    }

    fn player(&mut self, id: &VisitId) -> Result<&mut Player, LibraryError> {
        self.player
            .as_mut()
            .filter(|player| player.details().id == *id)
            .ok_or(LibraryError::Locked)
    }
}

impl Library {
    pub fn new(speaker: impl Speaker + 'static) -> Self {
        Self {
            speaker: Box::new(speaker),
            unlocking: Mutex::default(),
            state: Mutex::default(),
        }
    }

    /// Stops playback, forgets the key, and cancels an unlock in progress.
    pub fn lock(&self) {
        self.state().lock();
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
            let mut state = self.state();
            state.lock();
            state.generation
        };
        if is_recording() {
            return Err(LibraryError::Recording);
        }
        let visit = UnlockedVisit::unlock(home, id, passphrase)?;

        let mut state = self.state();
        if state.generation != generation {
            return Err(LibraryError::Locked);
        }
        let details = visit.details().clone();
        state.player = Some(Player::new(visit));
        Ok(details)
    }

    pub fn play(&self, id: &VisitId) -> Result<Playback, LibraryError> {
        let mut state = self.state();
        let player = state.player(id)?;
        player.play(&*self.speaker);
        Ok(player.status())
    }

    pub fn seek(&self, id: &VisitId, position_ms: u64) -> Result<Playback, LibraryError> {
        let mut state = self.state();
        let player = state.player(id)?;
        player.seek(position_ms, &*self.speaker);
        Ok(player.status())
    }

    pub fn pause(&self) {
        if let Some(player) = &mut self.state().player {
            player.pause();
        }
    }

    pub fn status(&self, id: &VisitId) -> Result<Playback, LibraryError> {
        Ok(self.state().player(id)?.status())
    }

    /// Deletes the unlocked visit. It ends up locked even if that fails.
    pub fn delete(&self, id: &VisitId) -> Result<(), LibraryError> {
        let mut state = self.state();
        state.player(id)?;
        state.lock().ok_or(LibraryError::Locked)?.delete()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::PathBuf,
        sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        },
        thread,
        time::{Duration, Instant},
    };

    use tempfile::{tempdir, TempDir};

    use super::*;
    use crate::{
        playback::{OutputStream, Source},
        saved_visits::{synthetic::*, LibraryError},
        visit_folder::audio_file,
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

    struct Rig {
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
            let speaker = FakeSpeaker(Arc::new(state));
            Self {
                folder: save(home.path(), ID).folder,
                home,
                library: Library::new(speaker.clone()),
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
            let mut source = self.speaker.0.source.lock().unwrap();
            let source = source.as_mut().unwrap();
            let mut heard = Vec::new();
            let start = Instant::now();
            while heard.len() < count {
                assert!(start.elapsed() < Duration::from_secs(30));
                match source.ready() {
                    0 => thread::sleep(Duration::from_millis(1)),
                    _ => {
                        source.next_sample(RATE);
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
}
