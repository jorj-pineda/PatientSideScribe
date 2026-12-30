#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod consent;
#[cfg(test)]
mod faults;
mod library;
mod microphone;
mod models;
mod playback;
mod private_files;
mod recording;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod recording_indicator;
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

use consent::{AttemptId, Confirmation, ConsentPrompt};
use library::Library;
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
            list_visits,
            unlock_visit,
            lock_visit,
            delete_visit,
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
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
) -> Result<ConsentPrompt, StartError> {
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
    passphrase: String,
) -> Result<(), StartError> {
    let home = app
        .path()
        .home_dir()
        .map_err(|_| StartError::Consent(consent::ConsentError::Unavailable))?;
    recorder.start(home, &confirmation, passphrase.into(), || {
        library.lock();
        models.interrupt(ModelError::Recording);
    })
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
fn list_visits(app: AppHandle, recorder: State<'_, Recorder>) -> Result<Listing, LibraryError> {
    if recorder.is_active() {
        return Err(LibraryError::Recording);
    }
    let home = app.path().home_dir().map_err(|_| LibraryError::Storage)?;
    saved_visits::list(&home)
}

#[tauri::command(async)]
fn unlock_visit(
    app: AppHandle,
    recorder: State<'_, Recorder>,
    library: State<'_, Library>,
    visit_id: VisitId,
    passphrase: String,
) -> Result<VisitDetails, LibraryError> {
    let home = app.path().home_dir().map_err(|_| LibraryError::Storage)?;
    library.unlock(&home, &visit_id, passphrase.into(), || recorder.is_active())
}

#[tauri::command(async)]
fn lock_visit(library: State<'_, Library>) {
    library.lock();
}

#[tauri::command(async)]
fn delete_visit(library: State<'_, Library>, visit_id: VisitId) -> Result<(), LibraryError> {
    library.delete(&visit_id)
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
) -> Result<Option<transcription::Status>, LibraryError> {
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
