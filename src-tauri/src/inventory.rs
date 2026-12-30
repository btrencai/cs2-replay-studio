//! Inventory icons are read from the local installation, never written into it.
use serde::Deserialize;
use std::{
    collections::{HashMap, VecDeque},
    env,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
};
const MAX_CACHED_ICONS: usize = 384;
const MAX_CACHE_BYTES: usize = 32 << 20;
const MAX_OPEN_VPKS: usize = 16;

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
struct IconCache {
    entries: HashMap<String, Vec<u8>>,
    order: VecDeque<String>,
    bytes: usize,
    files: HashMap<u16, File>,
    file_order: VecDeque<u16>,
}
impl IconCache {
    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.push_back(key.to_string());
    }
    fn get(&mut self, key: &str) -> Option<Vec<u8>> {
        let hit = self.entries.get(key).cloned()?;
        self.touch(key);
        Some(hit)
    }
    fn insert(&mut self, key: &str, png: Vec<u8>) {
        self.insert_bounded(key, png, MAX_CACHED_ICONS, MAX_CACHE_BYTES);
    }
    fn insert_bounded(&mut self, key: &str, png: Vec<u8>, max_items: usize, max_bytes: usize) {
        if png.len() > max_bytes || max_items == 0 {
            return;
        }
        let len = png.len();
        if let Some(old) = self.entries.insert(key.to_string(), png) {
            self.bytes -= old.len();
        }
        self.bytes += len;
        self.touch(key);
        while self.entries.len() > max_items || self.bytes > max_bytes {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(evicted) = self.entries.remove(&oldest) {
                self.bytes -= evicted.len();
            }
        }
    }
    fn vpk(&mut self, directory: &Path, archive: u16) -> Option<&mut File> {
        if !self.files.contains_key(&archive) {
            let file = File::open(directory.join(format!("pak01_{archive:03}.vpk"))).ok()?;
            if self.files.len() >= MAX_OPEN_VPKS {
                if let Some(oldest) = self.file_order.pop_front() {
                    self.files.remove(&oldest);
                }
            }
            self.files.insert(archive, file);
            self.file_order.push_back(archive);
        } else if let Some(pos) = self.file_order.iter().position(|a| *a == archive) {
            self.file_order.remove(pos);
            self.file_order.push_back(archive);
        }
        self.files.get_mut(&archive)
    }
    fn drop_file(&mut self, archive: u16) {
        self.files.remove(&archive);
        if let Some(pos) = self.file_order.iter().position(|a| *a == archive) {
            self.file_order.remove(pos);
        }
    }
}

#[derive(Default)]
pub struct Inventory {
    directory: PathBuf,
    textures: HashMap<String, Texture>,
    cache: Mutex<IconCache>,
}

fn u32at(data: &[u8], at: usize) -> Option<usize> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(data.get(at..end)?.try_into().ok()?) as usize)
}
fn u16at(data: &[u8], at: usize) -> Option<usize> {
    let end = at.checked_add(2)?;
    Some(u16::from_le_bytes(data.get(at..end)?.try_into().ok()?) as usize)
}
fn string<'a>(data: &'a [u8], cursor: &mut usize) -> Option<&'a str> {
    let start = *cursor;
    let end = start.checked_add(data.get(start..)?.iter().position(|&x| x == 0)?)?;
    *cursor = end.checked_add(1)?;
    std::str::from_utf8(data.get(start..end)?).ok()
}

fn path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    let trimmed = s.trim_end_matches('\\');
    if cfg!(windows) {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_string()
    }
}
fn push_unique(list: &mut Vec<PathBuf>, path: PathBuf) {
    let key = path_key(&path);
    if !key.is_empty() && !list.iter().any(|p| path_key(p) == key) {
        list.push(path);
    }
}

#[cfg(windows)]
fn registry_steam_path() -> Option<PathBuf> {
    use winreg::enums::HKEY_CURRENT_USER;
    let key = winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Valve\Steam")
        .ok()?;
    let value: String = key.get_value("SteamPath").ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}
#[cfg(not(windows))]
fn registry_steam_path() -> Option<PathBuf> {
    None
}

pub(crate) fn cs2_game_dirs() -> Vec<PathBuf> {
    let mut roots = vec![];
    if let Ok(app) = env::var("CS2_GAME_DIR") {
        push_unique(&mut roots, PathBuf::from(app));
    }
    let mut steam = vec![];
    if let Ok(pf) = env::var("ProgramFiles(x86)") {
        if !pf.trim().is_empty() {
            push_unique(&mut steam, PathBuf::from(pf).join("Steam"));
        }
    }
    if let Some(custom) = registry_steam_path() {
        push_unique(&mut steam, custom);
    }
    for d in 'C'..='Z' {
        for sub in ["SteamLibrary", "Steam", "Games\\Steam"] {
            push_unique(&mut steam, PathBuf::from(format!("{d}:\\{sub}")));
        }
    }
    // Read libraryfolders.vdf from every candidate Steam root (Program Files and
    // the registry SteamPath may point at different installations).
    let steam_roots = steam.clone();
    for root in steam_roots {
        if let Ok(s) = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")) {
            for line in s.lines().filter(|l| l.trim().starts_with("\"path\"")) {
                if let Some(path) = line.split('"').nth(3) {
                    let p = PathBuf::from(path.replace("\\\\", "\\"));
                    if p.is_absolute() && !path.starts_with('\\') {
                        push_unique(&mut steam, p);
                    }
                }
            }
        }
    }
    for d in steam {
        push_unique(
            &mut roots,
            d.join("steamapps/common/Counter-Strike Global Offensive/game/csgo"),
        );
    }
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
        for d in cs2_game_dirs() {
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
                    let pre = u16at(&bytes, pos.checked_add(4)?)?;
                    if let (Some(dir), "vtex_c", 0) = (sub, ext, pre) {
                        if let Some(key) = keys.get(&format!("{dir}/{name}")) {
                            let tex = Texture {
                                archive: u16at(&bytes, pos.checked_add(6)?)? as u16,
                                offset: u32at(&bytes, pos.checked_add(8)?)? as u32,
                                len: u32at(&bytes, pos.checked_add(12)?)? as u32,
                            };
                            textures.insert(key.clone(), tex);
                        }
                    }
                    pos = pos.checked_add(18)?.checked_add(pre)?;
                }
            }
        }
        Some(Self {
            directory,
            textures,
            cache: Mutex::new(IconCache::default()),
        })
    }
    pub fn icon(&self, name: &str) -> Option<Vec<u8>> {
        let t = *self.textures.get(name)?;
        if !(48..=4 << 20).contains(&t.len) {
            return None;
        }
        // Short critical section 1: check cache and read raw VTEX bytes from
        // shared VPK handles. LZ4 decode + PNG encoding run OUTSIDE the mutex.
        let raw = {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(png) = cache.get(name) {
                return Some(png);
            }
            let mut b = vec![0; t.len as usize];
            {
                let f = cache.vpk(&self.directory, t.archive)?;
                let read_result = f
                    .seek(SeekFrom::Start(t.offset as u64))
                    .and_then(|_| f.read_exact(&mut b));
                if read_result.is_err() {
                    cache.drop_file(t.archive);
                    return None;
                }
            }
            b
        };
        let png = decode(&raw)?;
        // Short critical section 2: if another thread decoded the same icon
        // meanwhile, reuse its entry; otherwise insert ours.
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = cache.get(name) {
            return Some(existing);
        }
        cache.insert(name, png.clone());
        Some(png)
    }
}
fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut data = None;
    let table = 8usize.checked_add(u32at(bytes, 8)?)?;
    for i in 0..u32at(bytes, 12)?.min(1024) {
        let j = table.checked_add(i.checked_mul(12)?)?;
        if bytes.get(j..j.checked_add(4)?)? == b"DATA" {
            let rel = j.checked_add(4)?;
            let len_at = j.checked_add(8)?;
            let off = rel.checked_add(u32at(bytes, rel)?)?;
            let end = off.checked_add(u32at(bytes, len_at)?)?;
            data = bytes.get(off..end);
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
    let pixels = w.checked_mul(h)?;
    if pixels == 0 || pixels > 1024 * 1024 {
        return None;
    }
    let size = pixels.checked_mul(4)?;
    let mut compressed = size;
    let info_table = 32usize.checked_add(u32at(d, 32)?)?;
    for j in 0..u32at(d, 36)?.min(128) {
        let start = info_table.checked_add(j.checked_mul(12)?)?;
        if u32at(d, start)? == 4 {
            let info_rel = start.checked_add(4)?;
            let info_start = info_rel.checked_add(u32at(d, info_rel)?)?;
            let info = d.get(info_start..)?;
            if u32at(info, 0)? > 1 {
                return None;
            }
            let info_off = 4usize.checked_add(u32at(info, 4)?)?;
            compressed = u32at(info, info_off)?;
        }
    }
    let start = bytes.len().checked_sub(compressed)?;
    if start < u32at(bytes, 0)? {
        return None;
    }
    let tail = bytes.get(start..)?;
    let mut raw = if size == compressed {
        tail.to_vec()
    } else {
        lz4_flex::block::decompress(tail, size).ok()?
    };
    if raw.len() != size {
        return None;
    }
    if format == 28 {
        for px in raw.as_chunks_mut::<4>().0 {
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

    fn vpk_fixture() -> (Vec<u8>, HashMap<String, String>) {
        let mut b = Vec::new();
        b.extend_from_slice(&0x55aa1234u32.to_le_bytes());
        b.extend_from_slice(&2u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 20]); // 28-byte VPK v2 header
        b.extend_from_slice(b"vtex_c\0");
        b.extend_from_slice(b"panorama/images/econ/testdir\0");
        b.extend_from_slice(b"skin_png\0");
        b.extend_from_slice(&0u32.to_le_bytes()); // crc
        b.extend_from_slice(&0u16.to_le_bytes()); // preload bytes
        b.extend_from_slice(&3u16.to_le_bytes()); // archive index
        b.extend_from_slice(&100u32.to_le_bytes()); // offset
        b.extend_from_slice(&256u32.to_le_bytes()); // length
        b.extend_from_slice(&0xffffu16.to_le_bytes()); // terminator
        b.extend_from_slice(b"\0\0\0"); // end of names, folders, extensions
        let mut keys = HashMap::new();
        keys.insert("testdir/skin_png".to_string(), "k1".to_string());
        (b, keys)
    }

    fn png_fixture() -> Vec<u8> {
        let png = b"\x89PNG\r\n\x1a\nfixture-bytes";
        let mut b = vec![0u8; 64];
        b[0..4].copy_from_slice(&64u32.to_le_bytes()); // embedded data offset
        b[8..12].copy_from_slice(&16u32.to_le_bytes()); // block table at 8+16 = 24
        b[12..16].copy_from_slice(&1u32.to_le_bytes()); // one block entry
        b[24..28].copy_from_slice(b"DATA");
        b[28..32].copy_from_slice(&36u32.to_le_bytes()); // payload at (24+4)+36 = 64
        b[32..36].copy_from_slice(&(png.len() as u32).to_le_bytes());
        b.extend_from_slice(png);
        b
    }

    #[test]
    fn minimal_vpk_header_and_truncations() {
        let (fixture, keys) = vpk_fixture();
        let dir = PathBuf::from("unused-dir");
        let parsed = Inventory::parse(fixture.clone(), dir.clone(), &keys).unwrap();
        assert_eq!(parsed.textures.len(), 1);
        assert_eq!(parsed.textures["k1"].archive, 3);
        assert_eq!(parsed.textures["k1"].offset, 100);
        assert_eq!(parsed.textures["k1"].len, 256);
        for n in 0..fixture.len() {
            assert!(
                Inventory::parse(fixture[..n].to_vec(), dir.clone(), &keys).is_none(),
                "prefix {n} unexpectedly parsed"
            );
        }
        // Corrupt preload count so entry stride jumps out of bounds.
        let mut corrupt = fixture.clone();
        let pre_at = corrupt.len() - 17;
        corrupt[pre_at..pre_at + 2].copy_from_slice(&0xffffu16.to_le_bytes());
        assert!(Inventory::parse(corrupt, dir, &keys).is_none());
    }

    #[test]
    fn checked_integer_helpers_reject_extreme_positions() {
        assert!(u32at(&[0u8; 4], usize::MAX).is_none());
        assert!(u32at(&[0u8; 4], usize::MAX - 2).is_none());
        assert!(u16at(&[0u8; 2], usize::MAX).is_none());
        let mut cursor = usize::MAX;
        assert!(string(b"abc\0", &mut cursor).is_none());
        cursor = 0;
        assert_eq!(string(b"abc\0", &mut cursor), Some("abc"));
        assert_eq!(cursor, 4);
    }

    #[test]
    fn vtex_decode_truncations_and_extreme_offsets() {
        let fixture = png_fixture();
        assert_eq!(decode(&fixture).unwrap(), fixture[64..].to_vec());
        for n in 0..fixture.len() {
            let _ = decode(&fixture[..n]);
        }
        for at in [0usize, 8, 28, 32] {
            let mut bad = fixture.clone();
            bad[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            assert!(decode(&bad).is_none(), "field {at}");
        }
        let mut huge_count = fixture.clone();
        huge_count[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            decode(&huge_count).is_some(),
            "block count is capped at 1024"
        );
        huge_count[12..16].copy_from_slice(&0u32.to_le_bytes());
        assert!(decode(&huge_count).is_none(), "zero DATA blocks rejected");
    }

    #[test]
    fn fuzz_small_buffers_do_not_panic() {
        let mut state: u32 = 0x12345678;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state
        };
        let (template, keys) = vpk_fixture();
        let png_template = png_fixture();
        for _ in 0..3000 {
            let len = (next() as usize) % 160;
            let buf: Vec<u8> = (0..len).map(|_| (next() & 0xff) as u8).collect();
            let _ = decode(&buf);
            let _ = Inventory::parse(buf, PathBuf::from("."), &keys);
            let mut mutated = template.clone();
            for byte in mutated.iter_mut() {
                if next() % 4 == 0 {
                    *byte = (next() & 0xff) as u8;
                }
            }
            let _ = Inventory::parse(mutated, PathBuf::from("."), &keys);
            let mut vtex = png_template.clone();
            for byte in vtex.iter_mut().take(64) {
                if next() % 4 == 0 {
                    *byte = (next() & 0xff) as u8;
                }
            }
            let _ = decode(&vtex);
        }
    }

    #[test]
    fn icon_cache_is_bounded_by_count_and_bytes_and_lru_order() {
        let mut cache = IconCache::default();
        for i in 0..(MAX_CACHED_ICONS + 50) {
            cache.insert(&format!("icon{i}"), vec![i as u8; 16]);
        }
        assert_eq!(cache.entries.len(), MAX_CACHED_ICONS);
        assert!(cache.get("icon49").is_none(), "oldest icons evicted");
        // Touching icon50 keeps it alive while icon51 becomes the oldest entry.
        assert!(cache.get("icon50").is_some());
        cache.insert("newest", vec![1u8; 16]);
        assert!(cache.get("icon51").is_none());
        assert!(cache.get("icon50").is_some());

        let mut small = IconCache::default();
        small.insert_bounded("a", vec![1u8; 60], 10, 100);
        small.insert_bounded("b", vec![2u8; 60], 10, 100);
        assert_eq!(small.bytes, 60);
        assert!(small.get("a").is_none() && small.get("b").is_some());
        small.insert_bounded("huge", vec![0u8; 101], 10, 100);
        assert!(small.get("huge").is_none());
        assert!(small.get("b").is_some());
    }

    #[test]
    fn steam_paths_deduplicate_case_insensitively_on_windows() {
        let mut list = Vec::new();
        push_unique(&mut list, PathBuf::from(r"D:\Steam"));
        push_unique(
            &mut list,
            if cfg!(windows) {
                PathBuf::from(r"d:/steam/")
            } else {
                PathBuf::from(r"D:\Steam")
            },
        );
        assert_eq!(list.len(), 1);
    }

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
