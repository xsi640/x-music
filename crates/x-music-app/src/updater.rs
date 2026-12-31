use std::{
    cmp::Ordering,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::Sender,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use sha2::{Digest, Sha256};

const DEFAULT_REPO_URL: &str = "https://github.com/xsi640/x-music";
const APP_ASSET_NAME: &str = "x-music-app.exe";
const CHECKSUM_ASSET_NAME: &str = "SHA256SUMS.txt";
const USER_AGENT: &str = concat!("X-MUSIC/", env!("CARGO_PKG_VERSION"));
const MAX_ASSET_BYTES: u64 = 256 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 64 * 1024;
const SKIPPED_VERSION_FILE: &str = "skipped-version.txt";
const SCRIPT_NAME: &str = "apply-update.ps1";
const LOG_NAME: &str = "update.log";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(25);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

pub const UPDATE_STARTUP_DELAY_MS: u64 = 2_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StagedUpdate {
    pub tag: String,
    pub staged_exe: PathBuf,
}

#[derive(Debug)]
pub enum UpdateCheckOutcome {
    UpToDate,
    Ready(StagedUpdate),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Option<String>,
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => a.cmp(b),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub fn parse_version(input: &str) -> Option<Version> {
    let trimmed = input.trim();
    let trimmed = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let (core, prerelease) = match trimmed.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (trimmed, None),
    };
    if let Some(pre) = prerelease {
        if pre.is_empty()
            || !pre
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        {
            return None;
        }
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    if core.chars().any(|c| !c.is_ascii_digit() && c != '.') {
        return None;
    }
    Some(Version {
        major,
        minor,
        patch,
        prerelease: prerelease.map(str::to_owned),
    })
}

fn extract_release_tag(location: &str) -> Option<String> {
    let path = location.split(['?', '#']).next().unwrap_or(location);
    let marker = "/tag/";
    let index = path.rfind(marker)?;
    let tag = path[index + marker.len()..].trim_end_matches('/');
    if tag.is_empty() || tag.contains('/') {
        return None;
    }
    parse_version(tag)?;
    Some(tag.to_owned())
}

fn parse_checksum_for_asset(text: &str, asset_name: &str) -> Option<String> {
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let name = name.trim_start_matches('*');
        if name == asset_name
            && hash.len() == 64
            && hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

pub fn updater_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("X_MUSIC_UPDATE_DIR") {
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        return base.join("X-MUSIC").join("updater");
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("X-MUSIC")
                .join("updater");
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(data_home) = std::env::var_os("XDG_DATA_HOME") {
            if !data_home.is_empty() {
                return PathBuf::from(data_home).join("X-MUSIC").join("updater");
            }
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("X-MUSIC")
                .join("updater");
        }
    }
    std::env::temp_dir().join("X-MUSIC").join("updater")
}

fn repo_url() -> String {
    std::env::var("X_MUSIC_UPDATE_REPO_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_REPO_URL.to_owned())
}

pub fn update_checks_enabled() -> bool {
    cfg!(target_os = "windows")
        && (!cfg!(debug_assertions)
            || std::env::var_os("X_MUSIC_UPDATE_REPO_URL").is_some())
}

fn log_line(dir: &Path, message: &str) {
    let _ = fs::create_dir_all(dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or_default();
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(LOG_NAME))
    {
        let _ = writeln!(file, "{stamp} {message}");
    }
}

pub fn log_error(message: &str) {
    log_line(&updater_dir(), message);
}

fn load_skipped_version(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join(SKIPPED_VERSION_FILE))
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for &byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
    output
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|error| format!("open file: {error}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|error| format!("read file: {error}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex_encode(&hasher.finalize()))
}

fn build_agent(follow_redirects: bool) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(REQUEST_TIMEOUT))
        .proxy(ureq::Proxy::try_from_env());
    if !follow_redirects {
        builder = builder.max_redirects(0);
    }
    builder.build().into()
}

fn fetch_latest_tag(agent: &ureq::Agent, repo_url: &str) -> Result<String, String> {
    let url = format!("{repo_url}/releases/latest");
    let response = agent
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| format!("latest request failed: {error}"))?;
    let status = response.status().as_u16();
    if !(300..400).contains(&status) {
        return Err(format!("latest request returned HTTP {status}"));
    }
    let location = response
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| "latest response missing Location header".to_owned())?;
    extract_release_tag(location).ok_or_else(|| format!("invalid release location: {location}"))
}

fn fetch_expected_checksum(
    agent: &ureq::Agent,
    repo_url: &str,
    tag: &str,
) -> Result<String, String> {
    let url = format!("{repo_url}/releases/download/{tag}/{CHECKSUM_ASSET_NAME}");
    let mut response = agent
        .get(&url)
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|error| format!("checksum request failed: {error}"))?;
    if !(200..300).contains(&response.status().as_u16()) {
        return Err(format!(
            "checksum request returned HTTP {}",
            response.status().as_u16()
        ));
    }
    let mut text = String::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_CHECKSUM_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|error| format!("read checksum response: {error}"))?;
    if text.len() as u64 > MAX_CHECKSUM_BYTES {
        return Err("checksum response too large".to_owned());
    }
    parse_checksum_for_asset(&text, APP_ASSET_NAME)
        .ok_or_else(|| "checksum file has no entry for x-music-app.exe".to_owned())
}

fn download_verified_asset(
    agent: &ureq::Agent,
    url: &str,
    destination: &Path,
    expected_hash: &str,
) -> Result<(), String> {
    let result = (|| -> Result<(), String> {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("create download directory: {error}"))?;
        }
        let _ = fs::remove_file(destination);
        let mut response = agent
            .get(url)
            .header("User-Agent", USER_AGENT)
            .call()
            .map_err(|error| format!("download request failed: {error}"))?;
        if !(200..300).contains(&response.status().as_u16()) {
            return Err(format!(
                "download request returned HTTP {}",
                response.status().as_u16()
            ));
        }
        if let Some(length) = response.body().content_length() {
            if length > MAX_ASSET_BYTES {
                return Err("download exceeds size limit".to_owned());
            }
        }
        let mut reader = response.body_mut().as_reader();
        let mut file =
            fs::File::create(destination).map_err(|error| format!("create file: {error}"))?;
        let mut hasher = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        let mut total: u64 = 0;
        loop {
            let read = reader
                .read(&mut buffer)
                .map_err(|error| format!("read download: {error}"))?;
            if read == 0 {
                break;
            }
            total = total.saturating_add(read as u64);
            if total > MAX_ASSET_BYTES {
                return Err("download exceeds size limit".to_owned());
            }
            hasher.update(&buffer[..read]);
            file.write_all(&buffer[..read])
                .map_err(|error| format!("write download: {error}"))?;
        }
        file.flush()
            .map_err(|error| format!("flush download: {error}"))?;
        drop(file);
        let actual = hex_encode(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected_hash) {
            return Err(format!(
                "sha256 mismatch: expected {expected_hash}, got {actual}"
            ));
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(destination);
    }
    result
}

fn check_and_download(
    current_version: &str,
    repo_url: &str,
    staging_dir: &Path,
) -> Result<Option<StagedUpdate>, String> {
    let Some(current) = parse_version(current_version) else {
        return Err(format!("invalid current version: {current_version}"));
    };
    let latest_agent = build_agent(false);
    let download_agent = build_agent(true);
    let tag = fetch_latest_tag(&latest_agent, repo_url)?;
    let Some(latest) = parse_version(&tag) else {
        return Err(format!("invalid release tag: {tag}"));
    };
    if latest <= current {
        return Ok(None);
    }
    if load_skipped_version(staging_dir).as_deref() == Some(tag.as_str()) {
        log_line(staging_dir, &format!("skipping release {tag}"));
        return Ok(None);
    }
    let expected = fetch_expected_checksum(&download_agent, repo_url, &tag)?;
    let version_dir = staging_dir.join(&tag);
    let staged_exe = version_dir.join(APP_ASSET_NAME);
    if staged_exe.is_file() {
        if let Ok(existing) = sha256_file(&staged_exe) {
            if existing.eq_ignore_ascii_case(&expected) {
                return Ok(Some(StagedUpdate { tag, staged_exe }));
            }
        }
        let _ = fs::remove_file(&staged_exe);
    }
    let part = version_dir.join(format!("{APP_ASSET_NAME}.part"));
    let url = format!(
        "{repo_url}/releases/download/{tag}/{APP_ASSET_NAME}"
    );
    download_verified_asset(&download_agent, &url, &part, &expected)?;
    fs::rename(&part, &staged_exe).map_err(|error| format!("stage update: {error}"))?;
    log_line(
        staging_dir,
        &format!("staged release {tag} at {}", staged_exe.display()),
    );
    Ok(Some(StagedUpdate { tag, staged_exe }))
}

pub fn run_update_check(current_version: &str, sender: Sender<UpdateCheckOutcome>) {
    let dir = updater_dir();
    let outcome = match check_and_download(current_version, &repo_url(), &dir) {
        Ok(Some(update)) => UpdateCheckOutcome::Ready(update),
        Ok(None) => UpdateCheckOutcome::UpToDate,
        Err(error) => {
            log_line(&dir, &format!("update check failed: {error}"));
            UpdateCheckOutcome::Failed(error)
        }
    };
    let _ = sender.send(outcome);
}

pub fn cleanup_after_restart() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let _ = fs::remove_file(append_suffix(&current_exe, ".old"));
    let _ = fs::remove_file(append_suffix(&current_exe, ".new"));
}

pub fn skip_version(update: &StagedUpdate) -> Result<(), String> {
    let dir = updater_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("create updater directory: {error}"))?;
    fs::write(
        dir.join(SKIPPED_VERSION_FILE),
        format!("{}\n", update.tag),
    )
    .map_err(|error| format!("write skipped version: {error}"))?;
    let _ = fs::remove_file(&update.staged_exe);
    if let Some(parent) = update.staged_exe.parent() {
        let _ = fs::remove_dir(parent);
    }
    Ok(())
}

const APPLY_SCRIPT: &str = r#"param(
    [Parameter(Mandatory = $true)][int]$ProcessId,
    [Parameter(Mandatory = $true)][string]$CurrentExe,
    [Parameter(Mandatory = $true)][string]$OldExe,
    [Parameter(Mandatory = $true)][string]$NewExe,
    [Parameter(Mandatory = $true)][string]$StagedExe,
    [Parameter(Mandatory = $true)][string]$LogPath
)
$ErrorActionPreference = 'Stop'
function Write-UpdateLog([string]$message) {
    try {
        $stamp = (Get-Date).ToString('o')
        Add-Content -LiteralPath $LogPath -Value ($stamp + ' ' + $message)
    } catch {
    }
}
try {
    Write-UpdateLog ("waiting for process " + $ProcessId)
    $deadline = (Get-Date).AddSeconds(60)
    while ($true) {
        $running = Get-Process -Id $ProcessId -ErrorAction SilentlyContinue
        if ($null -eq $running) { break }
        if ((Get-Date) -gt $deadline) { throw 'timed out waiting for app exit' }
        Start-Sleep -Milliseconds 200
    }
    Start-Sleep -Milliseconds 300
    if (Test-Path -LiteralPath $OldExe) {
        Remove-Item -LiteralPath $OldExe -Force -ErrorAction SilentlyContinue
    }
    Move-Item -LiteralPath $CurrentExe -Destination $OldExe -Force
    try {
        Move-Item -LiteralPath $NewExe -Destination $CurrentExe -Force
    } catch {
        Write-UpdateLog ("replace failed: " + $_.Exception.Message)
        if (Test-Path -LiteralPath $OldExe) {
            Copy-Item -LiteralPath $OldExe -Destination $CurrentExe -Force
        }
        throw
    }
    try {
        $workDir = Split-Path -Parent $CurrentExe
        Start-Process -FilePath $CurrentExe -WorkingDirectory $workDir
        Write-UpdateLog 'updated app started'
        if (Test-Path -LiteralPath $StagedExe) {
            Remove-Item -LiteralPath $StagedExe -Force -ErrorAction SilentlyContinue
        }
    } catch {
        Write-UpdateLog ("start failed: " + $_.Exception.Message)
        if (Test-Path -LiteralPath $CurrentExe) {
            Remove-Item -LiteralPath $CurrentExe -Force -ErrorAction SilentlyContinue
        }
        if (Test-Path -LiteralPath $OldExe) {
            Move-Item -LiteralPath $OldExe -Destination $CurrentExe -Force
        }
        $workDir = Split-Path -Parent $CurrentExe
        if (Test-Path -LiteralPath $CurrentExe) {
            Start-Process -FilePath $CurrentExe -WorkingDirectory $workDir
        }
        throw
    }
} catch {
    Write-UpdateLog ("error: " + $_.Exception.Message)
}
"#;

pub fn launch_apply_update(update: &StagedUpdate) -> Result<(), String> {
    if !cfg!(target_os = "windows") {
        return Err("automatic update replacement is currently Windows-only".to_owned());
    }
    if !update.staged_exe.is_file() {
        return Err("staged update file is missing".to_owned());
    }
    let current_exe =
        std::env::current_exe().map_err(|error| format!("resolve current exe: {error}"))?;
    let old_exe = append_suffix(&current_exe, ".old");
    let new_exe = append_suffix(&current_exe, ".new");
    let _ = fs::remove_file(&new_exe);
    fs::copy(&update.staged_exe, &new_exe)
        .map_err(|error| format!("prepare update executable: {error}"))?;
    let dir = updater_dir();
    fs::create_dir_all(&dir).map_err(|error| format!("create updater directory: {error}"))?;
    let script_path = dir.join(SCRIPT_NAME);
    fs::write(&script_path, APPLY_SCRIPT.replace('\n', "\r\n"))
        .map_err(|error| format!("write update helper: {error}"))?;
    let log_path = dir.join(LOG_NAME);
    let mut command = Command::new("powershell.exe");
    command
        .arg("-NoProfile")
        .arg("-NonInteractive")
        .arg("-ExecutionPolicy")
        .arg("Bypass")
        .arg("-WindowStyle")
        .arg("Hidden")
        .arg("-File")
        .arg(&script_path)
        .arg("-ProcessId")
        .arg(std::process::id().to_string())
        .arg("-CurrentExe")
        .arg(&current_exe)
        .arg("-OldExe")
        .arg(&old_exe)
        .arg("-NewExe")
        .arg(&new_exe)
        .arg("-StagedExe")
        .arg(&update.staged_exe)
        .arg("-LogPath")
        .arg(&log_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let spawned = command.spawn();
    if spawned.is_err() {
        let _ = fs::remove_file(&new_exe);
    }
    spawned
        .map(|_| ())
        .map_err(|error| format!("launch update helper: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_orders_releases() {
        assert!(
            parse_version("v0.0.4").unwrap() > parse_version("0.0.3").unwrap()
        );
        assert!(
            parse_version("v0.0.10").unwrap() > parse_version("v0.0.9").unwrap()
        );
        assert!(
            parse_version("v0.1.0").unwrap() > parse_version("v0.0.99").unwrap()
        );
        assert_eq!(
            parse_version("v0.0.3").unwrap(),
            parse_version("0.0.3").unwrap()
        );
        assert!(
            parse_version("v0.0.4-beta.1").unwrap() < parse_version("v0.0.4").unwrap()
        );
        assert!(parse_version("not-a-version").is_none());
        assert!(parse_version("v1.2").is_none());
        assert!(parse_version("v1.2.3.4").is_none());
        assert!(parse_version("v1.2.3/../../x").is_none());
    }

    #[test]
    fn extracts_release_tag_from_redirect_location() {
        assert_eq!(
            extract_release_tag(
                "https://github.com/xsi640/x-music/releases/tag/v0.0.4"
            ),
            Some("v0.0.4".to_owned())
        );
        assert_eq!(
            extract_release_tag("/xsi640/x-music/releases/tag/v0.0.4"),
            Some("v0.0.4".to_owned())
        );
        assert_eq!(extract_release_tag("/xsi640/x-music/releases/latest"), None);
        assert_eq!(
            extract_release_tag("https://example.com/releases/tag/not-version"),
            None
        );
    }

    #[test]
    fn parses_checksum_for_expected_asset() {
        let text = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  x-music-app.exe\n\
                    abcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcdefabcd *other.zip\n";
        assert_eq!(
            parse_checksum_for_asset(text, "x-music-app.exe"),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_owned())
        );
        assert_eq!(parse_checksum_for_asset(text, "missing.exe"), None);
        assert_eq!(parse_checksum_for_asset("short x-music-app.exe", "x-music-app.exe"), None);
    }

    #[test]
    fn appends_backup_suffix_after_extension() {
        let path = Path::new(r"C:\Apps\X-MUSIC\x-music-app.exe");
        assert_eq!(
            append_suffix(path, ".old"),
            PathBuf::from(r"C:\Apps\X-MUSIC\x-music-app.exe.old")
        );
        assert!(APPLY_SCRIPT.contains("Move-Item"));
        assert!(APPLY_SCRIPT.contains("Start-Process"));
        assert!(APPLY_SCRIPT.contains("error:"));
    }
}
