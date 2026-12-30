//! Plays one unlocked visit. Decrypted audio exists only in memory here, a
//! segment and a short buffer at a time.
//!
//! Every start opens a fresh output stream and every stop closes it, so a
//! paused visit holds no audio device.

use std::{
    any::Any,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, OnceLock, PoisonError, Weak,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use rtrb::{Consumer, Producer, RingBuffer};
use serde::Serialize;

use crate::{
    saved_visits::{UnlockedVisit, VisitDetails},
    transcript_file::SavedTranscript,
};

const BUFFER_SECONDS: usize = 2;
const TICK: Duration = Duration::from_millis(20);
/// Lets the audio device finish the last buffer it already took.
const TAIL: Duration = Duration::from_millis(100);
const READ_CHECK: Duration = Duration::from_millis(1);

/// Dropping this closes the audio output.
pub type OutputStream = Box<dyn Any + Send>;

pub trait Speaker: Send + Sync {
    /// Starts pulling samples from `source`. `None` if there is no usable output.
    fn open(&self, source: Source) -> Option<OutputStream>;
}

#[derive(Debug, Clone, Copy)]
enum Ending {
    Stopped,
    Finished,
    Unreadable,
    OutputLost,
}

/// Written from the audio thread, so nothing here waits for other work.
#[derive(Default)]
pub struct Signals {
    /// Only the first ending counts.
    ending: OnceLock<Ending>,
    played: AtomicU64,
}

impl Signals {
    pub fn output_lost(&self) {
        self.end(Ending::OutputLost);
    }

    fn end(&self, ending: Ending) {
        let _ = self.ending.set(ending);
    }

    fn ended(&self) -> bool {
        self.ending.get().is_some()
    }
}

/// What the audio callback pulls from. Silent once playback has ended for any
/// reason, even while the stream is still closing.
pub struct Source {
    samples: Consumer<i16>,
    signals: Arc<Signals>,
    sample_rate: u32,
    /// Position between `previous` and `next`, from 0 to 1.
    phase: f64,
    previous: f32,
    next: f32,
}

impl Source {
    pub fn signals(&self) -> Arc<Signals> {
        self.signals.clone()
    }

    /// The next sample at the output's own rate. Interpolating here avoids
    /// switching the device's rate, which would affect other apps.
    pub fn next_sample(&mut self, output_rate: u32) -> f32 {
        if self.signals.ended() {
            return 0.0;
        }
        self.phase += f64::from(self.sample_rate) / f64::from(output_rate);
        while self.phase >= 1.0 {
            self.phase -= 1.0;
            self.previous = self.next;
            self.next = match self.samples.pop() {
                Ok(sample) => {
                    self.signals.played.fetch_add(1, Ordering::Relaxed);
                    f32::from(sample) / 32768.0
                }
                // Decryption fell behind. The position waits for it.
                Err(_) => 0.0,
            };
        }
        self.previous + (self.next - self.previous) * self.phase as f32
    }

    #[cfg(test)]
    pub fn ready(&self) -> usize {
        self.samples.slots()
    }

    /// The recorded sample that `next_sample` took last.
    #[cfg(test)]
    pub fn latest(&self) -> i16 {
        (self.next * 32768.0) as i16
    }
}

/// Sound coming out. Dropping it silences the output, closes it, and waits for
/// the thread that holds the key.
struct Session {
    start: u64,
    signals: Arc<Signals>,
    stream: Arc<Mutex<Option<OutputStream>>>,
    feeder: Option<JoinHandle<()>>,
}

impl Session {
    fn start(visit: &Arc<UnlockedVisit>, start: u64, speaker: &dyn Speaker) -> Option<Self> {
        let sample_rate = visit.sample_rate()?;
        let (producer, samples) = RingBuffer::new(BUFFER_SECONDS * sample_rate as usize);
        let signals = Arc::<Signals>::default();
        let stream = speaker.open(Source {
            samples,
            signals: signals.clone(),
            sample_rate,
            phase: 0.0,
            previous: 0.0,
            next: 0.0,
        })?;
        let mut session = Self {
            start,
            signals: signals.clone(),
            stream: Arc::new(Mutex::new(Some(stream))),
            feeder: None,
        };
        let stream = session.stream.clone();
        let visit = visit.clone();
        let feeder = thread::Builder::new()
            .name("playback".into())
            .spawn(move || {
                if let Some(ending) = feed(&visit, start, producer, &signals) {
                    signals.end(ending);
                }
                close(&stream);
            });
        session.feeder = Some(feeder.ok()?);
        Some(session)
    }

    fn position(&self) -> u64 {
        self.start + self.signals.played.load(Ordering::Relaxed)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.signals.end(Ending::Stopped);
        close(&self.stream);
        if let Some(feeder) = self.feeder.take() {
            let _ = feeder.join();
        }
    }
}

fn close(stream: &Mutex<Option<OutputStream>>) {
    drop(stream.lock().unwrap_or_else(PoisonError::into_inner).take());
}

/// Decrypts ahead of the output, then waits until all of it has been played.
/// `None` if playback was stopped first.
fn feed(
    visit: &UnlockedVisit,
    start: u64,
    mut buffer: Producer<i16>,
    signals: &Signals,
) -> Option<Ending> {
    let mut position = start;
    let ending = loop {
        if position >= visit.total_samples() {
            break Ending::Finished;
        }
        let Some(samples) = visit.read_from(position) else {
            break Ending::Unreadable;
        };
        let mut rest = samples.as_slice();
        while !rest.is_empty() {
            if signals.ended() {
                return None;
            }
            let count = rest.len().min(buffer.slots());
            if let Ok(chunk) = buffer.write_chunk_uninit(count) {
                chunk.fill_from_iter(rest[..count].iter().copied());
                rest = &rest[count..];
                position += count as u64;
            }
            if !rest.is_empty() {
                thread::sleep(TICK);
            }
        }
    };
    while signals.played.load(Ordering::Relaxed) < position - start {
        if signals.ended() {
            return None;
        }
        thread::sleep(TICK);
    }
    thread::sleep(TAIL);
    Some(ending)
}

enum State {
    Paused,
    Playing(Session),
    Finished,
    /// Stopped in front of a missing or damaged part that ends at `until`.
    Unreadable {
        until: u64,
    },
    OutputLost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Playback {
    Paused { position_ms: u64 },
    Playing { position_ms: u64 },
    Finished { position_ms: u64 },
    Unreadable { position_ms: u64, until_ms: u64 },
    OutputLost { position_ms: u64 },
}

/// One unlocked visit and its place in the audio. Starts paused.
pub struct Player {
    visit: Arc<UnlockedVisit>,
    /// Out of date while playing. The session counts from its own start.
    position: u64,
    state: State,
}

impl Player {
    pub fn new(visit: UnlockedVisit) -> Self {
        Self {
            visit: Arc::new(visit),
            position: 0,
            state: State::Paused,
        }
    }

    pub fn details(&self) -> &VisitDetails {
        self.visit.details()
    }

    /// Starts over if the audio had reached its end.
    pub fn play(&mut self, speaker: &dyn Speaker) {
        self.settle();
        if matches!(self.state, State::Playing(_)) {
            return;
        }
        if self.position >= self.visit.total_samples() {
            self.position = 0;
        }
        self.state = Session::start(&self.visit, self.position, speaker)
            .map_or(State::OutputLost, State::Playing);
    }

    pub fn pause(&mut self) {
        self.settle();
        if matches!(self.state, State::Playing(_)) {
            self.state = State::Paused;
        }
    }

    /// Keeps playing from the new place only if it was already playing.
    pub fn seek(&mut self, position_ms: u64, speaker: &dyn Speaker) {
        self.settle();
        let was_playing = matches!(self.state, State::Playing(_));
        self.state = State::Paused;
        let rate = u64::from(self.visit.sample_rate().unwrap_or(0));
        self.position =
            (position_ms.saturating_mul(rate).div_ceil(1000)).min(self.visit.total_samples());
        if was_playing && self.position < self.visit.total_samples() {
            self.play(speaker);
        }
    }

    pub fn position_samples(&mut self) -> u64 {
        self.settle();
        self.position
    }

    pub fn status(&mut self) -> Playback {
        self.settle();
        let rate = u64::from(self.visit.sample_rate().unwrap_or(1));
        let to_ms = |samples: u64| samples * 1000 / rate;
        let position_ms = to_ms(self.position);
        match self.state {
            State::Paused => Playback::Paused { position_ms },
            State::Playing(_) => Playback::Playing { position_ms },
            State::Finished => Playback::Finished { position_ms },
            State::Unreadable { until } => Playback::Unreadable {
                position_ms,
                until_ms: to_ms(until),
            },
            State::OutputLost => Playback::OutputLost { position_ms },
        }
    }

    pub fn transcript(&self) -> SavedTranscript {
        self.visit.transcript()
    }

    /// For reading audio alongside playback. Hold a strong reference only for one
    /// read at a time, because `into_visit` waits for it.
    pub fn visit(&self) -> Weak<UnlockedVisit> {
        Arc::downgrade(&self.visit)
    }

    /// Stops playback and returns the visit. No one else can read it afterward.
    pub fn into_visit(self) -> UnlockedVisit {
        let Self {
            mut visit, state, ..
        } = self;
        drop(state);
        loop {
            match Arc::try_unwrap(visit) {
                Ok(visit) => return visit,
                Err(shared) => visit = shared,
            }
            thread::sleep(READ_CHECK);
        }
    }

    /// Takes over the position, and the outcome if playback ended by itself.
    fn settle(&mut self) {
        let State::Playing(session) = &self.state else {
            return;
        };
        self.position = session.position();
        self.state = match session.signals.ending.get() {
            None | Some(Ending::Stopped) => return,
            Some(Ending::Finished) => State::Finished,
            Some(Ending::OutputLost) => State::OutputLost,
            Some(Ending::Unreadable) => State::Unreadable {
                until: self.visit.next_present(self.position),
            },
        };
    }
}
