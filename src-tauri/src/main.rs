#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod codec;
mod dirs;
mod files;
mod inventory;
mod plan;
#[cfg(test)]
mod tests;
mod update;

use codec::Session;
use serde_json::{json, Value};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex},
};
use tauri::{ipc::Channel, Manager, State};
type Result<T> = std::result::Result<T, String>;
type Backend = Arc<Mutex<Option<Session>>>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[tauri::command]
fn bootstrap(inventory: State<'_, Arc<inventory::Inventory>>) -> Result<Value> {
    let settings = files::settings()?;
    let state = if settings.is_file() {
        let raw = fs::read(&settings).map_err(text)?;
        if raw.len() > 16 << 20 {
            return Err("配置库异常，请检查 profiles/studio.json".into());
        }
        serde_json::from_slice(&raw)
            .map_err(|_| "无法读取 profiles/studio.json。请先备份损坏文件，再移出该目录。")?
    } else {
        Value::Null
    };
    let start = std::env::args().skip(1).find(|p| {
        matches!(
            p.to_lowercase().rsplit('.').next(),
            Some("dem" | "zip" | "bz2")
        )
    });
    Ok(json!({"state":state,"file":start,"icons":inventory.count()}))
}
#[tauri::command]
async fn save_settings(state: Value) -> Result<()> {
    if state.get("version") != Some(&json!(3)) || !state["draft"].is_object() {
        return Err("配置格式错误。".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        files::save(&serde_json::to_vec(&state).map_err(text)?)
    })
    .await
    .map_err(text)?
}
#[tauri::command]
fn share_plan(name: String, plan: plan::Plan) -> Result<String> {
    files::publish(
        &name,
        &serde_json::to_vec_pretty(&plan).map_err(text)?,
        None,
        |_| {},
    )
}
/// Serve the sticker catalog from the binary's embedded copy so production
/// builds do not ship a second 1.33 MB copy in `dist/assets`.
#[tauri::command]
fn sticker_catalog() -> String {
    include_str!("../../assets/stickers.json").to_owned()
}
fn open_target(target: &std::ffi::OsStr) -> Result<()> {
    #[cfg(target_os = "windows")]
    let program = "explorer.exe";
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(all(unix, not(target_os = "macos")))]
    let program = "xdg-open";
    Command::new(program).arg(target).spawn().map_err(text)?;
    Ok(())
}
#[tauri::command]
fn open_folder(configs: bool) -> Result<()> {
    let p = files::folder(if configs { "profiles" } else { "replays" })?;
    open_target(p.as_os_str())
}
#[tauri::command]
fn open_releases() -> Result<()> {
    open_target(std::ffi::OsStr::new(
        "https://github.com/btrencai/cs2-replay-studio/releases/latest",
    ))
}
// Strict percent decoding for gear URLs produced by convertFileSrc.
fn percent_decode(raw: &str) -> Option<String> {
    fn hex(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = hex(*bytes.get(i.checked_add(1)?)?)?;
            let lo = hex(*bytes.get(i.checked_add(2)?)?)?;
            let byte = (hi << 4) | lo;
            if byte.is_ascii_control() {
                return None;
            }
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}
// Gear icon keys are single-token in-memory texture keys (never file paths), so
// rejecting separators, dots, colons and whitespace rules out traversal and drive paths.
fn valid_gear_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 128
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn gear_key_from_uri_path(path: &str) -> Option<String> {
    let raw = path.strip_prefix('/')?;
    let decoded = percent_decode(raw)?;
    if valid_gear_key(&decoded) {
        Some(decoded)
    } else {
        None
    }
}
#[tauri::command]
async fn load_plan() -> Result<Option<Value>> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("JSON 配置", &["json"])
            .pick_file()
        else {
            return Ok(None);
        };
        if fs::metadata(&path).map_err(text)?.len() > 2 << 20 {
            return Err("单个方案不能超过 2 MiB。".into());
        }
        Ok(Some(
            serde_json::from_slice(&fs::read(path).map_err(text)?)
                .map_err(|_| "请导入本工具生成的 JSON 方案。")?,
        ))
    })
    .await
    .map_err(text)?
}
fn reporter(channel: Channel<Value>) -> impl FnMut(&str, u8) {
    let mut last = None;
    move |label, percent| {
        if last.is_none_or(|n| percent > n) {
            let _ = channel.send(json!({"label":label, "progress":percent}));
            last = Some(percent);
        }
    }
}

#[tauri::command]
async fn import_match(
    progress: Channel<Value>,
    match_state: State<'_, Backend>,
    path: Option<String>,
    initial_dir: Option<String>,
) -> Result<Option<Value>> {
    let backend = match_state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let p = match path {
            Some(p) => PathBuf::from(p),
            None => {
                let mut dialog =
                    rfd::FileDialog::new().add_filter("CS2 回放", &["dem", "zip", "bz2"]);
                if let Some(dir) = initial_dir.as_deref().map(PathBuf::from).filter(|d| d.is_dir()) {
                    dialog = dialog.set_directory(dir);
                }
                match dialog.pick_file() {
                    Some(p) => p,
                    None => return Ok(None),
                }
            }
        };
        let filename = p
            .file_name()
            .ok_or("请选择回放文件。")?
            .to_string_lossy()
            .into_owned();
        let mut guard = backend.try_lock().map_err(|_| "回放处理中，请稍候。")?;
        let mut report = reporter(progress);
        report("读取回放文件", 0);
        let input = files::input(&p, |n| report("读取与解压回放", n / 5))?;
        let session = Session::open(input, filename, |p| {
            report(p.label, 21 + (u16::from(p.percent) * 78 / 100) as u8);
        })?;
        let response =
            json!({"file":session.file,"path":p.to_string_lossy().into_owned(),"info":session.info});
        *guard = Some(session);
        report("载入完成", 100);
        Ok(Some(response))
    })
    .await
    .map_err(text)?
}
#[tauri::command]
async fn export_match(
    progress: Channel<Value>,
    match_state: State<'_, Backend>,
    key: String,
    player: String,
    plan: plan::Plan,
) -> Result<Value> {
    let backend = match_state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = backend.try_lock().map_err(|_| "当前正在处理另一项任务。")?;
        let session = guard.as_mut().ok_or("请先导入回放。")?;
        if key != session.info.key {
            return Err("回放已变更，请重新选择玩家。".into());
        }
        let p = session
            .info
            .players
            .iter()
            .find(|p| p.id == player)
            .ok_or("找不到所选玩家。")?;
        let name = p.name.clone();
        let changes = plan.prepare(p)?;
        let count = changes.len();
        let mut report = reporter(progress);
        let demo = session.render(&player, changes, |p| {
            report(p.label, 1 + (u16::from(p.percent) * 92 / 100) as u8);
        })?;
        let filename = files::publish(
            &name,
            &serde_json::to_vec_pretty(&plan).map_err(text)?,
            Some(&demo),
            |n| report("保存回放与配置", 93 + (u16::from(n) * 6 / 100) as u8),
        )?;
        report("导出完成", 100);
        Ok(json!({"file":filename,"count":count}))
    })
    .await
    .map_err(text)?
}
fn main() {
    let images = Arc::new(inventory::Inventory::discover());
    let protocol = Arc::clone(&images);
    tauri::Builder::default()
        .manage(Arc::new(Mutex::new(None::<Session>)))
        .manage(images)
        .register_asynchronous_uri_scheme_protocol("gear", move |_ctx, req, reply| {
            let textures = Arc::clone(&protocol);
            // Plain <img> loads do not need CORS headers; omit Access-Control-Allow-Origin
            // so arbitrary web origins cannot read local game icons via gear.localhost.
            let key = if req.method() == tauri::http::Method::GET {
                gear_key_from_uri_path(req.uri().path())
            } else {
                None
            };
            tauri::async_runtime::spawn_blocking(move || {
                let png = key.and_then(|key| textures.icon(&key));
                let mut builder = tauri::http::Response::builder().status(match &png {
                    Some(_) => 200,
                    None => 404,
                });
                if png.is_some() {
                    builder = builder
                        .header("Content-Type", "image/png")
                        .header("Cache-Control", "private, max-age=86400");
                } else {
                    builder = builder.header("Cache-Control", "no-store");
                }
                reply.respond(builder.body(png.unwrap_or_default()).unwrap())
            });
        })
        .setup(|app| {
            let win = app.get_webview_window("main").unwrap();
            if let Ok(Some(m)) = win.current_monitor() {
                let size = m.work_area().size.to_logical::<f64>(m.scale_factor());
                let _ = win.set_size(tauri::LogicalSize::new(
                    (size.width - 48.).clamp(960., 1180.),
                    (size.height - 68.).clamp(640., 780.),
                ));
                let _ = win.center();
            }
            // The window starts hidden so the initial size/position adjustment is not
            // visible; show it once it is centred and ready.
            let _ = win.show();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            save_settings,
            share_plan,
            load_plan,
            open_folder,
            open_releases,
            dirs::demo_dir_status,
            dirs::open_demo_dir,
            dirs::pick_demo_dir,
            dirs::pick_demo_in_dir,
            dirs::list_recent_demos,
            dirs::existing_file_paths,
            update::check_app_update,
            update::install_app_update,
            sticker_catalog,
            import_match,
            export_match
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 CS2 Replay Studio");
}
