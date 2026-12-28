use crate::Result;
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
const LIMIT: u64 = 768 << 20;
fn bounded(r: impl Read, size: u64) -> Result<Vec<u8>> {
    if size > LIMIT {
        return Err("回放解压后超过 768 MiB。".into());
    }
    let mut data = Vec::with_capacity(size as usize);
    r.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("读取失败，请检查压缩包。{e}"))?;
    if data.len() as u64 > LIMIT {
        return Err("解压后超过 768 MiB。".into());
    }
    Ok(data)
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
                    !n.starts_with("__macosx/")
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
fn fresh(path: &Path, data: &[u8], mut progress: impl FnMut(u8)) -> Result<()> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("无法新建文件。{e}"))?;
    let write = data.chunks(1 << 20).try_fold(0usize, |done, chunk| {
        file.write_all(chunk)?;
        let done = done + chunk.len();
        progress((done as u64 * 100 / data.len() as u64) as u8);
        Ok(done)
    });
    if let Err(e) = write.and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("写入失败。{e}"));
    }
    Ok(())
}
pub fn publish(
    name: &str,
    plan: &[u8],
    demo: Option<&[u8]>,
    progress: impl FnMut(u8),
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
    let base = dir.join(format!(
        "{}_{}",
        if clean.is_empty() { "loadout" } else { &clean },
        stamp()
    ));
    let cfg = base.with_extension("json");
    fresh(&cfg, plan, |_| {})?;
    let path = if let Some(b) = demo {
        let output = base.with_extension("dem");
        if let Err(e) = fresh(&output, b, progress) {
            let _ = fs::remove_file(cfg);
            return Err(e);
        }
        output
    } else {
        cfg
    };
    Ok(path.to_string_lossy().replace('\\', "/"))
}
pub fn settings() -> Result<PathBuf> {
    Ok(folder("profiles")?.join("studio.json"))
}
pub fn save(data: &[u8]) -> Result<()> {
    if data.len() > 16 << 20 {
        return Err("配置库超过 16 MiB，请先导出并整理旧配置。".into());
    }
    let path = settings()?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, data)
        .and_then(|_| fs::rename(&tmp, &path))
        .map_err(|e| format!("保存配置失败。{e}"))
}
