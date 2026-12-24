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
}

#[derive(Debug, Clone)]
pub struct Fault {
    segment: u32,
    stage: Stage,
    effect: Effect,
    hits: Arc<AtomicUsize>,
}

thread_local! {
    static INSTALLED: RefCell<Option<Fault>> = const { RefCell::new(None) };
    static SEGMENT: Cell<u32> = const { Cell::new(0) };
}

impl Fault {
    pub fn new(segment: u32, stage: Stage, effect: Effect) -> Self {
        Self {
            segment,
            stage,
            effect,
            hits: Arc::default(),
        }
    }

    pub fn install(&self) {
        INSTALLED.set(Some(self.clone()));
    }

    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }

    fn is_due(&self, stage: Stage) -> bool {
        match (self.hits(), self.effect) {
            (0, _) => (SEGMENT.get(), stage) == (self.segment, self.stage),
            (_, Effect::DiskStaysFull) => stage == Stage::PartialWrite,
            _ => false,
        }
    }
}

pub fn saving_segment(number: u32) {
    SEGMENT.set(number);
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
    }
}
