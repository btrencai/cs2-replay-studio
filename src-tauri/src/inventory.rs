//! Inventory icons are read from the local installation, never written into it.
use serde::Deserialize;
use std::{
    collections::HashMap,
    env,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
#[derive(Deserialize)]
struct Gun {
    skins: Vec<Finish>,
}
#[derive(Deserialize)]
struct Finish {
    asset: String,
}
#[derive(Clone, Copy)]
struct Texture {
    archive: u16,
    offset: u32,
    len: u32,
}
#[derive(Default)]
pub struct Inventory {
    directory: PathBuf,
    textures: HashMap<String, Texture>,
}

fn u32at(data: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize)
}
fn u16at(data: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn string<'a>(data: &'a [u8], cursor: &mut usize) -> Option<&'a str> {
    let start = *cursor;
    let end = start + data.get(start..)?.iter().position(|&x| x == 0)?;
    *cursor = end + 1;
    std::str::from_utf8(data.get(start..end)?).ok()
}
fn candidates() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Ok(app) = env::var("CS2_GAME_DIR") {
        roots.push(PathBuf::from(app))
    }
    let mut steam =
        vec![PathBuf::from(env::var("ProgramFiles(x86)").unwrap_or_default()).join("Steam")];
    for d in 'C'..='Z' {
        for sub in ["SteamLibrary", "Steam", "Games\\Steam"] {
            steam.push(format!("{d}:\\{sub}").into())
        }
    }
    if let Ok(s) = fs::read_to_string(steam[0].join("steamapps/libraryfolders.vdf")) {
        for line in s.lines().filter(|l| l.trim().starts_with("\"path\"")) {
            if let Some(path) = line.split('"').nth(3) {
                let p = PathBuf::from(path.replace("\\\\", "\\"));
                if p.is_absolute() && !path.starts_with('\\') {
                    steam.push(p)
                }
            }
        }
    }
    roots.extend(
        steam
            .into_iter()
            .map(|d| d.join("steamapps/common/Counter-Strike Global Offensive/game/csgo")),
    );
    roots
}
impl Inventory {
    pub fn discover() -> Self {
        let guns: Vec<Gun> =
            serde_json::from_str(include_str!("../../assets/catalog.json")).unwrap();
        let rows: Vec<(u32, &str, &str, &str)> =
            serde_json::from_str(include_str!("../../assets/stickers.json")).unwrap();
        let mut keys: HashMap<String, String> = HashMap::new();
        for s in guns.into_iter().flat_map(|g| g.skins) {
            keys.insert(format!("default_generated/{}", s.asset), s.asset);
        }
        for (id, _, _, name) in rows {
            keys.insert(format!("stickers/{name}_png"), format!("s{id}"));
        }
        for d in candidates() {
            let Ok(index) = fs::read(d.join("pak01_dir.vpk")) else {
                continue;
            };
            if let Some(v) = Self::parse(index, d, &keys) {
                if !v.textures.is_empty() {
                    return v;
                }
            }
        }
        Self::default()
    }
    pub fn count(&self) -> usize {
        self.textures.len()
    }
    fn parse(bytes: Vec<u8>, directory: PathBuf, keys: &HashMap<String, String>) -> Option<Self> {
        if u32at(&bytes, 0)? != 0x55aa1234 || u32at(&bytes, 4)? != 2 {
            return None;
        }
        let mut pos = 28;
        let mut textures = HashMap::new();
        loop {
            let ext = string(&bytes, &mut pos)?;
            if ext.is_empty() {
                break;
            }
            loop {
                let folder = string(&bytes, &mut pos)?;
                if folder.is_empty() {
                    break;
                }
                let sub = folder.strip_prefix("panorama/images/econ/");
                loop {
                    let name = string(&bytes, &mut pos)?;
                    if name.is_empty() {
                        break;
                    }
                    let pre = u16at(&bytes, pos + 4)?;
                    if let (Some(dir), "vtex_c", 0) = (sub, ext, pre) {
                        if let Some(key) = keys.get(&format!("{dir}/{name}")) {
                            let tex = Texture {
                                archive: u16at(&bytes, pos + 6)? as u16,
                                offset: u32at(&bytes, pos + 8)? as u32,
                                len: u32at(&bytes, pos + 12)? as u32,
                            };
                            textures.insert(key.clone(), tex);
                        }
                    }
                    pos += 18 + pre;
                }
            }
        }
        Some(Self {
            directory,
            textures,
        })
    }
    pub fn icon(&self, name: &str) -> Option<Vec<u8>> {
        let t = self.textures.get(name)?;
        if !(48..=4 << 20).contains(&t.len) {
            return None;
        }
        let mut f = File::open(self.directory.join(format!("pak01_{:03}.vpk", t.archive))).ok()?;
        f.seek(SeekFrom::Start(t.offset as u64)).ok()?;
        let mut b = vec![0; t.len as usize];
        f.read_exact(&mut b).ok()?;
        decode(&b)
    }
}
fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut data = None;
    for i in 0..u32at(bytes, 12)?.min(1024) {
        let j = 8 + u32at(bytes, 8)? + i * 12;
        if bytes.get(j..j + 4)? == b"DATA" {
            let off = j + 4 + u32at(bytes, j + 4)?;
            data = bytes.get(off..off + u32at(bytes, j + 8)?);
            break;
        }
    }
    let d = data?;
    let embedded = bytes.get(u32at(bytes, 0)?..)?;
    if embedded.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some(embedded.to_vec());
    }
    let format = *d.get(26)?;
    if !matches!(format, 4 | 28) {
        return None;
    }
    let (w, h) = (u16at(d, 20)?, u16at(d, 22)?);
    if w * h == 0 || w * h > 1024 * 1024 {
        return None;
    }
    let size = w * h * 4;
    let mut compressed = size;
    for j in 0..u32at(d, 36)?.min(128) {
        let start = 32 + u32at(d, 32)? + j * 12;
        if u32at(d, start)? == 4 {
            let info = d.get(start + 4 + u32at(d, start + 4)?..)?;
            if u32at(info, 0)? > 1 {
                return None;
            }
            compressed = u32at(info, 4 + u32at(info, 4)?)?
        }
    }
    let start = bytes.len().checked_sub(compressed)?;
    if start < u32at(bytes, 0)? {
        return None;
    }
    let mut raw = if size == compressed {
        bytes[start..].to_vec()
    } else {
        lz4_flex::block::decompress(&bytes[start..], size).ok()?
    };
    if raw.len() != size {
        return None;
    }
    if format == 28 {
        for px in raw.chunks_exact_mut(4) {
            px.swap(0, 2)
        }
    }
    let mut buf = vec![];
    let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header().ok()?.write_image_data(&raw).ok()?;
    Some(buf)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_inventory() {
        let db = Inventory::discover();
        if db.count() == 0 {
            return;
        }
        let ids = [
            "s4963",
            "s5341",
            "s76",
            "weapon_ak47_cu_ak_neon_rider_light_png",
        ];
        println!("{} thumbnails", db.count());
        for key in ids {
            println!("{} {:?}", key, db.icon(key).map(|v| v.len()));
        }
        assert!(db.icon("s4963").is_some() && db.icon("s5341").is_some());
    }
}
