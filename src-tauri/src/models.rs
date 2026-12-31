//! The one Whisper model and the one overlap detector the app accepts, kept in
//! the app's local data folder and away from visits. A file there proves nothing
//! by itself, so every use goes through `Task::read_verified`.

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError},
    time::Duration,
};

use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::private_files::{create_folders, entry_is, PathError};

const SPEECH_CATALOG: &str = include_str!("../../models/whisper.json");
const SPEECH_ID: &str = "large-v3-turbo";
const OVERLAP_CATALOG: &str = include_str!("../../models/overlap.json");
const OVERLAP_ID: &str = "pyannote-segmentation-3.0";

const FOLDER: &str = "models";
const PARTIAL_PREFIX: &str = "import-";
const PARTIAL_SUFFIX: &str = ".part";

const CHUNK_BYTES: usize = 1 << 20;
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelKind {
    /// Turns speech into text.
    Speech,
    /// Finds voices that overlap. The app works without it.
    Overlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ModelError {
    /// Recording has priority over any work on the model.
    Recording,
    Busy,
    Canceled,
    PickerFailed,
    NotAFile,
    SourceUnreadable,
    /// Shorter than the pinned model, as after a download that stopped early.
    Incomplete,
    WrongFile,
    NotInstalled,
    /// The installed file no longer matches the pinned model.
    Changed,
    DiskFull,
    /// A link or an unexpected kind of file sits where the model belongs.
    UnsafeLocation,
    Storage,
}

impl From<io::Error> for ModelError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::DiskFull,
            _ => Self::Storage,
        }
    }
}

impl From<PathError> for ModelError {
    fn from(error: PathError) -> Self {
        match error {
            PathError::Unsafe => Self::UnsafeLocation,
            PathError::Storage => Self::Storage,
        }
    }
}

/// Which model wrote a transcript. It need not be the one pinned today.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelIdentity {
    id: String,
    #[serde(serialize_with = "sha256_to_hex", deserialize_with = "sha256_from_hex")]
    sha256: [u8; 32],
}

fn sha256_to_hex<S: Serializer>(digest: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error> {
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    serializer.serialize_str(&hex)
}

#[derive(Debug, Clone, Deserialize)]
struct Spec {
    id: String,
    file: String,
    bytes: u64,
    #[serde(deserialize_with = "sha256_from_hex")]
    sha256: [u8; 32],
}

fn sha256_from_hex<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 32], D::Error> {
    let hex = String::deserialize(deserializer)?;
    let mut digest = [0; 32];
    if hex.len() != 64 || !hex.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(D::Error::custom("expected 64 hexadecimal digits"));
    }
    for (index, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[index * 2..][..2], 16).map_err(D::Error::custom)?;
    }
    Ok(digest)
}

impl Spec {
    fn find(&self, data: &Path) -> Result<Option<PathBuf>, ModelError> {
        let folder = data.join(FOLDER);
        if !entry_is(&folder, fs::Metadata::is_dir)? {
            return Ok(None);
        }
        let path = folder.join(&self.file);
        Ok(entry_is(&path, fs::Metadata::is_file)?.then_some(path))
    }

    fn pinned(catalog: &str, id: &str) -> serde_json::Result<Self> {
        #[derive(Deserialize)]
        struct Catalog {
            candidates: Vec<Spec>,
        }
        let catalog: Catalog = serde_json::from_str(catalog)?;
        catalog
            .candidates
            .into_iter()
            .find(|spec| spec.id == id)
            .ok_or_else(|| serde_json::Error::custom("the pinned model is not in the catalog"))
    }
}

#[derive(Debug, Clone)]
struct Specs {
    speech: Spec,
    overlap: Spec,
}

impl Specs {
    fn pinned() -> serde_json::Result<Self> {
        Ok(Self {
            speech: Spec::pinned(SPEECH_CATALOG, SPEECH_ID)?,
            overlap: Spec::pinned(OVERLAP_CATALOG, OVERLAP_ID)?,
        })
    }

    fn get(&self, kind: ModelKind) -> &Spec {
        match kind {
            ModelKind::Speech => &self.speech,
            ModelKind::Overlap => &self.overlap,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Contents {
    Pinned,
    TooShort,
    Different,
}

/// Why a task has to stop. Only the first reason counts.
type Stop = OnceLock<ModelError>;

/// Stops one task and no later one, unlike `ModelStore::interrupt`.
#[derive(Clone)]
pub struct Stopper(Arc<Stop>);

impl Stopper {
    pub fn stop(&self, reason: ModelError) {
        let _ = self.0.set(reason);
    }

    pub fn is_stopped(&self) -> bool {
        self.reason().is_some()
    }

    pub fn reason(&self) -> Option<ModelError> {
        self.0.get().copied()
    }
}

#[derive(Default)]
struct Slot {
    running: Mutex<Option<Arc<Stop>>>,
    freed: Condvar,
}

impl Slot {
    fn running(&self) -> MutexGuard<'_, Option<Arc<Stop>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Runs one task on the models at a time.
pub struct ModelStore {
    specs: Specs,
    slot: Arc<Slot>,
}

impl ModelStore {
    pub fn pinned() -> serde_json::Result<Self> {
        Specs::pinned().map(Self::new)
    }

    fn new(specs: Specs) -> Self {
        Self {
            specs,
            slot: Arc::default(),
        }
    }

    /// Says nothing about the contents. Use `Task::read_verified` for that.
    pub fn is_present(&self, kind: ModelKind, data: &Path) -> Result<bool, ModelError> {
        Ok(self.specs.get(kind).find(data)?.is_some())
    }

    /// A recording that starts after the `is_recording` check calls
    /// `interrupt`, so the two never miss each other.
    pub fn begin(&self, is_recording: impl FnOnce() -> bool) -> Result<Task, ModelError> {
        let stop = Arc::<Stop>::default();
        {
            let mut running = self.slot.running();
            if running.is_some() {
                return Err(ModelError::Busy);
            }
            *running = Some(stop.clone());
        }
        let task = Task {
            specs: self.specs.clone(),
            stop,
            slot: self.slot.clone(),
        };
        if is_recording() {
            return Err(ModelError::Recording);
        }
        Ok(task)
    }

    /// Returns at once. The task ends with `reason` unless it has already
    /// replaced the model.
    pub fn interrupt(&self, reason: ModelError) {
        if let Some(stop) = &*self.slot.running() {
            let _ = stop.set(reason);
        }
    }

    /// Waits a limited time, so an interrupted import can remove its partial file.
    pub fn wait_until_idle(&self) {
        let _ =
            self.slot
                .freed
                .wait_timeout_while(self.slot.running(), SHUTDOWN_LIMIT, |running| {
                    running.is_some()
                });
    }
}

/// The only access to the models. No other task can replace a file until this
/// is dropped, so keep it for as long as a file is in use.
pub struct Task {
    specs: Specs,
    stop: Arc<Stop>,
    slot: Arc<Slot>,
}

impl Drop for Task {
    fn drop(&mut self) {
        *self.slot.running() = None;
        self.slot.freed.notify_all();
    }
}

impl Task {
    /// Shows the system file picker. The path never passes through the webview.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub async fn pick(
        &self,
        kind: ModelKind,
        window: &tauri::WebviewWindow,
    ) -> Result<PathBuf, ModelError> {
        let (sender, mut receiver) = tauri::async_runtime::channel(1);
        let parent = window.clone();
        let filter = self.specs.get(kind).file.clone();
        let extension = match kind {
            ModelKind::Speech => "bin",
            ModelKind::Overlap => "onnx",
        };
        window
            .run_on_main_thread(move || {
                let choice = rfd::AsyncFileDialog::new()
                    .set_parent(&parent)
                    .add_filter(filter, &[extension])
                    .pick_file();
                let _ = sender.try_send(choice);
            })
            .map_err(|_| ModelError::PickerFailed)?;
        let choice = receiver.recv().await.ok_or(ModelError::PickerFailed)?;
        let file = choice.await.ok_or(ModelError::Canceled)?;
        Ok(file.path().to_path_buf())
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub async fn pick(
        &self,
        _: ModelKind,
        _: &tauri::WebviewWindow,
    ) -> Result<PathBuf, ModelError> {
        Err(ModelError::PickerFailed)
    }

    /// Copies `source` into place if it is the pinned model. Until the copy is
    /// complete and checked, any installed model stays as it was.
    pub fn import(&self, kind: ModelKind, data: &Path, source: &Path) -> Result<(), ModelError> {
        self.keep_going()?;
        // Checked before opening, because opening a pipe would wait for a writer.
        match entry_is(source, fs::Metadata::is_file) {
            Ok(true) => {}
            Err(PathError::Unsafe) => return Err(ModelError::NotAFile),
            Ok(false) | Err(PathError::Storage) => return Err(ModelError::SourceUnreadable),
        }
        let unreadable = |_| ModelError::SourceUnreadable;
        let file = File::open(source).map_err(unreadable)?;
        let bytes = file.metadata().map_err(unreadable)?.len();
        let expected = self.specs.get(kind).bytes;
        if bytes < expected {
            return Err(ModelError::Incomplete);
        }
        if bytes > expected {
            return Err(ModelError::WrongFile);
        }
        let folder = data.join(FOLDER);
        if entry_is(&folder, fs::Metadata::is_dir)? {
            remove_abandoned_imports(&folder, source);
        }
        self.install(kind, data, file)
    }

    fn install(
        &self,
        kind: ModelKind,
        data: &Path,
        mut source: impl Read,
    ) -> Result<(), ModelError> {
        let spec = self.specs.get(kind);
        fs::create_dir_all(data)?;
        let folder = create_folders(data, &[FOLDER])?;
        let model = folder.join(&spec.file);
        entry_is(&model, fs::Metadata::is_file)?;

        let mut partial = tempfile::Builder::new()
            .prefix(PARTIAL_PREFIX)
            .suffix(PARTIAL_SUFFIX)
            .tempfile_in(&folder)?;
        // Without a lock, another copy of the app could take this for abandoned.
        // That would fail this import but could not install a bad file.
        let _ = partial.as_file().try_lock();
        match self.copy(
            spec,
            &mut source,
            partial.as_file_mut(),
            ModelError::SourceUnreadable,
        )? {
            Contents::Pinned => {}
            Contents::TooShort => return Err(ModelError::Incomplete),
            Contents::Different => return Err(ModelError::WrongFile),
        }
        partial.as_file().sync_all()?;
        // Windows cannot replace a file that is still open, and the patient may
        // have picked the installed one.
        drop(source);
        self.keep_going()?;
        partial.persist(model).map_err(|error| error.error)?;
        Ok(())
    }

    /// Copies the installed model to `to` and checks those same bytes. Until this
    /// succeeds, nothing in `to` can be trusted. Once it does, a later change to
    /// the file no longer matters.
    pub fn read_verified(
        &self,
        kind: ModelKind,
        data: &Path,
        to: &mut impl Write,
    ) -> Result<(), ModelError> {
        let spec = self.specs.get(kind);
        let path = spec.find(data)?.ok_or(ModelError::NotInstalled)?;
        match self.copy(spec, &mut File::open(path)?, to, ModelError::Storage)? {
            Contents::Pinned => Ok(()),
            Contents::TooShort | Contents::Different => Err(ModelError::Changed),
        }
    }

    pub fn model_bytes(&self, kind: ModelKind) -> u64 {
        self.specs.get(kind).bytes
    }

    pub fn model(&self, kind: ModelKind) -> ModelIdentity {
        let spec = self.specs.get(kind);
        ModelIdentity {
            id: spec.id.clone(),
            sha256: spec.sha256,
        }
    }

    pub fn stopper(&self) -> Stopper {
        Stopper(self.stop.clone())
    }

    /// Stops as soon as the input is longer than the pinned model.
    fn copy(
        &self,
        spec: &Spec,
        from: &mut impl Read,
        to: &mut impl Write,
        unreadable: ModelError,
    ) -> Result<Contents, ModelError> {
        let mut hash = Sha256::new();
        let mut total = 0;
        let mut buffer = vec![0; CHUNK_BYTES];
        loop {
            self.keep_going()?;
            let length = match from.read(&mut buffer) {
                Ok(0) => break,
                Ok(length) => length,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return Err(unreadable),
            };
            total += length as u64;
            if total > spec.bytes {
                return Ok(Contents::Different);
            }
            hash.update(&buffer[..length]);
            to.write_all(&buffer[..length])?;
        }
        Ok(if total < spec.bytes {
            Contents::TooShort
        } else if hash.finalize()[..] == spec.sha256 {
            Contents::Pinned
        } else {
            Contents::Different
        })
    }

    pub fn keep_going(&self) -> Result<(), ModelError> {
        self.stop.get().map_or(Ok(()), |reason| Err(*reason))
    }
}

/// A crash can leave a large partial copy behind. Best effort, and skips a
/// copy that another running app still holds locked.
fn remove_abandoned_imports(folder: &Path, source: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let is_partial = name
            .to_str()
            .is_some_and(|name| name.starts_with(PARTIAL_PREFIX) && name.ends_with(PARTIAL_SUFFIX));
        let path = entry.path();
        if !is_partial
            || entry_is(&path, fs::Metadata::is_file) != Ok(true)
            || !matches!(same_file::is_same_file(&path, source), Ok(false))
        {
            continue;
        }
        if File::open(&path).is_ok_and(|file| file.try_lock().is_ok()) {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, time::SystemTime};
    use tempfile::{tempdir, TempDir};

    const OVERLAP_FILE: &str = "overlap.onnx";
    const OVERLAP_MODEL: &[u8] = b"synthetic overlap model";

    /// Longer than one chunk, so a task can stop partway.
    fn model_bytes() -> Vec<u8> {
        (0..CHUNK_BYTES * 2 + 7).map(|i| (i % 251) as u8).collect()
    }

    struct Fixture {
        home: TempDir,
        store: ModelStore,
    }

    impl Fixture {
        fn new() -> Self {
            let model = model_bytes();
            let home = tempdir().unwrap();
            let visit = home.path().join("Patient Side Scribe/visits/synthetic");
            fs::create_dir_all(&visit).unwrap();
            fs::write(visit.join("visit.age"), "synthetic visit").unwrap();
            Self {
                home,
                store: ModelStore::new(Specs {
                    speech: Spec {
                        id: "synthetic".into(),
                        file: "ggml-large-v3-turbo.bin".into(),
                        bytes: model.len() as u64,
                        sha256: Sha256::digest(&model).into(),
                    },
                    overlap: Spec {
                        id: "synthetic overlap".into(),
                        file: OVERLAP_FILE.into(),
                        bytes: OVERLAP_MODEL.len() as u64,
                        sha256: Sha256::digest(OVERLAP_MODEL).into(),
                    },
                }),
            }
        }

        fn data(&self) -> PathBuf {
            self.home.path().join("local data/app")
        }

        fn model(&self) -> PathBuf {
            self.data().join("models/ggml-large-v3-turbo.bin")
        }

        fn source(&self, bytes: &[u8]) -> PathBuf {
            let path = self.home.path().join("chosen.bin");
            fs::write(&path, bytes).unwrap();
            path
        }

        fn begin(&self) -> Task {
            self.store.begin(|| false).unwrap()
        }

        fn import(&self, source: &Path) -> Result<(), ModelError> {
            self.begin().import(ModelKind::Speech, &self.data(), source)
        }

        fn verify(&self) -> Result<(), ModelError> {
            self.begin()
                .read_verified(ModelKind::Speech, &self.data(), &mut io::sink())
        }

        /// Puts a file in place without the import checks.
        fn place(&self, bytes: &[u8]) {
            fs::create_dir_all(self.data().join("models")).unwrap();
            fs::write(self.model(), bytes).unwrap();
        }

        /// Every file under the temporary home, with its contents.
        fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
            let mut found = BTreeMap::new();
            let mut folders = vec![self.home.path().to_path_buf()];
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(folder).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        folders.push(path);
                    } else {
                        found.insert(path.clone(), fs::read(path).unwrap());
                    }
                }
            }
            found
        }
    }

    #[test]
    fn pins_one_model_of_each_kind() {
        let Specs {
            speech: spec,
            overlap,
        } = Specs::pinned().unwrap();
        assert_eq!(overlap.id, "pyannote-segmentation-3.0");
        assert_eq!(overlap.bytes, 5_992_913);
        assert_eq!(overlap.sha256[..4], [0x22, 0x0a, 0xd6, 0x7c]);
        assert_eq!(overlap.sha256[28..], [0x93, 0x8e, 0x10, 0x79]);
        assert_eq!(overlap.file, "pyannote-segmentation-3.0.onnx");
        assert_eq!(spec.id, "large-v3-turbo");
        assert_eq!(spec.bytes, 1_624_555_275);
        assert_eq!(spec.sha256[..4], [0x1f, 0xc7, 0x0f, 0x77]);
        assert_eq!(spec.sha256[28..], [0xe8, 0xe2, 0xbc, 0x69]);
        assert_eq!(spec.file, "ggml-large-v3-turbo.bin");
    }

    #[test]
    fn imports_the_pinned_model_and_adds_no_other_file() {
        let fixture = Fixture::new();
        let source = fixture.source(&model_bytes());
        let mut expected = fixture.files();
        assert_eq!(
            fixture.store.is_present(ModelKind::Speech, &fixture.data()),
            Ok(false)
        );

        assert_eq!(fixture.import(&source), Ok(()));

        expected.insert(fixture.model(), model_bytes());
        assert!(fixture.files() == expected);
        assert_eq!(
            fixture.store.is_present(ModelKind::Speech, &fixture.data()),
            Ok(true)
        );
    }

    #[test]
    fn neither_model_is_accepted_or_replaced_as_the_other() {
        let fixture = Fixture::new();
        fixture.place(&model_bytes());
        let (task, data) = (fixture.begin(), fixture.data());
        let overlap = |source: &[u8]| {
            let source = fixture.source(source);
            task.import(ModelKind::Overlap, &data, &source)
        };
        let verify = |kind| task.read_verified(kind, &data, &mut io::sink());

        assert_eq!(overlap(&model_bytes()), Err(ModelError::WrongFile));
        assert_eq!(verify(ModelKind::Overlap), Err(ModelError::NotInstalled));
        assert_eq!(overlap(OVERLAP_MODEL), Ok(()));
        assert_eq!(verify(ModelKind::Overlap), Ok(()));
        assert_eq!(verify(ModelKind::Speech), Ok(()));

        let mut changed = OVERLAP_MODEL.to_vec();
        changed[0] ^= 1;
        fs::write(data.join(FOLDER).join(OVERLAP_FILE), changed).unwrap();
        assert_eq!(verify(ModelKind::Overlap), Err(ModelError::Changed));
        assert_eq!(verify(ModelKind::Speech), Ok(()));
    }

    #[test]
    fn a_verified_model_is_read_in_full() {
        let fixture = Fixture::new();
        fixture.place(&model_bytes());
        let mut read = Vec::new();
        let task = fixture.begin();
        task.read_verified(ModelKind::Speech, &fixture.data(), &mut read)
            .unwrap();
        assert!(read == model_bytes());
    }

    #[test]
    fn refuses_bad_files_and_changes_nothing() {
        let mut same_size = model_bytes();
        *same_size.last_mut().unwrap() ^= 1;
        let truncated = &model_bytes()[..CHUNK_BYTES];
        let longer = [model_bytes(), vec![0]].concat();
        for (bytes, error) in [
            (&b""[..], ModelError::Incomplete),
            (truncated, ModelError::Incomplete),
            (&longer, ModelError::WrongFile),
            (&same_size, ModelError::WrongFile),
        ] {
            for installed in [None, Some(b"earlier model")] {
                let fixture = Fixture::new();
                if let Some(installed) = installed {
                    fixture.place(installed);
                }
                let source = fixture.source(bytes);
                let before = fixture.files();
                assert_eq!(fixture.import(&source), Err(error));
                assert!(fixture.files() == before, "{error:?}");
            }
        }
    }

    #[test]
    fn checks_the_copied_bytes_and_not_just_the_reported_size() {
        for (bytes, error) in [
            (&model_bytes()[..CHUNK_BYTES], ModelError::Incomplete),
            (&[model_bytes(), vec![0]].concat(), ModelError::WrongFile),
        ] {
            let fixture = Fixture::new();
            let before = fixture.files();
            let result = fixture
                .begin()
                .install(ModelKind::Speech, &fixture.data(), bytes);
            assert_eq!(result, Err(error));
            assert!(fixture.files() == before);
        }
    }

    #[test]
    fn refuses_a_source_that_is_missing_or_not_a_file() {
        let fixture = Fixture::new();
        let missing = fixture.home.path().join("missing.bin");
        assert_eq!(fixture.import(&missing), Err(ModelError::SourceUnreadable));
        assert_eq!(
            fixture.import(fixture.home.path()),
            Err(ModelError::NotAFile)
        );
        #[cfg(unix)]
        {
            let link = fixture.home.path().join("link.bin");
            let source = fixture.source(&model_bytes());
            std::os::unix::fs::symlink(source, &link).unwrap();
            assert_eq!(fixture.import(&link), Err(ModelError::NotAFile));

            let pipe = fixture.home.path().join("pipe.bin");
            let made = std::process::Command::new("mkfifo")
                .arg(&pipe)
                .status()
                .unwrap();
            assert!(made.success());
            assert_eq!(fixture.import(&pipe), Err(ModelError::NotAFile));
        }
        assert!(!fixture.data().exists());
    }

    #[test]
    fn rechecks_the_installed_file_every_time() {
        let fixture = Fixture::new();
        assert_eq!(fixture.verify(), Err(ModelError::NotInstalled));
        fixture
            .import(&fixture.source(&model_bytes()))
            .and_then(|()| fixture.verify())
            .unwrap();

        let mut flipped = model_bytes();
        flipped[CHUNK_BYTES] ^= 1;
        let longer = [model_bytes(), vec![0]].concat();
        for changed in [&flipped, &longer[..], &model_bytes()[..9], &[]] {
            fixture.place(changed);
            assert_eq!(
                fixture.store.is_present(ModelKind::Speech, &fixture.data()),
                Ok(true)
            );
            assert_eq!(fixture.verify(), Err(ModelError::Changed));
        }

        fs::remove_file(fixture.model()).unwrap();
        assert_eq!(fixture.verify(), Err(ModelError::NotInstalled));
    }

    #[test]
    fn replaces_a_damaged_model_without_touching_visits() {
        let fixture = Fixture::new();
        fixture.place(b"damaged");
        let source = fixture.source(&model_bytes());
        let mut expected = fixture.files();
        expected.insert(fixture.model(), model_bytes());

        assert_eq!(fixture.import(&source), Ok(()));
        assert!(fixture.files() == expected);
        assert_eq!(fixture.verify(), Ok(()));
    }

    #[test]
    fn can_import_the_installed_file_over_itself() {
        let fixture = Fixture::new();
        fixture.place(&model_bytes());
        assert_eq!(fixture.import(&fixture.model()), Ok(()));
        assert_eq!(fixture.verify(), Ok(()));
    }

    /// Interrupts the store after the first chunk.
    struct InterruptedRead<'a> {
        bytes: &'a [u8],
        store: &'a ModelStore,
        reason: ModelError,
    }

    impl Read for InterruptedRead<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            let length = self.bytes.read(buffer)?;
            self.store.interrupt(self.reason);
            Ok(length)
        }
    }

    #[test]
    fn stopping_partway_keeps_the_installed_model_and_frees_the_store() {
        for reason in [ModelError::Canceled, ModelError::Recording] {
            let fixture = Fixture::new();
            fixture.place(b"earlier model");
            let before = fixture.files();
            let source = InterruptedRead {
                bytes: &model_bytes(),
                store: &fixture.store,
                reason,
            };
            let task = fixture.begin();
            assert_eq!(
                task.install(ModelKind::Speech, &fixture.data(), source),
                Err(reason)
            );
            assert!(fixture.files() == before);
            drop(task);

            let source = fixture.source(&model_bytes());
            assert_eq!(fixture.import(&source), Ok(()));
        }
    }

    #[test]
    fn stopping_ends_a_check() {
        let fixture = Fixture::new();
        fixture.place(&model_bytes());
        let task = fixture.begin();
        fixture.store.interrupt(ModelError::Canceled);
        let result = task.read_verified(ModelKind::Speech, &fixture.data(), &mut io::sink());
        assert_eq!(result, Err(ModelError::Canceled));
    }

    #[test]
    fn a_source_that_fails_partway_changes_nothing() {
        struct Failing(bool);
        impl Read for Failing {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    return Err(io::Error::other("unplugged"));
                }
                Ok(buffer.len())
            }
        }
        let fixture = Fixture::new();
        fixture.place(b"earlier model");
        let before = fixture.files();
        let result = fixture
            .begin()
            .install(ModelKind::Speech, &fixture.data(), Failing(false));
        assert_eq!(result, Err(ModelError::SourceUnreadable));
        assert!(fixture.files() == before);
    }

    #[test]
    fn runs_one_task_at_a_time_and_none_while_recording() {
        let fixture = Fixture::new();
        let begin = |recording| fixture.store.begin(|| recording).map(drop);
        let task = fixture.begin();
        assert_eq!(begin(false), Err(ModelError::Busy));
        drop(task);
        assert_eq!(begin(true), Err(ModelError::Recording));
        assert_eq!(begin(false), Ok(()));
    }

    #[test]
    fn cleanup_preserves_the_selected_source() {
        let fixture = Fixture::new();
        fixture.place(b"earlier model");
        let selected = fixture.data().join("models/import-selected.part");
        fs::write(&selected, model_bytes()).unwrap();
        assert_eq!(fixture.import(&selected), Ok(()));
        assert_eq!(fs::read(selected).unwrap(), model_bytes());
    }

    #[test]
    fn removes_abandoned_copies_but_not_one_in_progress() {
        let fixture = Fixture::new();
        fixture.place(b"earlier model");
        let folder = fixture.data().join("models");
        let [abandoned, active, unrelated] =
            ["import-old.part", "import-busy.part", "notes.part"].map(|name| folder.join(name));
        for path in [&abandoned, &active, &unrelated] {
            fs::write(path, "partial").unwrap();
        }
        let held = File::open(&active).unwrap();
        held.try_lock().unwrap();

        assert_eq!(fixture.import(&fixture.source(&model_bytes())), Ok(()));
        assert!(!abandoned.exists());
        assert!(active.exists() && unrelated.exists());
    }

    #[test]
    fn refuses_a_folder_where_the_model_belongs() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.model()).unwrap();
        let source = fixture.source(&model_bytes());
        let refused = Err(ModelError::UnsafeLocation);
        assert_eq!(fixture.import(&source), refused);
        assert_eq!(fixture.verify(), refused);
        assert_eq!(
            fixture
                .store
                .is_present(ModelKind::Speech, &fixture.data())
                .map(drop),
            refused
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_links_in_the_models_folder_and_leaves_their_targets_alone() {
        use std::os::unix::fs::symlink;

        for link_folder in [true, false] {
            let fixture = Fixture::new();
            fixture.place(b"earlier model");
            let link = if link_folder {
                fixture.data().join("models")
            } else {
                fixture.model()
            };
            let target = fixture.home.path().join("elsewhere");
            fs::rename(&link, &target).unwrap();
            symlink(&target, &link).unwrap();
            let source = fixture.source(&model_bytes());
            let before = fixture.files();

            let refused = Err(ModelError::UnsafeLocation);
            assert_eq!(fixture.import(&source), refused);
            assert_eq!(fixture.verify(), refused);
            assert!(fixture.files() == before);
        }
    }

    /// Copies the real model to a temporary folder. Reads the source only.
    #[test]
    #[ignore = "set PSS_TURBO_MODEL to a local ggml-large-v3-turbo.bin"]
    fn imports_the_real_model() {
        let source = PathBuf::from(std::env::var_os("PSS_TURBO_MODEL").expect("PSS_TURBO_MODEL"));
        let stat = |path: &Path| -> (u64, SystemTime) {
            let metadata = fs::metadata(path).unwrap();
            (metadata.len(), metadata.modified().unwrap())
        };
        let before = stat(&source);
        let data = tempdir().unwrap();
        let store = ModelStore::pinned().unwrap();

        let task = store.begin(|| false).unwrap();
        task.import(ModelKind::Speech, data.path(), &source)
            .unwrap();
        let recheck = || task.read_verified(ModelKind::Speech, data.path(), &mut io::sink());
        assert_eq!(recheck(), Ok(()));
        assert_eq!(fs::read_dir(data.path().join(FOLDER)).unwrap().count(), 1);

        let installed = data.path().join(FOLDER).join(&store.specs.speech.file);
        let mut changed = fs::OpenOptions::new().write(true).open(installed).unwrap();
        io::Seek::seek(&mut changed, io::SeekFrom::Start(800_000_000)).unwrap();
        changed.write_all(b"changed").unwrap();
        assert_eq!(recheck(), Err(ModelError::Changed));
        assert_eq!(stat(&source), before);
    }
}
