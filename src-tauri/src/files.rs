use crate::Result;
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: u64 = 768 << 20;
const INITIAL_CAPACITY: u64 = 64 << 10;
static COUNTER: AtomicU64 = AtomicU64::new(0);

fn bounded(r: impl Read, size: u64) -> Result<Vec<u8>> {
    bounded_to(r, size, LIMIT)
}

fn bounded_to(r: impl Read, size: u64, limit: u64) -> Result<Vec<u8>> {
    if size > limit {
        return Err("回放解压后超过 768 MiB。".into());
    }
    // Member sizes come from untrusted archives: never preallocate them up front.
    let mut data = Vec::with_capacity(size.min(INITIAL_CAPACITY).min(limit) as usize);
    r.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("读取失败，请检查压缩包。{e}"))?;
    if data.len() as u64 > limit {
        return Err("解压后超过 768 MiB。".into());
    }
    Ok(data)
}

// ZIP members are only read in memory (never written out by member name), and
// unsafe archive paths are rejected outright.
fn safe_member_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with(['/', '\\'])
        && !name.contains(['\\', ':', '\0'])
        && !name.split('/').any(|part| part.is_empty() || part == "..")
}
// Count source bytes before bzip2 decompression. For ZIP this is the
// uncompressed member length (a DEM or a BZ2 stream), never the archive size.
struct Tracked<R, F> {
    reader: R,
    done: u64,
    progress: F,
}
impl<R: Read, F: FnMut(u64)> Read for Tracked<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let len = buf.len().min(1 << 20);
        let n = self.reader.read(&mut buf[..len])?;
        self.done += n as u64;
        (self.progress)(self.done);
        Ok(n)
    }
}

fn decode(reader: impl Read, size: u64, bz2: bool, mut report: impl FnMut(u8)) -> Result<Vec<u8>> {
    let reader = Tracked {
        reader,
        done: 0,
        progress: move |done: u64| report((done.min(size) * 100 / size.max(1)) as u8),
    };
    if bz2 {
        bounded(bzip2::read::BzDecoder::new(reader), size)
    } else {
        bounded(reader, size)
    }
}

pub fn input(path: &Path, progress: impl FnMut(u8)) -> Result<Vec<u8>> {
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let f = fs::File::open(path).map_err(|e| format!("无法打开文件。{e}"))?;
    let meta = f.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > LIMIT || meta.len() == 0 {
        return Err("请选择不超过 768 MiB 的非空回放文件。".into());
    }
    let data = match ext.as_str() {
        "dem" => decode(f, meta.len(), false, progress)?,
        "bz2" => decode(f, meta.len(), true, progress)?,
        "zip" => {
            let mut files = zip::ZipArchive::new(f).map_err(|_| "无法打开 ZIP，请解压后导入。")?;
            let names = files
                .file_names()
                .filter(|s| {
                    let n = s.to_ascii_lowercase();
                    safe_member_name(s)
                        && !n.starts_with("__macosx/")
                        && !n.split('/').next_back().unwrap_or("").starts_with("._")
                        && (n.ends_with(".dem") || n.ends_with(".dem.bz2"))
                })
                .map(String::from)
                .collect::<Vec<_>>();
            if names.len() != 1 {
                return Err("ZIP 需包含一场回放。请解压后选择单个 DEM 文件。".into());
            }
            let member = files
                .by_name(&names[0])
                .map_err(|_| "不支持该压缩格式或文件已加密。")?;
            let size = member.size();
            decode(
                member,
                size,
                names[0].to_lowercase().ends_with(".bz2"),
                progress,
            )?
        }
        _ => return Err("请选择 .dem、.zip 或 .bz2 文件。".into()),
    };
    if !data.starts_with(b"PBDEMS2\0") || data.len() < 17 {
        return Err("文件不是完整的 CS2 回放。".into());
    }
    Ok(data)
}
const APP_DATA_DIR: &str = "CS2 Replay Studio";
const PROFILE_MIGRATION_LIMIT: u64 = 16 << 20;

pub(crate) fn local_data_root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
}

fn normalized_dir(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect::<Vec<_>>()
        .join("|")
}

fn same_dir(a: &Path, b: &Path) -> bool {
    normalized_dir(a) == normalized_dir(b)
}

fn uninstall_exe_parent(raw: &str) -> Option<PathBuf> {
    let clean = raw.trim();
    if clean.is_empty() {
        return None;
    }
    let path_str = if let Some(rest) = clean.strip_prefix('"') {
        rest.split('"').next()?
    } else if let Some(idx) = clean.to_ascii_lowercase().find(".exe") {
        &clean[..idx + 4]
    } else {
        clean
    };
    PathBuf::from(path_str)
        .parent()
        .map(std::path::Path::to_path_buf)
}

#[cfg(windows)]
fn is_installed_dir(exe_dir: &Path) -> bool {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        let Ok(uninstall) = RegKey::predef(hive)
            .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall")
        else {
            continue;
        };
        for key_name in uninstall.enum_keys().filter_map(|k| k.ok()) {
            let Ok(k) = uninstall.open_subkey(key_name) else {
                continue;
            };
            let Ok(display) = k.get_value::<String, _>("DisplayName") else {
                continue;
            };
            if display != APP_DATA_DIR {
                continue;
            }
            if let Ok(loc) = k.get_value::<String, _>("InstallLocation") {
                let clean = loc.trim().trim_matches('"').trim();
                if !clean.is_empty() && same_dir(Path::new(clean), exe_dir) {
                    return true;
                }
            }
            if let Ok(uninst) = k.get_value::<String, _>("UninstallString") {
                if uninstall_exe_parent(&uninst)
                    .as_deref()
                    .is_some_and(|d| same_dir(d, exe_dir))
                {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(not(windows))]
fn is_installed_dir(_exe_dir: &Path) -> bool {
    false
}

/// One-time, non-destructive copy of portable `profiles` files when a newly
/// installed build moves configuration storage to the per-user data folder.
/// Never overwrites files already present in the target profile folder.
fn migrate_profiles_if_needed(exe_dir: &Path, target_profiles: &Path) -> std::io::Result<()> {
    let legacy = exe_dir.join("profiles");
    if target_profiles.join("studio.json").is_file() || !legacy.join("studio.json").is_file() {
        return Ok(());
    }
    fs::create_dir_all(target_profiles)?;
    let mut budget = PROFILE_MIGRATION_LIMIT;
    for entry in fs::read_dir(&legacy)?.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let len = entry.metadata().map(|m| m.len()).unwrap_or(u64::MAX);
        if len > budget {
            continue;
        }
        let dst = target_profiles.join(entry.file_name());
        if !dst.exists() {
            fs::copy(&src, &dst)?;
            budget -= len;
        }
    }
    Ok(())
}

pub fn folder(name: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_dir = exe.parent().ok_or("无法定位程序目录。")?;
    let installed = is_installed_dir(exe_dir);
    let dir = if installed {
        local_data_root()
            .map(|r| r.join(APP_DATA_DIR).join(name))
            .unwrap_or_else(|| exe_dir.join(name))
    } else {
        exe_dir.join(name)
    };
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建数据目录（{}）。{e}", dir.display()))?;
    if installed && name == "profiles" {
        migrate_profiles_if_needed(exe_dir, &dir)
            .map_err(|e| format!("迁移原配置到用户目录失败。{e}"))?;
    }
    Ok(dir)
}

/// Directory for downloaded installer updates (always outside the install
/// folder so an NSIS uninstall/upgrade never touches pending downloads).
pub(crate) fn updates_folder() -> Result<PathBuf> {
    let base = local_data_root().unwrap_or(std::env::temp_dir());
    let dir = base.join(APP_DATA_DIR).join("updates");
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建更新下载目录。{e}"))?;
    Ok(dir)
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}
fn fresh(path: &Path, data: &[u8], mut progress: impl FnMut(u8)) -> io::Result<()> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    let write = data.chunks(1 << 20).try_fold(0usize, |done, chunk| {
        file.write_all(chunk)?;
        let done = done + chunk.len();
        progress(if data.is_empty() {
            100
        } else {
            (done as u64 * 100 / data.len() as u64) as u8
        });
        Ok(done)
    });
    if let Err(e) = write.and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

fn candidate_base(dir: &Path, clean: &str) -> PathBuf {
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "{}_{}_{seq}_{}",
        if clean.is_empty() { "loadout" } else { clean },
        stamp(),
        std::process::id()
    ))
}

pub fn publish(
    name: &str,
    plan: &[u8],
    demo: Option<&[u8]>,
    mut progress: impl FnMut(u8),
) -> Result<String> {
    let dir = folder(if demo.is_some() {
        "replays"
    } else {
        "profiles"
    })?;
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || "_-".contains(*c))
        .take(36)
        .collect();
    // `create_new` guarantees no existing file is overwritten; retry on collisions.
    for _ in 0..32 {
        let base = candidate_base(&dir, &clean);
        let cfg = base.with_extension("json");
        match fresh(&cfg, plan, |_| {}) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("无法新建文件。{e}")),
        }
        let path = if let Some(b) = demo {
            let output = base.with_extension("dem");
            if let Err(e) = fresh(&output, b, &mut progress) {
                let _ = fs::remove_file(&cfg);
                if e.kind() == io::ErrorKind::AlreadyExists {
                    continue;
                }
                return Err(format!("写入失败。{e}"));
            }
            output
        } else {
            cfg
        };
        return Ok(path.to_string_lossy().replace('\\', "/"));
    }
    Err("无法分配唯一的导出文件名，请重试。".into())
}
fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Err("配置路径无效。".into());
    };
    for _ in 0..8 {
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = path.with_file_name(format!("{name}.{}.{seq}.tmp", std::process::id()));
        let mut file = match OpenOptions::new().create_new(true).write(true).open(&tmp) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("保存配置失败。{e}")),
        };
        let written = file.write_all(data).and_then(|_| file.sync_all());
        drop(file);
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp);
            return Err(format!("保存配置失败。{e}"));
        }
        if let Err(e) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("保存配置失败。{e}"));
        }
        return Ok(());
    }
    Err("保存配置失败，请重试。".into())
}
pub fn settings() -> Result<PathBuf> {
    Ok(folder("profiles")?.join("studio.json"))
}
/// Read a small JSON file (settings, imported plan) with a hard byte cap.
/// The cap is enforced while reading, so an oversized file is never loaded
/// into memory even if its metadata is stale or missing.
pub fn read_limited(path: &Path, limit: u64, too_large: &str) -> Result<Vec<u8>> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if meta.len() > limit {
        return Err(too_large.into());
    }
    let mut data = Vec::with_capacity(meta.len().min(limit) as usize);
    file.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err(too_large.into());
    }
    Ok(data)
}
pub fn save(data: &[u8]) -> Result<()> {
    if data.len() > 16 << 20 {
        return Err("配置库超过 16 MiB，请先导出并整理旧配置。".into());
    }
    let path = settings()?;
    atomic_write(&path, data)
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn bounded_streams_small_initial_capacity_and_enforces_limit() {
        assert_eq!(INITIAL_CAPACITY, 64 << 10);
        let small = vec![7u8; 128 * 1024];
        let out = bounded(&small[..], small.len() as u64).unwrap();
        assert_eq!(out, small);
        // Header size is rejected before any large allocation or read.
        assert!(bounded(&small[..], LIMIT + 1).is_err());
        // Under-reported member size still stops at LIMIT + 1 bytes.
        assert!(bounded_to(io::repeat(1), 10, 1024).is_err());
        assert!(bounded_to(&[1u8; 1024][..], 1024, 1024).is_ok());
    }

    #[test]
    fn zip_member_names_reject_slip_paths() {
        assert!(safe_member_name("folder/one.dem"));
        for bad in [
            "",
            "../one.dem",
            "folder/../one.dem",
            "/abs/one.dem",
            "C:/one.dem",
            "folder\\..\\one.dem",
            "a//b.dem",
        ] {
            assert!(!safe_member_name(bad), "{bad}");
        }
    }

    #[test]
    fn atomic_write_replaces_existing_and_leaves_no_temp_files() {
        let dir = std::env::temp_dir().join(format!(
            "replay-studio-save-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("studio.json");
        atomic_write(&target, b"first").unwrap();
        atomic_write(&target, b"second").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"second");
        let entries: Vec<_> = fs::read_dir(&dir).unwrap().collect();
        assert_eq!(entries.len(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn uninstall_parent_and_profile_migration_preserve_portable_data() {
        assert_eq!(
            uninstall_exe_parent(r#""C:\Apps\CS2 Replay Studio\Uninstall.exe" /S"#),
            Some(PathBuf::from(r"C:\Apps\CS2 Replay Studio"))
        );
        assert_eq!(
            uninstall_exe_parent(r"C:\Apps\CS2 Replay Studio\Uninstall.exe -quiet"),
            Some(PathBuf::from(r"C:\Apps\CS2 Replay Studio"))
        );

        let root = std::env::temp_dir().join(format!(
            "replay-studio-migrate-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let exe_dir = root.join("legacy-app");
        let legacy_profiles = exe_dir.join("profiles");
        let target = root.join("appdata-profiles");
        fs::create_dir_all(&legacy_profiles).unwrap();
        fs::write(legacy_profiles.join("studio.json"), b"legacy-config").unwrap();
        fs::write(legacy_profiles.join("extra.json"), b"extra").unwrap();

        migrate_profiles_if_needed(&exe_dir, &target).unwrap();
        assert_eq!(
            fs::read(target.join("studio.json")).unwrap(),
            b"legacy-config"
        );
        assert_eq!(fs::read(target.join("extra.json")).unwrap(), b"extra");
        assert_eq!(
            fs::read(legacy_profiles.join("studio.json")).unwrap(),
            b"legacy-config"
        );

        // Never overwrite a profile that already exists in the target location.
        fs::write(target.join("studio.json"), b"newer-target").unwrap();
        fs::write(legacy_profiles.join("studio.json"), b"older-source").unwrap();
        migrate_profiles_if_needed(&exe_dir, &target).unwrap();
        assert_eq!(
            fs::read(target.join("studio.json")).unwrap(),
            b"newer-target"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    #[ignore = "run against a temporary NSIS install directory via CS2_TEST_INSTALL_DIR"]
    fn installed_registry_detection() {
        let dir = std::env::var("CS2_TEST_INSTALL_DIR").expect("CS2_TEST_INSTALL_DIR");
        assert!(
            is_installed_dir(Path::new(&dir)),
            "installed NSIS path must be recognized via uninstall registry metadata"
        );
    }

    #[test]
    fn candidate_names_are_unique_even_in_same_tick() {
        let dir = Path::new("unused");
        let a = candidate_base(dir, "loadout");
        let b = candidate_base(dir, "loadout");
        assert_ne!(a, b);
    }
}
