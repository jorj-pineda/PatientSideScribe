#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod consent;
#[cfg(test)]
mod faults;
mod library;
mod library_key;
mod microphone;
mod models;
mod playback;
mod private_files;
mod recording;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod recording_indicator;
mod recovery_code;
mod sample_copy;
mod saved_visits;
mod speaker;
mod speech_audio;
mod transcript_file;
mod transcription;
mod visit_folder;
mod whisper;

use std::{
    io,
    path::{Path, PathBuf},
};

use age::secrecy::{ExposeSecret, SecretString};
use consent::{AttemptId, Confirmation, ConsentPrompt};
use library::{Library, LibraryView};
use library_key::KeyError;
use microphone::SystemMicrophone;
use models::{ModelError, ModelStore};
use playback::Playback;
use recording::{Interruption, Recorder, StartError, Status};
use sample_copy::{CopyError, SampleVisit};
use saved_visits::{LibraryError, Listing, VisitDetails, VisitId};
use serde::Serialize;
use speaker::SystemSpeaker;
use tauri::{
    webview::{PageLoadEvent, PermissionResponse},
    AppHandle, Manager, RunEvent, Runtime, State, WebviewWindow, WindowEvent,
};
use transcript_file::SavedTranscript;
use transcription::{Job, SpokenLanguage, TranscriptionError};
use whisper::Whisper;

fn main() -> tauri::Result<()> {
    let builder = tauri::Builder::default()
        .manage(Recorder::new(SystemMicrophone))
        .manage(Library::new(SystemSpeaker))
        .manage(ModelStore::pinned()?)
        // The webview would otherwise get the microphone without asking Rust.
        .on_permission_request(|_, _| PermissionResponse::Deny)
        // A new page has lost track of the recording, any open prompt, and the
        // unlocked visit.
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started {
                end_all(webview, Interruption::Reloaded);
            }
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed) {
                end_all(window, Interruption::AppClosed);
            }
        });
    #[cfg(target_os = "macos")]
    let builder = builder
        .on_web_content_process_terminate(|webview| end_all(webview, Interruption::Unexpected));

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let builder = builder.setup(|app| {
        recording_indicator::install(app.handle());
        Ok(())
    });

    builder
        .invoke_handler(tauri::generate_handler![
            begin_recording_consent,
            cancel_recording_consent,
            start_recording,
            stop_recording,
            recording_status,
            library_status,
            begin_library_setup,
            finish_library_setup,
            cancel_library_setup,
            unlock_library,
            lock_library,
            reset_library_passphrase,
            list_visits,
            open_visit,
            close_visit,
            delete_visit,
            delete_locked_visit,
            play_visit,
            pause_visit,
            seek_visit,
            playback_status,
            start_transcription,
            transcription_status,
            cancel_transcription,
            saved_transcript,
            has_sample_copy,
            save_sample_copy,
            reopen_sample_copy,
            delete_sample_copy,
            has_model,
            import_model,
            verify_model,
            cancel_model_task
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                end_all(app, Interruption::AppClosed);
                #[cfg(any(target_os = "macos", target_os = "windows"))]
                recording_indicator::remove(app);
                app.state::<Recorder>().shut_down();
                app.state::<ModelStore>().wait_until_idle();
            }
        });
    Ok(())
}

fn end_all<R: Runtime>(app: &impl Manager<R>, reason: Interruption) {
    app.state::<Recorder>().interrupt(reason);
    app.state::<Library>().lock();
    app.state::<ModelStore>().interrupt(ModelError::Canceled);
}

#[tauri::command]
fn begin_recording_consent(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
) -> Result<ConsentPrompt, StartError> {
    // Found out before the patient asks everyone. `start_recording` checks again.
    library_key::recording_key(&recording_home(&app)?).map_err(|_| StartError::LibraryNotReady)?;
    // The prompt covers the pause button.
    library.pause();
    recorder.begin_consent()
}

#[tauri::command]
fn cancel_recording_consent(recorder: State<'_, Recorder>, attempt_id: AttemptId) {
    recorder.cancel_consent(&attempt_id);
}

#[tauri::command]
fn start_recording(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    models: State<'_, ModelStore>,
    confirmation: Confirmation,
) -> Result<(), StartError> {
    recorder.start(recording_home(&app)?, &confirmation, || {
        library.lock();
        models.interrupt(ModelError::Recording);
    })
}

fn recording_home(app: &AppHandle) -> Result<PathBuf, StartError> {
    app.path()
        .home_dir()
        .map_err(|_| StartError::Consent(consent::ConsentError::Unavailable))
}

// Off the main thread because closing a device can take a moment.
#[tauri::command(async)]
fn stop_recording(recorder: State<'_, Recorder>) {
    recorder.stop();
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RecordingView {
    #[serde(flatten)]
    status: Status,
    indicator_failed: bool,
}

#[tauri::command]
fn recording_status(_app: AppHandle, recorder: State<'_, Recorder>) -> RecordingView {
    RecordingView {
        status: recorder.status(),
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        indicator_failed: recording_indicator::has_failed(&_app),
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        indicator_failed: false,
    }
}

// The library commands wait for disks, passphrase checks, and audio devices.
#[tauri::command(async)]
fn library_status(app: AppHandle, library: State<'_, Library>) -> Result<LibraryView, KeyError> {
    library.view(&key_home(&app)?)
}

/// Returns the recovery code, which the patient has to see once. Rust keeps it
/// in memory only until the setup ends.
#[tauri::command(async)]
fn begin_library_setup(
    app: AppHandle,
    library: State<'_, Library>,
    passphrase: String,
) -> Result<String, KeyError> {
    let code = library.begin_setup(&key_home(&app)?, passphrase.into())?;
    Ok(code.expose_secret().into())
}

#[tauri::command(async)]
fn finish_library_setup(
    app: AppHandle,
    library: State<'_, Library>,
    code: String,
) -> Result<(), KeyError> {
    let code = SecretString::from(code);
    library.finish_setup(&key_home(&app)?, code.expose_secret())
}

#[tauri::command(async)]
fn cancel_library_setup(library: State<'_, Library>) {
    library.cancel_setup();
}

#[tauri::command(async)]
fn unlock_library(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    passphrase: String,
) -> Result<(), KeyError> {
    library.unlock(&key_home(&app)?, passphrase.into(), || recorder.is_active())
}

#[tauri::command(async)]
fn lock_library(library: State<'_, Library>) {
    library.lock();
}

#[tauri::command(async)]
fn reset_library_passphrase(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    code: String,
    passphrase: String,
) -> Result<(), KeyError> {
    library.reset_passphrase(&key_home(&app)?, code.into(), passphrase.into(), || {
        recorder.is_active()
    })
}

fn key_home(app: &AppHandle) -> Result<PathBuf, KeyError> {
    app.path().home_dir().map_err(|_| KeyError::Storage)
}

fn visits_home(app: &AppHandle) -> Result<PathBuf, LibraryError> {
    app.path().home_dir().map_err(|_| LibraryError::Storage)
}

#[tauri::command(async)]
fn list_visits(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
) -> Result<Listing, LibraryError> {
    if recorder.is_active() {
        return Err(LibraryError::Recording);
    }
    library.list(&visits_home(&app)?)
}

/// Only visits from before the library key come with a passphrase.
#[tauri::command(async)]
fn open_visit(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    visit_id: VisitId,
    passphrase: Option<String>,
) -> Result<VisitDetails, LibraryError> {
    let passphrase = passphrase.map(SecretString::from);
    library.open(&visits_home(&app)?, &visit_id, passphrase, || {
        recorder.is_active()
    })
}

#[tauri::command(async)]
fn close_visit(library: State<'_, Library>) {
    library.close();
}

#[tauri::command(async)]
fn delete_visit(library: State<'_, Library>, visit_id: VisitId) -> Result<(), LibraryError> {
    library.delete(&visit_id)
}

#[tauri::command(async)]
fn delete_locked_visit(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    visit_id: VisitId,
) -> Result<(), LibraryError> {
    library.delete_locked(&visits_home(&app)?, &visit_id, || recorder.is_active())
}

#[tauri::command(async)]
fn play_visit(library: State<'_, Library>, visit_id: VisitId) -> Result<Playback, LibraryError> {
    library.play(&visit_id)
}

#[tauri::command(async)]
fn pause_visit(library: State<'_, Library>) {
    library.pause();
}

#[tauri::command(async)]
fn seek_visit(
    library: State<'_, Library>,
    visit_id: VisitId,
    position_ms: u64,
) -> Result<Playback, LibraryError> {
    library.seek(&visit_id, position_ms)
}

#[tauri::command(async)]
fn playback_status(
    library: State<'_, Library>,
    visit_id: VisitId,
) -> Result<Playback, LibraryError> {
    library.status(&visit_id)
}

#[tauri::command(async)]
fn start_transcription(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    models: State<'_, ModelStore>,
    visit_id: VisitId,
    language: SpokenLanguage,
) -> Result<(), TranscriptionError> {
    let data = model_data(&app)?;
    let task = models.begin(|| recorder.is_active())?;
    // A recording that starts from here on locks the library.
    library.transcribe(&visit_id, |visit| {
        Job::start(visit, task, language, move |task| {
            Whisper::load(task, &data)
        })
    })
}

#[tauri::command(async)]
fn transcription_status(
    library: State<'_, Library>,
    visit_id: VisitId,
) -> Result<Option<transcription::Status>, LibraryError> {
    library.transcription(&visit_id)
}

#[tauri::command(async)]
fn cancel_transcription(
    library: State<'_, Library>,
    visit_id: VisitId,
) -> Option<transcription::Status> {
    library.cancel_transcription(&visit_id)
}

#[tauri::command(async)]
fn saved_transcript(
    library: State<'_, Library>,
    visit_id: VisitId,
) -> Result<SavedTranscript, LibraryError> {
    library.saved_transcript(&visit_id)
}

#[tauri::command]
async fn has_sample_copy(app: AppHandle) -> Result<bool, CopyError> {
    off_main_thread(app, sample_copy::exists).await
}

#[tauri::command]
async fn save_sample_copy(app: AppHandle, passphrase: String) -> Result<(), CopyError> {
    off_main_thread(app, |home| sample_copy::save(home, passphrase.into())).await
}

#[tauri::command]
async fn reopen_sample_copy(app: AppHandle, passphrase: String) -> Result<SampleVisit, CopyError> {
    off_main_thread(app, |home| sample_copy::reopen(home, passphrase.into())).await
}

#[tauri::command]
async fn delete_sample_copy(app: AppHandle) -> Result<(), CopyError> {
    off_main_thread(app, sample_copy::delete).await
}

async fn off_main_thread<T: Send + 'static>(
    app: AppHandle,
    work: impl FnOnce(&Path) -> Result<T, CopyError> + Send + 'static,
) -> Result<T, CopyError> {
    let home = app.path().home_dir().map_err(|_| CopyError::Storage)?;
    tauri::async_runtime::spawn_blocking(move || work(&home))
        .await
        .map_err(|_| CopyError::Storage)?
}

/// Reports only whether a file is there. It can still fail `verify_model`.
#[tauri::command(async)]
fn has_model(app: AppHandle, models: State<'_, ModelStore>) -> Result<bool, ModelError> {
    models.is_present(&model_data(&app)?)
}

#[tauri::command]
async fn import_model(
    window: WebviewWindow,
    recorder: State<'_, Recorder>,
    models: State<'_, ModelStore>,
) -> Result<(), ModelError> {
    let data = model_data(&window)?;
    let task = models.begin(|| recorder.is_active())?;
    let source = task.pick(&window).await?;
    tauri::async_runtime::spawn_blocking(move || task.import(&data, &source))
        .await
        .map_err(|_| ModelError::Storage)?
}

#[tauri::command]
async fn verify_model(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    models: State<'_, ModelStore>,
) -> Result<(), ModelError> {
    let data = model_data(&app)?;
    let task = models.begin(|| recorder.is_active())?;
    tauri::async_runtime::spawn_blocking(move || task.read_verified(&data, &mut io::sink()))
        .await
        .map_err(|_| ModelError::Storage)?
}

#[tauri::command]
fn cancel_model_task(models: State<'_, ModelStore>) {
    models.interrupt(ModelError::Canceled);
}

fn model_data<R: Runtime>(app: &impl Manager<R>) -> Result<PathBuf, ModelError> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| ModelError::Storage)
}
