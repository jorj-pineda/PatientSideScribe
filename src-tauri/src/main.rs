#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod consent;
mod microphone;
mod private_files;
mod recording;
mod sample_copy;
mod visit_folder;

use std::path::Path;

use consent::{AttemptId, Confirmation, ConsentPrompt};
use microphone::SystemMicrophone;
use recording::{Interruption, Recorder, StartError, Status};
use sample_copy::{CopyError, SampleVisit};
use tauri::{
    webview::{PageLoadEvent, PermissionResponse},
    AppHandle, Manager, RunEvent, State, WindowEvent,
};

fn main() -> tauri::Result<()> {
    let builder = tauri::Builder::default()
        .manage(Recorder::new(SystemMicrophone))
        // The webview would otherwise get the microphone without asking Rust.
        .on_permission_request(|_, _| PermissionResponse::Deny)
        // A new page has lost track of the recording and any open prompt.
        .on_page_load(|webview, page| {
            if page.event() == PageLoadEvent::Started {
                let recorder = webview.state::<Recorder>();
                recorder.interrupt(Interruption::Reloaded);
            }
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::Destroyed) {
                let recorder = window.state::<Recorder>();
                recorder.interrupt(Interruption::AppClosed);
            }
        });
    // Without a page there is no stop control.
    #[cfg(target_os = "macos")]
    let builder = builder.on_web_content_process_terminate(|webview| {
        let recorder = webview.state::<Recorder>();
        recorder.interrupt(Interruption::Unexpected);
    });

    builder
        .invoke_handler(tauri::generate_handler![
            begin_recording_consent,
            cancel_recording_consent,
            start_recording,
            stop_recording,
            recording_status,
            has_sample_copy,
            save_sample_copy,
            reopen_sample_copy,
            delete_sample_copy
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Recorder>().shut_down();
            }
        });
    Ok(())
}

#[tauri::command]
fn begin_recording_consent(recorder: State<'_, Recorder>) -> Result<ConsentPrompt, StartError> {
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
    confirmation: Confirmation,
    passphrase: String,
) -> Result<(), StartError> {
    let home = app
        .path()
        .home_dir()
        .map_err(|_| StartError::Consent(consent::ConsentError::Unavailable))?;
    recorder.start(home, &confirmation, passphrase.into())
}

// Off the main thread because closing a device can take a moment.
#[tauri::command(async)]
fn stop_recording(recorder: State<'_, Recorder>) {
    recorder.stop();
}

#[tauri::command]
fn recording_status(recorder: State<'_, Recorder>) -> Status {
    recorder.status()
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
