mod crop;

use std::path::PathBuf;

use tauri_plugin_opener::OpenerExt;

#[tauri::command(async)]
fn expand_paths(paths: Vec<String>) -> crop::Batch {
    let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
    crop::expand(&paths)
}

#[tauri::command(async)]
fn export_crop(req: crop::ExportRequest) -> Result<crop::ExportResult, String> {
    crop::export(&req)
}

#[tauri::command(async)]
fn copy_image(req: crop::CopyRequest) -> Result<crop::ExportResult, String> {
    crop::copy(&req, std::path::Path::new(crop::APP_SHIPS))
}

/// The numbers extra images would get if saved now (`name-2`, `name-3`…).
#[tauri::command(async)]
fn extra_numbers(req: crop::ExtraRequest) -> Vec<u32> {
    crop::extra_numbers(&req)
}

/// The exported images of the folder, and the ones the RPC already has.
#[tauri::command(async)]
fn ship_images(out_dir: String, sub_dir: String) -> crop::ShipImages {
    crop::ShipImages {
        output: crop::images_in(&std::path::Path::new(&out_dir).join(sub_dir)),
        app: crop::images_in(std::path::Path::new(crop::APP_SHIPS)),
    }
}

/// Which of these files are still there.
#[tauri::command(async)]
fn files_exist(paths: Vec<String>) -> Vec<bool> {
    paths.iter().map(|p| std::path::Path::new(p).is_file()).collect()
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

/// Takes back the last file sent to the recycle bin from `path`.
#[tauri::command(async)]
fn restore_file(path: String) -> Result<(), String> {
    restore(std::path::Path::new(&path))
}

fn restore(path: &std::path::Path) -> Result<(), String> {
    let item = trash::os_limited::list()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|i| i.original_path() == path)
        .max_by_key(|i| i.time_deleted)
        .ok_or("L'image n'est plus dans la corbeille.")?;
    trash::os_limited::restore_all([item]).map_err(|e| e.to_string())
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
        .invoke_handler(tauri::generate_handler![expand_paths, export_crop, copy_image, extra_numbers, ship_images, files_exist, open_folder, startup_paths, trash_file, restore_file])
        .run(tauri::generate_context!())
        .expect("error while running Rich Presence Cropper");
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_trashed_file_can_be_restored() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("cropper restore test.png");
        std::fs::write(&file, b"image").unwrap();
        trash::delete(&file).unwrap();
        assert!(!file.exists());
        super::restore(&file).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"image");
        assert!(super::restore(&file).is_err());
    }
}
