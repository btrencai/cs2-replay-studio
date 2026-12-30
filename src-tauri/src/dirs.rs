use crate::{inventory, open_target, Result};
use serde_json::{json, Value};
use std::path::PathBuf;

fn trimmed_custom(custom: Option<String>) -> Option<PathBuf> {
    custom
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn candidate_dirs_from(
    kind: &str,
    appdata: Option<PathBuf>,
    csgo_dirs: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    match kind {
        // Perfect World Arena (Wmpvp) default demo download directory.
        "perfect" => Ok(appdata
            .map(|a| vec![a.join("Wmpvp").join("demo")])
            .unwrap_or_default()),
        // 5EPlay demo folders commonly live under APPDATA, but the 5E client
        // also lets players pick a custom download path (handled via custom_dir).
        "5e" => Ok(appdata
            .map(|a| {
                vec![
                    a.join("5E对战平台").join("demo"),
                    a.join("5EPlay").join("demo"),
                ]
            })
            .unwrap_or_default()),
        "cs2" => Ok(csgo_dirs.iter().map(|d| d.join("replays")).collect()),
        _ => Err("不支持的平台目录类型。".into()),
    }
}

fn platform_candidates(kind: &str) -> Result<Vec<PathBuf>> {
    let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
    let csgo_dirs = inventory::cs2_game_dirs();
    let mut out = Vec::new();
    for p in candidate_dirs_from(kind, appdata, &csgo_dirs)? {
        if !out.iter().any(|existing: &PathBuf| existing == &p) {
            out.push(p);
        }
    }
    Ok(out)
}

fn first_existing_dir(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_dir()).cloned()
}

/// Resolve the directory shown/opened for a platform. Custom user-picked paths
/// take precedence even when temporarily unavailable, so the UI can show it.
fn resolve_dir(kind: &str, custom: Option<String>) -> Result<(Option<PathBuf>, bool)> {
    if let Some(custom_path) = trimmed_custom(custom) {
        return Ok((Some(custom_path), true));
    }
    let candidates = platform_candidates(kind)?;
    if let Some(existing) = first_existing_dir(&candidates) {
        Ok((Some(existing), false))
    } else {
        Ok((candidates.into_iter().next(), false))
    }
}

#[tauri::command]
pub(crate) fn demo_dir_status(kind: String, custom_dir: Option<String>) -> Result<Value> {
    let (path, is_custom) = resolve_dir(&kind, custom_dir)?;
    let exists = path.as_ref().is_some_and(|p| p.is_dir());
    Ok(json!({
        "path": path.as_ref().map(|p| p.to_string_lossy().into_owned()),
        "exists": exists,
        "custom": is_custom,
    }))
}

#[tauri::command]
pub(crate) fn open_demo_dir(kind: String, custom_dir: Option<String>) -> Result<bool> {
    let (path, _) = resolve_dir(&kind, custom_dir)?;
    match path.filter(|p| p.is_dir()) {
        Some(dir) => {
            open_target(dir.as_os_str())?;
            Ok(true)
        }
        None => Ok(false),
    }
}

#[tauri::command]
pub(crate) async fn pick_demo_dir(initial: Option<String>) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let initial = trimmed_custom(initial).filter(|p| p.is_dir());
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = initial {
            dialog = dialog.set_directory(dir);
        }
        Ok(dialog
            .pick_folder()
            .map(|p| p.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn pick_demo_in_dir(dir: Option<String>) -> Result<Option<String>> {
    tauri::async_runtime::spawn_blocking(move || {
        let initial = trimmed_custom(dir).filter(|p| p.is_dir());
        let mut dialog = rfd::FileDialog::new().add_filter("CS2 回放", &["dem", "zip", "bz2"]);
        if let Some(path) = initial {
            dialog = dialog.set_directory(path);
        }
        Ok(dialog
            .pick_file()
            .map(|p: PathBuf| p.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn candidate_dirs_cover_platform_defaults() {
        let appdata = PathBuf::from(r"C:\Users\test\AppData\Roaming");
        let csgo = vec![
            PathBuf::from(r"D:\Steam\csgo"),
            PathBuf::from(r"E:\SteamLibrary\csgo"),
        ];
        assert_eq!(
            candidate_dirs_from("perfect", Some(appdata.clone()), &csgo).unwrap(),
            vec![PathBuf::from(r"C:\Users\test\AppData\Roaming\Wmpvp\demo")]
        );
        assert_eq!(
            candidate_dirs_from("5e", Some(appdata), &csgo).unwrap(),
            vec![
                PathBuf::from(r"C:\Users\test\AppData\Roaming\5E对战平台\demo"),
                PathBuf::from(r"C:\Users\test\AppData\Roaming\5EPlay\demo"),
            ]
        );
        assert_eq!(
            candidate_dirs_from("cs2", None, &csgo).unwrap(),
            vec![
                PathBuf::from(r"D:\Steam\csgo\replays"),
                PathBuf::from(r"E:\SteamLibrary\csgo\replays"),
            ]
        );
    }

    #[test]
    fn candidate_dirs_reject_unknown_kind() {
        assert!(candidate_dirs_from("unknown", None, &[]).is_err());
    }

    #[test]
    fn first_existing_dir_skips_missing_and_files() {
        let base = std::env::temp_dir().join(format!("cs2rs-dirs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let file_path = base.join("not-a-dir.dem");
        fs::write(&file_path, b"x").unwrap();
        let existing = base.join("replays");
        fs::create_dir_all(&existing).unwrap();

        let candidates = vec![base.join("missing"), file_path, existing.clone()];
        assert_eq!(first_existing_dir(&candidates), Some(existing));

        let all_missing = vec![base.join("nope-1"), base.join("nope-2")];
        assert_eq!(first_existing_dir(&all_missing), None);
        fs::remove_dir_all(&base).unwrap();
    }
}
