//! In-app update support for the NSIS installer build.
//!
//! The backend resolves the GitHub release itself (never trusting URLs supplied
//! by the webview), streams the installer to a per-user temp/update folder,
//! verifies it against the release's SHA256SUMS.txt, then starts the NSIS setup
//! and exits the running app so NSIS can upgrade files cleanly.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::ipc::Channel;

const RELEASES_API: &str = "https://api.github.com/repos/btrencai/cs2-replay-studio/releases";
const DOWNLOAD_URL_PREFIX: &str =
    "https://github.com/btrencai/cs2-replay-studio/releases/download/";
const CANONICAL_INSTALLER_NAME: &str = "CS2ReplayStudio-Setup.exe";
const CHECKSUMS_NAME: &str = "SHA256SUMS.txt";
const MAX_JSON_BYTES: u64 = 4 << 20;
const MAX_CHECKSUM_BYTES: u64 = 64 << 10;
const MAX_INSTALLER_BYTES: u64 = 512 << 20;

static UPDATE_RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCandidate {
    pub version: String,
    pub tag: String,
    pub asset_name: String,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct ReleaseInfo {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct ReleaseAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

struct RunningGuard;

impl Drop for RunningGuard {
    fn drop(&mut self) {
        UPDATE_RUNNING.store(false, Ordering::SeqCst);
    }
}

fn acquire_running() -> Result<RunningGuard, String> {
    UPDATE_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map(|_| RunningGuard)
        .map_err(|_| "更新任务正在进行中，请稍候。".into())
}

/// Strict `vMAJOR.MINOR.PATCH` (leading `v` optional, no leading zeros).
fn version_parts(s: &str) -> Option<(u64, u64, u64)> {
    let core = s.strip_prefix('v').unwrap_or(s);
    let mut nums = core.split('.');
    let parse = |part: Option<&str>| -> Option<u64> {
        let p = part?;
        if p.is_empty()
            || !p.bytes().all(|b| b.is_ascii_digit())
            || (p.len() > 1 && p.starts_with('0'))
        {
            return None;
        }
        p.parse().ok()
    };
    let out = (parse(nums.next()), parse(nums.next()), parse(nums.next()));
    if nums.next().is_some() || out.0.is_none() || out.1.is_none() || out.2.is_none() {
        return None;
    }
    Some((out.0?, out.1?, out.2?))
}

fn is_newer(remote_tag: &str, local_version: &str) -> bool {
    match (version_parts(remote_tag), version_parts(local_version)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
}

fn validate_release_tag(tag: &str) -> Result<(), String> {
    if tag.len() > 40
        || !tag.starts_with('v')
        || version_parts(tag).is_none()
        || tag
            .bytes()
            .any(|b| !(b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
    {
        return Err("无效的更新版本标签。".into());
    }
    Ok(())
}

fn safe_asset_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name != ".." && !name.contains(['/', '\\', ':', '\0'])
}

/// The only download URLs accepted are `releases/download/<tag>/<asset>` on the
/// official repository, and the asset must be the canonical file name.
fn official_asset_url(url: &str, tag: &str, asset_name: &str) -> bool {
    let expected = format!("{DOWNLOAD_URL_PREFIX}{tag}/{asset_name}");
    url == expected
}

/// Locate the canonical installer and checksum manifest in a release.
/// Only the exact `CS2ReplayStudio-Setup.exe` and `SHA256SUMS.txt` names are
/// accepted; any other setup-like exe is never used as a fallback. Both assets
/// must point at the same official tag's download URL.
fn select_assets(release: &ReleaseInfo) -> Result<(&ReleaseAsset, &ReleaseAsset), String> {
    if release.draft || release.prerelease {
        return Err("只能自动安装正式版更新。".into());
    }
    validate_release_tag(&release.tag_name)?;
    let installer = release
        .assets
        .iter()
        .find(|a| a.name == CANONICAL_INSTALLER_NAME)
        .ok_or("该版本尚未提供安装包（CS2ReplayStudio-Setup.exe），请前往发布页查看。")?;
    let checksums = release
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_NAME)
        .ok_or("该版本缺少 SHA256SUMS.txt，无法安全自动安装。")?;
    if !safe_asset_name(&installer.name) || !safe_asset_name(&checksums.name) {
        return Err("安装包文件名不安全，已拒绝下载。".into());
    }
    if !official_asset_url(
        &installer.browser_download_url,
        &release.tag_name,
        CANONICAL_INSTALLER_NAME,
    ) || !official_asset_url(
        &checksums.browser_download_url,
        &release.tag_name,
        CHECKSUMS_NAME,
    ) {
        return Err("安装包下载地址不受信任。".into());
    }
    if installer.size == 0 || installer.size > MAX_INSTALLER_BYTES {
        return Err("安装包大小异常，已拒绝下载。".into());
    }
    Ok((installer, checksums))
}

fn parse_expected_sha256(text: &str, asset_name: &str) -> Result<String, String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        let file = file.strip_prefix('*').unwrap_or(file);
        if file == asset_name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(hash.to_ascii_lowercase());
        }
    }
    Err(format!("SHA256SUMS.txt 中找不到 {asset_name} 的哈希。"))
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn http_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(format!(
            "cs2-replay-studio-updater/{}/reqwest",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30 * 60))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| format!("无法初始化更新网络组件：{e}"))
}

async fn read_limited(mut resp: reqwest::Response, max_bytes: u64) -> Result<Vec<u8>, String> {
    if resp.content_length().is_some_and(|len| len > max_bytes) {
        return Err("服务器返回的数据超出大小限制。".into());
    }
    let mut out = Vec::with_capacity(resp.content_length().unwrap_or(4096).min(max_bytes) as usize);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("读取网络数据失败：{e}"))?
    {
        if out.len() as u64 + chunk.len() as u64 > max_bytes {
            return Err("服务器返回的数据超出大小限制。".into());
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

fn check_http_status(status: reqwest::StatusCode) -> Result<(), String> {
    match status.as_u16() {
        200..=299 => Ok(()),
        403 | 429 => Err("GitHub 暂时限制了请求，请稍后重试。".into()),
        code => Err(format!("GitHub 暂不可用（HTTP {code}）。")),
    }
}

async fn fetch_release_json(client: &reqwest::Client, url: &str) -> Result<ReleaseInfo, String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("无法连接 GitHub：{e}"))?;
    check_http_status(resp.status())?;
    let bytes = read_limited(resp, MAX_JSON_BYTES).await?;
    serde_json::from_slice(&bytes).map_err(|_| "无法识别 GitHub Release 信息。".into())
}

/// Result of querying the latest published release for the update prompt.
/// `Unavailable` is a valid, successful answer: GitHub's `/releases/latest`
/// returns 404 while the repository has no published (non-prerelease, non-draft)
/// release, which is true for prerelease-only repositories. HTTP errors,
/// rate limits and malformed JSON stay errors and are never mistaken for it.
enum LatestRelease {
    Release(ReleaseInfo),
    Unavailable,
}

async fn fetch_latest_release(
    client: &reqwest::Client,
    url: &str,
) -> Result<LatestRelease, String> {
    let resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("无法连接 GitHub：{e}"))?;
    if resp.status().as_u16() == 404 {
        return Ok(LatestRelease::Unavailable);
    }
    check_http_status(resp.status())?;
    let bytes = read_limited(resp, MAX_JSON_BYTES).await?;
    let release: ReleaseInfo =
        serde_json::from_slice(&bytes).map_err(|_| "无法识别 GitHub Release 信息。".to_string())?;
    Ok(LatestRelease::Release(release))
}

/// The release a check should offer, or `None` when there is no newer stable
/// version. Drafts, prereleases and already-installed versions are ignored.
fn candidate_release(
    latest: LatestRelease,
    local_version: &str,
) -> Result<Option<UpdateCandidate>, String> {
    let LatestRelease::Release(release) = latest else {
        return Ok(None);
    };
    if release.draft || release.prerelease || !is_newer(&release.tag_name, local_version) {
        return Ok(None);
    }
    let (installer, _) = select_assets(&release)?;
    let version = release.tag_name.trim_start_matches('v').to_string();
    let tag = release.tag_name.clone();
    let asset_name = installer.name.clone();
    let size = installer.size;
    Ok(Some(UpdateCandidate {
        version,
        tag,
        asset_name,
        size,
    }))
}

/// Verify the tag an install request targets: a strict `vX.Y.Z` that is
/// newer than the running build. This runs before any network access.
fn validate_install_version(tag: &str, local_version: &str) -> Result<(), String> {
    validate_release_tag(tag)?;
    if !tag.starts_with('v') {
        return Err("无效的更新版本标签。".into());
    }
    if !is_newer(tag, local_version) {
        return Err("只能自动安装比当前版本更新的正式版。".into());
    }
    Ok(())
}

/// Stream an asset to `dest_part`, enforcing size caps and SHA-256 integrity.
/// Removes `dest_part` on any failure; reports monotonic 0..=100 progress only
/// reaching 100 after the hash has been verified and the file synced.
async fn download_verified(
    client: &reqwest::Client,
    url: &str,
    expected_sha256: &str,
    expected_size: u64,
    max_bytes: u64,
    dest_part: &Path,
    report: &mut (dyn FnMut(u8) + Send),
) -> Result<(), String> {
    let result = async {
        let mut resp = client
            .get(url)
            .send()
            .await
            .map_err(|e| format!("下载安装包失败：{e}"))?;
        check_http_status(resp.status())?;
        let limit = if expected_size > 0 {
            expected_size.min(max_bytes)
        } else {
            max_bytes
        };
        if resp.content_length().is_some_and(|len| len > limit) {
            return Err("下载的安装包超过大小限制。".into());
        }

        let mut file =
            std::fs::File::create(dest_part).map_err(|e| format!("无法创建临时安装文件：{e}"))?;
        let mut hasher = Sha256::new();
        let mut done: u64 = 0;
        let mut last_pct = 0u8;
        report(0);
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("下载安装包中断：{e}"))?
        {
            done = done.saturating_add(chunk.len() as u64);
            if done > limit || done > max_bytes {
                return Err("下载的安装包超过大小限制。".into());
            }
            hasher.update(&chunk);
            file.write_all(&chunk)
                .map_err(|e| format!("写入安装包失败：{e}"))?;
            if let Some(pct) = done
                .saturating_mul(100)
                .checked_div(expected_size)
                .map(|v| (v as u16).min(99) as u8)
            {
                if pct > last_pct {
                    last_pct = pct;
                    report(pct);
                }
            }
        }
        file.sync_all()
            .map_err(|e| format!("写入安装包失败：{e}"))?;
        drop(file);

        if expected_size > 0 && done != expected_size {
            return Err(format!(
                "安装包大小不完整（{done} / {expected_size} 字节）。"
            ));
        }
        let actual = hex_lower(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected_sha256) {
            return Err("安装包 SHA-256 校验不一致，已拒绝运行。请前往发布页手动下载。".into());
        }
        report(100);
        Ok(())
    }
    .await;

    if result.is_err() {
        let _ = std::fs::remove_file(dest_part);
    }
    result
}

#[tauri::command]
pub async fn check_app_update() -> Result<Option<UpdateCandidate>, String> {
    let _guard = acquire_running()?;
    let client = http_client()?;
    // A 404 here means GitHub has no published stable release yet (e.g. the
    // repository only contains prereleases); that is a normal, empty answer.
    let latest = fetch_latest_release(&client, &format!("{RELEASES_API}/latest")).await?;
    candidate_release(latest, env!("CARGO_PKG_VERSION"))
}

#[tauri::command]
pub async fn install_app_update(
    app: tauri::AppHandle,
    tag: String,
    progress: Channel<u8>,
) -> Result<String, String> {
    // Strict, offline validation before any network access: the target must
    // be a newer vX.Y.Z release than the running build.
    validate_install_version(&tag, env!("CARGO_PKG_VERSION"))?;
    let _guard = acquire_running()?;
    let client = http_client()?;
    // Re-resolve by tag on the backend; URLs are never accepted from JS.
    let release = fetch_release_json(&client, &format!("{RELEASES_API}/tags/{tag}")).await?;
    if release.tag_name != tag {
        return Err("安装的版本与请求不一致，已拒绝。".into());
    }
    if release.draft || release.prerelease {
        return Err("只能自动安装正式版更新。".into());
    }
    let (installer, checksums) = select_assets(&release)?;

    let cs_resp = client
        .get(&checksums.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("下载 SHA256SUMS.txt 失败：{e}"))?;
    check_http_status(cs_resp.status())?;
    let cs_bytes = read_limited(cs_resp, MAX_CHECKSUM_BYTES).await?;
    let cs_text =
        String::from_utf8(cs_bytes).map_err(|_| "SHA256SUMS.txt 编码无效。".to_string())?;
    let expected_sha = parse_expected_sha256(&cs_text, &installer.name)?;

    let dir = crate::files::updates_folder()?;
    let final_name = format!("{tag}-{}", installer.name);
    if !safe_asset_name(&final_name) {
        return Err("本地更新文件名无效。".into());
    }
    let part_path = dir.join(format!(".{final_name}.{}.part", std::process::id()));
    let final_path: PathBuf = dir.join(&final_name);
    let _ = std::fs::remove_file(&part_path);

    let mut sink = move |pct: u8| {
        let _ = progress.send(pct);
    };
    download_verified(
        &client,
        &installer.browser_download_url,
        &expected_sha,
        installer.size,
        MAX_INSTALLER_BYTES,
        &part_path,
        &mut sink,
    )
    .await?;

    if final_path.exists() {
        std::fs::remove_file(&final_path).map_err(|e| format!("无法替换旧安装包：{e}"))?;
    }
    std::fs::rename(&part_path, &final_path).map_err(|e| format!("保存安装包失败：{e}"))?;
    Command::new(&final_path)
        .spawn()
        .map_err(|e| format!("无法启动安装程序：{e}"))?;

    // Give the frontend a moment to render the closing status, then quit so NSIS
    // can replace program files cleanly.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(800));
        app.exit(0);
    });
    Ok(final_path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn asset(name: &str, url: &str, size: u64) -> ReleaseAsset {
        ReleaseAsset {
            name: name.into(),
            browser_download_url: url.into(),
            size,
        }
    }

    #[test]
    fn version_comparison_and_tag_validation() {
        assert!(is_newer("v1.2.1", "1.2.0"));
        assert!(is_newer("2.0.0", "1.99.99"));
        assert!(!is_newer("v1.2.0", "1.2.0"));
        assert!(!is_newer("v1.2.0-beta.1", "1.2.0"));
        assert!(validate_release_tag("v1.2.0").is_ok());
        for bad in ["../v1.2.0", "v1.2.0/evil", "1.2.0", "v1.02.0", "v1.2", ""] {
            assert!(validate_release_tag(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn asset_selection_requires_safe_setup_and_repo_urls() {
        let good_url = format!("{DOWNLOAD_URL_PREFIX}v1.2.1/CS2ReplayStudio-Setup.exe");
        let cs_url = format!("{DOWNLOAD_URL_PREFIX}v1.2.1/SHA256SUMS.txt");
        let rel = ReleaseInfo {
            tag_name: "v1.2.1".into(),
            draft: false,
            prerelease: false,
            assets: vec![
                asset(
                    "CS2ReplayStudio.exe",
                    &format!("{DOWNLOAD_URL_PREFIX}v1.2.1/CS2ReplayStudio.exe"),
                    10,
                ),
                asset("CS2ReplayStudio-Setup.exe", &good_url, 20),
                asset(CHECKSUMS_NAME, &cs_url, 80),
            ],
        };
        let (setup, cs) = select_assets(&rel).unwrap();
        assert_eq!(setup.name, CANONICAL_INSTALLER_NAME);
        assert_eq!(cs.name, CHECKSUMS_NAME);

        // Old portable-only release must not silently fall back to running a portable exe as an installer.
        let portable_only = ReleaseInfo {
            tag_name: "v1.0.1".into(),
            draft: false,
            prerelease: false,
            assets: vec![
                asset(
                    "CS2ReplayStudio.exe",
                    &format!("{DOWNLOAD_URL_PREFIX}v1.0.1/CS2ReplayStudio.exe"),
                    10,
                ),
                asset(CHECKSUMS_NAME, &cs_url, 80),
            ],
        };
        assert!(select_assets(&portable_only).is_err());

        let evil = ReleaseInfo {
            tag_name: "v1.2.1".into(),
            draft: false,
            prerelease: false,
            assets: vec![
                asset("../evil-setup.exe", &good_url, 20),
                asset("setup.exe", "https://evil.example/setup.exe", 20),
                asset(CHECKSUMS_NAME, &cs_url, 80),
            ],
        };
        assert!(select_assets(&evil).is_err());
    }

    fn release_with(tag: &str, assets: Vec<ReleaseAsset>) -> ReleaseInfo {
        ReleaseInfo {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            assets,
        }
    }

    #[test]
    fn asset_selection_only_accepts_the_canonical_names_for_the_same_tag() {
        let tag = "v1.2.2";
        let setup_url = format!("{DOWNLOAD_URL_PREFIX}{tag}/CS2ReplayStudio-Setup.exe");
        let sums_url = format!("{DOWNLOAD_URL_PREFIX}{tag}/SHA256SUMS.txt");
        let good = release_with(
            tag,
            vec![
                asset("CS2ReplayStudio-Setup.exe", &setup_url, 20),
                asset("SHA256SUMS.txt", &sums_url, 80),
                asset(
                    "CS2ReplayStudio.exe",
                    &format!("{DOWNLOAD_URL_PREFIX}{tag}/CS2ReplayStudio.exe"),
                    10,
                ),
            ],
        );
        // A release shipping both the portable exe and the canonical installer
        // must still install: unrelated exes are ignored, never rejected.
        let (setup, sums) = select_assets(&good).expect("canonical installer with portable exe");
        assert_eq!(setup.name, CANONICAL_INSTALLER_NAME);
        assert_eq!(sums.name, CHECKSUMS_NAME);

        // A differently named setup-like exe is no longer an accepted fallback.
        let other_names = release_with(
            tag,
            vec![
                asset("CS2ReplayStudio-Setup-legacy.exe", &setup_url, 20),
                asset("installer-setup.exe", &setup_url, 20),
                asset("my_setup.exe", &setup_url, 20),
                asset("SHA256SUMS.txt", &sums_url, 80),
            ],
        );
        assert!(select_assets(&other_names).is_err());
        let renamed_only = release_with(
            tag,
            vec![
                asset("something-setup.exe", &setup_url, 20),
                asset("SHA256SUMS.txt", &sums_url, 80),
            ],
        );
        assert!(select_assets(&renamed_only).is_err());

        // Same canonical names but URLs pointing at another tag, repo or host.
        let wrong_tag = release_with(
            tag,
            vec![
                asset(
                    "CS2ReplayStudio-Setup.exe",
                    &format!("{DOWNLOAD_URL_PREFIX}v9.9.9/CS2ReplayStudio-Setup.exe"),
                    20,
                ),
                asset("SHA256SUMS.txt", &sums_url, 80),
            ],
        );
        assert!(select_assets(&wrong_tag).is_err());
        let wrong_sum_tag = release_with(
            tag,
            vec![
                asset("CS2ReplayStudio-Setup.exe", &setup_url, 20),
                asset(
                    "SHA256SUMS.txt",
                    &format!("{DOWNLOAD_URL_PREFIX}v9.9.9/SHA256SUMS.txt"),
                    80,
                ),
            ],
        );
        assert!(select_assets(&wrong_sum_tag).is_err());
        for bad_url in [
            format!("https://github.com/evil/cs2-replay-studio/releases/download/{tag}/CS2ReplayStudio-Setup.exe"),
            format!("https://evil.example/{tag}/CS2ReplayStudio-Setup.exe"),
            format!("{DOWNLOAD_URL_PREFIX}{tag}/../{tag}/CS2ReplayStudio-Setup.exe"),
            format!("{DOWNLOAD_URL_PREFIX}{tag}/CS2ReplayStudio-Setup.exe?x=1"),
        ] {
            let rel = release_with(
                tag,
                vec![
                    asset("CS2ReplayStudio-Setup.exe", &bad_url, 20),
                    asset("SHA256SUMS.txt", &sums_url, 80),
                ],
            );
            assert!(select_assets(&rel).is_err(), "{bad_url}");
        }

        // Prerelease and draft releases are never installable.
        let mut pre = good.clone();
        pre.prerelease = true;
        assert!(select_assets(&pre).is_err());
        let mut draft = good.clone();
        draft.draft = true;
        assert!(select_assets(&draft).is_err());
        let missing_checksums = release_with(
            tag,
            vec![asset("CS2ReplayStudio-Setup.exe", &setup_url, 20)],
        );
        assert!(select_assets(&missing_checksums).is_err());
    }

    #[test]
    fn install_entry_rejects_versions_that_are_not_newer_than_current() {
        for bad in [
            "1.2.0",
            "v1.2.0",
            "v0.1.0",
            "v1.02.0",
            "v1.2",
            "v1.2.0-beta.1",
            "v2.0.0/evil",
            "",
        ] {
            assert!(validate_install_version(bad, "1.2.0").is_err(), "{bad}");
        }
        assert!(validate_install_version("v1.2.1", "1.2.0").is_ok());
        assert!(validate_install_version("v2.0.0", "1.99.99").is_ok());
    }

    #[test]
    fn candidate_release_handles_latest_release_states_offline() {
        let tag = "v1.2.3";
        let assets = |tag: &str| {
            vec![
                asset(
                    "CS2ReplayStudio-Setup.exe",
                    &format!("{DOWNLOAD_URL_PREFIX}{tag}/CS2ReplayStudio-Setup.exe"),
                    20,
                ),
                asset(
                    "SHA256SUMS.txt",
                    &format!("{DOWNLOAD_URL_PREFIX}{tag}/SHA256SUMS.txt"),
                    80,
                ),
            ]
        };
        // No published stable release: a valid "nothing to offer" answer.
        assert!(candidate_release(LatestRelease::Unavailable, "1.2.0")
            .unwrap()
            .is_none());
        // A newer stable release with valid canonical assets is offered.
        let newer = candidate_release(
            LatestRelease::Release(release_with(tag, assets(tag))),
            "1.2.0",
        )
        .unwrap()
        .unwrap();
        assert_eq!(newer.version, "1.2.3");
        assert_eq!(newer.tag, tag);
        assert_eq!(newer.asset_name, CANONICAL_INSTALLER_NAME);
        assert_eq!(newer.size, 20);
        // Same version or an older version is not offered.
        for (rel_tag, local) in [(tag, "1.2.3"), ("v1.0.0", "1.2.0")] {
            let rel = release_with(rel_tag, assets(rel_tag));
            assert!(candidate_release(LatestRelease::Release(rel), local)
                .unwrap()
                .is_none());
        }
        // Drafts and prereleases are never offered.
        let mut draft = release_with("v1.2.4", assets("v1.2.4"));
        draft.draft = true;
        assert!(candidate_release(LatestRelease::Release(draft), "1.2.0")
            .unwrap()
            .is_none());
        let mut pre = release_with("v1.2.4-rc.1", assets("v1.2.4-rc.1"));
        pre.prerelease = true;
        assert!(candidate_release(LatestRelease::Release(pre), "1.2.0")
            .unwrap()
            .is_none());
        let mut pre_of_newer = release_with(tag, assets(tag));
        pre_of_newer.prerelease = true;
        assert!(
            candidate_release(LatestRelease::Release(pre_of_newer), "1.2.0")
                .unwrap()
                .is_none()
        );
        // A newer stable tag that cannot be installed (missing/extra assets)
        // must not be offered as a candidate.
        let uninstallable = release_with(
            "v1.2.4",
            vec![asset("other-setup.exe", "https://x/other-setup.exe", 1)],
        );
        assert!(candidate_release(LatestRelease::Release(uninstallable), "1.2.0").is_err());
    }

    #[test]
    fn parses_sha256sum_formats_strictly() {
        let hex = "a".repeat(64);
        let sums = format!("{hex}  other.exe\n{hex} *CS2ReplayStudio-Setup.exe\n");
        assert_eq!(
            parse_expected_sha256(&sums, "CS2ReplayStudio-Setup.exe").unwrap(),
            hex
        );
        assert!(parse_expected_sha256(
            "abc123  CS2ReplayStudio-Setup.exe",
            "CS2ReplayStudio-Setup.exe"
        )
        .is_err());
    }

    fn serve_status(status: &str, body: &str, extra_head: &str) -> String {
        let response = format!(
            "HTTP/1.1 {status}\r\n{extra_head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        format!("http://{addr}/releases/latest")
    }

    #[test]
    fn fetch_latest_release_distinguishes_no_stable_release_from_failures() {
        tauri::async_runtime::block_on(async {
            let client = http_client().unwrap();

            // 404 on /releases/latest is the documented "no published release"
            // answer (a repository with only prereleases). It is a valid
            // outcome, not a failure.
            let url = serve_status("404 Not Found", r#"{"message":"Not Found"}"#, "");
            let latest = fetch_latest_release(&client, &url).await.unwrap();
            assert!(matches!(latest, LatestRelease::Unavailable));
            assert!(candidate_release(latest, "1.2.0").unwrap().is_none());

            // A valid stable release JSON is parsed and could be offered.
            let body = format!(
                r#"{{"tag_name":"v9.9.9","draft":false,"prerelease":false,"assets":[
                  {{"name":"CS2ReplayStudio-Setup.exe","size":20,"browser_download_url":"{DOWNLOAD_URL_PREFIX}v9.9.9/CS2ReplayStudio-Setup.exe"}},
                  {{"name":"SHA256SUMS.txt","size":80,"browser_download_url":"{DOWNLOAD_URL_PREFIX}v9.9.9/SHA256SUMS.txt"}}]}}"#
            );
            let url = serve_status("200 OK", &body, "Content-Type: application/json\r\n");
            let latest = fetch_latest_release(&client, &url).await.unwrap();
            let candidate = candidate_release(latest, "1.2.0").unwrap().unwrap();
            assert_eq!(candidate.version, "9.9.9");

            // Rate limiting, server errors and invalid JSON are failures, never
            // mistaken for "no update available".
            for (status, extra, body) in [
                (
                    "403 Forbidden",
                    "X-RateLimit-Remaining: 0\r\n",
                    r#"{"message":"API rate limit exceeded"}"#,
                ),
                ("429 Too Many Requests", "", r#"{"message":"rate limited"}"#),
                ("500 Internal Server Error", "", "boom"),
                ("200 OK", "", "not json at all"),
                ("200 OK", "", r#"{"unexpected":"shape"}"#),
            ] {
                let url = serve_status(status, body, extra);
                let result = fetch_latest_release(&client, &url).await;
                assert!(
                    result.is_err(),
                    "status {status} body {body} must be an error"
                );
            }
        });
    }

    fn serve_once(body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                if stream.write_all(head.as_bytes()).is_ok() {
                    let _ = stream.write_all(&body);
                    let _ = stream.flush();
                }
            }
        });
        format!("http://{addr}/asset.exe")
    }

    #[test]
    fn download_verified_streams_and_checks_sha256() {
        let payload = b"NSIS installer test payload".repeat(500);
        let expected = hex_lower(&Sha256::digest(&payload));
        let url = serve_once(payload.clone());

        let dir =
            std::env::temp_dir().join(format!("replay-studio-upd-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let part = dir.join("ok.part");

        let client = http_client().unwrap();
        let mut progress = Vec::new();
        tauri::async_runtime::block_on(download_verified(
            &client,
            &url,
            &expected,
            payload.len() as u64,
            MAX_INSTALLER_BYTES,
            &part,
            &mut |p| progress.push(p),
        ))
        .unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), payload);
        assert_eq!(progress.first(), Some(&0));
        assert_eq!(progress.last(), Some(&100));
        assert!(progress.windows(2).all(|w| w[0] <= w[1]));

        // Hash mismatch fails and cleans up the .part file.
        let tampered = b"tampered content".to_vec();
        let bad_url = serve_once(tampered.clone());
        let bad_part = dir.join("bad.part");
        let err = tauri::async_runtime::block_on(download_verified(
            &client,
            &bad_url,
            &expected,
            tampered.len() as u64,
            MAX_INSTALLER_BYTES,
            &bad_part,
            &mut |_| {},
        ))
        .unwrap_err();
        assert!(err.contains("SHA-256"), "{err}");
        assert!(!bad_part.exists());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[ignore = "live HTTPS check to api.github.com"]
    fn live_https_client_fetches_latest_release() {
        tauri::async_runtime::block_on(async {
            let client = http_client().expect("client");
            let latest = fetch_latest_release(&client, &format!("{RELEASES_API}/latest"))
                .await
                .expect("HTTPS fetch from GitHub API");
            match latest {
                // The repository currently publishes only prereleases, so
                // /releases/latest legitimately answers 404.
                LatestRelease::Unavailable => {}
                LatestRelease::Release(release) => {
                    assert!(release.tag_name.starts_with('v'), "{:?}", release.tag_name);
                    assert!(!release.draft, "latest release must not be a draft");
                    assert!(!release.prerelease, "latest release must be stable");
                    // A stable latest release must still pass the same
                    // installability checks the app uses.
                    let (installer, checksums) = select_assets(&release).expect("canonical assets");
                    assert_eq!(installer.name, CANONICAL_INSTALLER_NAME);
                    assert_eq!(checksums.name, CHECKSUMS_NAME);
                }
            }
        });
    }
}
