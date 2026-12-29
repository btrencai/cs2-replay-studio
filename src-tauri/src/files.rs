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
pub fn folder(name: &str) -> Result<PathBuf> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("无法定位程序目录。")?.join(name);
    fs::create_dir_all(&dir).map_err(|e| format!("请将本工具放在可写入的文件夹。{e}"))?;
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
    fn candidate_names_are_unique_even_in_same_tick() {
        let dir = Path::new("unused");
        let a = candidate_base(dir, "loadout");
        let b = candidate_base(dir, "loadout");
        assert_ne!(a, b);
    }
}
