#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod sample_copy;

use std::path::Path;

use sample_copy::{CopyError, SampleVisit};
use tauri::{AppHandle, Manager};

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            has_sample_copy,
            save_sample_copy,
            reopen_sample_copy,
            delete_sample_copy
        ])
        .run(tauri::generate_context!())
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
