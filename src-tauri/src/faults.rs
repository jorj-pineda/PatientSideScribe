use std::{
    cell::{Cell, RefCell},
    fs::File,
    io::{self, Write},
    process,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    PartialWrite,
    FileSync,
    Rename,
    FolderSync,
}

#[derive(Debug, Clone, Copy)]
pub enum Effect {
    FailOnce(io::ErrorKind),
    DiskStaysFull,
    Exit(i32),
    /// Skips the cleanup after a failed call, as a crash would.
    Panic,
}

#[derive(Debug, Clone)]
pub struct Fault {
    part: u32,
    stage: Stage,
    effect: Effect,
    hits: Arc<AtomicUsize>,
}

thread_local! {
    static INSTALLED: RefCell<Option<Fault>> = const { RefCell::new(None) };
    static PART: Cell<u32> = const { Cell::new(0) };
}

impl Fault {
    pub fn new(part: u32, stage: Stage, effect: Effect) -> Self {
        Self {
            part,
            stage,
            effect,
            hits: Arc::default(),
        }
    }

    pub fn install(&self) {
        INSTALLED.set(Some(self.clone()));
    }

    pub fn clear() {
        INSTALLED.set(None);
        PART.set(0);
    }

    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }

    fn is_due(&self, stage: Stage) -> bool {
        match (self.hits(), self.effect) {
            (0, _) => (PART.get(), stage) == (self.part, self.stage),
            (_, Effect::DiskStaysFull) => stage == Stage::PartialWrite,
            _ => false,
        }
    }
}

/// Counts from 1. Before the first call, part 0 is being saved.
pub fn saving_part(number: u32) {
    PART.set(number);
}

pub fn check(stage: Stage) -> io::Result<()> {
    due(stage).map_or(Ok(()), happen)
}

pub fn check_write(file: &mut File, ciphertext: &[u8]) -> io::Result<()> {
    let Some(effect) = due(Stage::PartialWrite) else {
        return Ok(());
    };
    file.write_all(&ciphertext[..ciphertext.len() / 2])?;
    happen(effect)
}

fn due(stage: Stage) -> Option<Effect> {
    INSTALLED.with_borrow(|fault| {
        let fault = fault.as_ref().filter(|fault| fault.is_due(stage))?;
        fault.hits.fetch_add(1, Ordering::SeqCst);
        Some(fault.effect)
    })
}

fn happen(effect: Effect) -> io::Result<()> {
    match effect {
        Effect::FailOnce(kind) => Err(kind.into()),
        Effect::DiskStaysFull => Err(io::ErrorKind::StorageFull.into()),
        Effect::Exit(code) => process::exit(code),
        Effect::Panic => panic!("synthetic crash"),
    }
}
