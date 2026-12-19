mod crop;

use std::path::PathBuf;

use tauri_plugin_opener::OpenerExt;

#[tauri::command]
fn expand_paths(paths: Vec<String>) -> crop::Batch {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    crop::expand(&paths)
}

#[tauri::command(async)]
fn export_crop(req: crop::ExportRequest) -> Result<crop::ExportResult, String> {
    crop::export(&req)
}

/// Images or folders given on the command line (`rich-presence-cropper.exe <dossier>`, "Ouvrir avec").
#[tauri::command]
fn startup_paths() -> Vec<String> {
    std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect()
}

/// Sends a source image to the recycle bin (never a permanent delete).
#[tauri::command(async)]
fn trash_file(path: String) -> Result<(), String> {
    trash::delete(&path).map_err(|e| e.to_string())
}

#[tauri::command]
fn open_folder(app: tauri::AppHandle, path: String) -> Result<(), String> {
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![expand_paths, export_crop, open_folder, startup_paths, trash_file])
        .run(tauri::generate_context!())
        .expect("error while running Rich Presence Cropper");
}
