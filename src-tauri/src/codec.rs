//! The child is an isolated Source 2 bitstream reader/writer. It has no file API.
//! Only one matching session at a time can be exported. The unmodified stream
//! lives in that child so it need not cross IPC again for each configuration.
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
};
const CODEC: &[u8] = include_bytes!("../binaries/source2.exe");
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub own: BTreeMap<u8, Vec<u16>>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Info {
    pub key: String,
    pub map: String,
    pub patch: i32,
    pub players: Vec<Player>,
}
#[derive(Deserialize)]
struct Reply {
    phase: Option<u16>,
    error: Option<String>,
    size: Option<u64>,
    info: Option<Info>,
}
pub struct Session {
    child: Child,
    input: ChildStdin,
    reader: BufReader<ChildStdout>,
    pub info: Info,
    pub file: String,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub fn unpack(dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let digest = Sha256::digest(CODEC);
    let path = dir.join(format!("source2-{digest:x}.exe"));
    let valid = || fs::read(&path).is_ok_and(|b| Sha256::digest(b) == digest);
    if !valid() {
        let tmp = dir.join(format!("codec-{}.part", std::process::id()));
        fs::write(&tmp, CODEC).map_err(|e| e.to_string())?;
        if let Err(err) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            if !valid() {
                return Err(format!("无法准备回放编解码器。{err}"));
            }
        }
        if !valid() {
            return Err("回放组件不完整，请重新安装。".into());
        }
    }
    Ok(path)
}
fn ioerr(e: std::io::Error) -> String {
    format!("回放组件通信中断，请重新载入文件。{e}")
}
fn read_reply(reader: &mut BufReader<ChildStdout>, progress: impl Fn(u16)) -> Result<Reply> {
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).map_err(ioerr)? == 0 {
            return Err("回放组件意外退出，原文件未修改。".into());
        }
        let r: Reply = serde_json::from_str(&line).map_err(|e| format!("回放组件响应无效。{e}"))?;
        if let Some(s) = r.error {
            return Err(s);
        }
        if let Some(n) = r.phase {
            progress(n);
            continue;
        }
        return Ok(r);
    }
}
impl Session {
    pub fn open(
        codec: &Path,
        bytes: Vec<u8>,
        file: String,
        progress: impl Fn(u16),
    ) -> Result<Self> {
        let mut child = Command::new(codec)
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("回放组件未能启动。{e}"))?;
        let mut input = child.stdin.take().unwrap();
        let mut reader = BufReader::new(child.stdout.take().unwrap());
        input
            .write_all(&(bytes.len() as u64).to_le_bytes())
            .map_err(ioerr)?;
        input.write_all(&bytes).map_err(ioerr)?;
        drop(bytes);
        let info = read_reply(&mut reader, progress)?
            .info
            .ok_or("回放没有可用的玩家信息。")?;
        Ok(Self {
            child,
            input,
            reader,
            info,
            file,
        })
    }
    pub fn render(
        &mut self,
        player: &str,
        changes: Vec<Value>,
        progress: impl Fn(u16),
    ) -> Result<Vec<u8>> {
        let cmd = json!({"Player":player,"Changes":changes});
        let mut line = serde_json::to_vec(&cmd).map_err(|e| e.to_string())?;
        line.push(b'\n');
        self.input.write_all(&line).map_err(ioerr)?;
        let size = read_reply(&mut self.reader, progress)?
            .size
            .ok_or("回放未生成。")?;
        if !(17..=(900 << 20)).contains(&size) {
            return Err("回放长度异常。".into());
        }
        let mut data = vec![0; size as usize];
        self.reader.read_exact(&mut data).map_err(ioerr)?;
        if !data.starts_with(b"PBDEMS2\0") {
            return Err("回放文件头无效。".into());
        }
        Ok(data)
    }
}
