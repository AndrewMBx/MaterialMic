//! Looking for a newer version on GitHub, and installing it.
//!
//! The receiver asks GitHub (the public API, nothing but the version of the program leaves the PC) for the
//! newest full release now and then. What it does with the answer is the person's choice: nothing
//! (`Mode::Off`), say so (`Mode::Notify`, the usual) or install it when no phone is connected
//! (`Mode::Auto`). The installer is downloaded next to its list of checksums (`SHA256SUMS.txt`, from the
//! same release) and run only if it matches. The network is `curl.exe`, which comes with Windows 10
//! and 11, so the program carries no web code.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub const REPO: &str = "AndrewMBx/MaterialMic";
const DOWNLOAD_PREFIX: &str = "https://github.com/AndrewMBx/MaterialMic/releases/download/";
const API_LATEST: &str = "https://api.github.com/repos/AndrewMBx/MaterialMic/releases/latest";

/// How long after the program starts it first looks (so the start stays quiet), and between looks.
const FIRST_LOOK: Duration = Duration::from_secs(45);
const EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// After a failed install, how long before another try (a bad connection must not become a loop).
const RETRY: Duration = Duration::from_secs(60 * 60);

/// What to do about a newer version.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Never look.
    Off,
    /// Look, and say so when there is one.
    #[default]
    Notify,
    /// Look, and install it (when no phone is connected).
    Auto,
}

impl Mode {
    pub fn index(self) -> usize {
        match self {
            Mode::Off => 0,
            Mode::Notify => 1,
            Mode::Auto => 2,
        }
    }

    pub fn from_index(i: usize) -> Mode {
        match i {
            0 => Mode::Off,
            2 => Mode::Auto,
            _ => Mode::Notify,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Notify => "notify",
            Mode::Auto => "auto",
        }
    }

    fn from_word(s: &str) -> Option<Mode> {
        match s.trim() {
            "off" => Some(Mode::Off),
            "notify" => Some(Mode::Notify),
            "auto" => Some(Mode::Auto),
            _ => None,
        }
    }
}

const CHOICE_FILE: &str = "update-mode";

/// The installer leaves the person's choice ("keep it up to date") as a small file in the settings
/// folder; the receiver takes it (and deletes the file) the next time it starts.
pub fn write_installer_choice(dir: &Path, mode: Mode) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(CHOICE_FILE), mode.word());
}

pub fn take_installer_choice(dir: &Path) -> Option<Mode> {
    let path = dir.join(CHOICE_FILE);
    let mode = std::fs::read_to_string(&path).ok().and_then(|s| Mode::from_word(&s));
    if path.exists() {
        let _ = std::fs::remove_file(&path);
    }
    mode
}

/// Which builds are offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// The releases.
    #[default]
    Stable,
    /// The newest test build (the "nightly" page), replaced by every change.
    Nightly,
}

impl Channel {
    pub fn index(self) -> usize {
        match self {
            Channel::Stable => 0,
            Channel::Nightly => 1,
        }
    }

    pub fn from_index(i: usize) -> Channel {
        if i == 1 {
            Channel::Nightly
        } else {
            Channel::Stable
        }
    }
}

/// The commit this program was built from (the CI sets it; empty in a local build).
const BUILD: Option<&str> = option_env!("GITHUB_SHA");

fn short(build: &str) -> String {
    build.chars().take(7).collect()
}

/// `nightly-windows.txt`: a line "build <commit>" (the checksums are in `SHA256SUMS.txt`). The
/// release to offer, or `None` when this program is that build already.
pub fn parse_nightly(text: &str, mine: &str) -> Result<Option<Release>, String> {
    let build = text
        .lines()
        .find_map(|l| l.strip_prefix("build "))
        .map(str::trim)
        .filter(|b| b.len() >= 7 && b.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or("the test build does not say which it is")?;
    if short(build) == short(mine) {
        return Ok(None);
    }
    let assets = [SETUP_NAME, RECEIVER_NAME, STRONG_NAME, "SHA256SUMS.txt"]
        .iter()
        .map(|n| (n.to_string(), format!("{DOWNLOADS}/nightly/{n}")))
        .collect();
    Ok(Some(Release { version: format!("nightly {}", short(build)), assets }))
}

/// The newest of `channel`, if this program is not it.
pub fn newest(current: &str, channel: Channel) -> Result<Option<Release>, String> {
    match channel {
        Channel::Stable => latest(current),
        Channel::Nightly => {
            let body = curl(&format!("{DOWNLOADS}/nightly/nightly-windows.txt"), None, 20).ok_or("no answer from GitHub")?;
            parse_nightly(&String::from_utf8_lossy(&body), BUILD.unwrap_or(""))
        }
    }
}

/// A release on GitHub, as far as the program cares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// (file name, download address).
    pub assets: Vec<(String, String)>,
}

impl Release {
    /// The address of a file of this release (only ever one of this project's own downloads).
    pub fn url(&self, name: &str) -> Option<&str> {
        self.assets.iter().find(|(n, u)| n == name && u.starts_with(DOWNLOAD_PREFIX)).map(|(_, u)| u.as_str())
    }
}

/// The answer of GitHub's "latest release" (it never says a draft or a pre-release).
pub fn parse_release(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let version = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if version.is_empty() || !version.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let assets = v["assets"]
        .as_array()?
        .iter()
        .filter_map(|a| Some((a["name"].as_str()?.to_string(), a["browser_download_url"].as_str()?.to_string())))
        .collect();
    Some(Release { version, assets })
}

pub fn is_newer(current: &str, release: &Release) -> bool {
    crate::setup::compare_versions(current, &release.version) == std::cmp::Ordering::Less
}

/// The installer to download (one installer for both kinds of receiver: the strong model is chosen inside it).
pub const SETUP_NAME: &str = "MaterialMic-Setup.exe";
/// The receiver with strong isolation, downloaded by the installer when asked.
pub const RECEIVER_NAME: &str = "MaterialMic-Receiver.exe";
pub const STRONG_NAME: &str = "MaterialMic-Receiver-Strong.exe";
const DOWNLOADS: &str = "https://github.com/AndrewMBx/MaterialMic/releases/download";

/// `SHA256SUMS.txt` (the output of `sha256sum`): file name to lowercase hex.
pub fn parse_sums(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if let (Some(hash), Some(name)) = (parts.next(), parts.next()) {
            let name = name.trim_start_matches('*');
            if hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
                out.insert(name.to_string(), hash.to_lowercase());
            }
        }
    }
    out
}

pub fn sha256_hex(path: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// `curl.exe`, quietly. Returns what it printed (or `None` if it failed).
#[cfg(windows)]
pub(crate) fn curl(url: &str, out_file: Option<&Path>, max_secs: u32) -> Option<Vec<u8>> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("curl.exe");
    cmd.args(["-L", "--fail", "--silent", "--show-error", "--proto", "=https", "--max-time", &max_secs.to_string()])
        .args(["-H", "Accept: application/vnd.github+json", "-A", concat!("MaterialMic/", env!("CARGO_PKG_VERSION"))]);
    if let Some(f) = out_file {
        cmd.arg("-o").arg(f);
    }
    let out = cmd.arg(url).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).output().ok()?;
    out.status.success().then_some(out.stdout)
}

#[cfg(not(windows))]
fn curl(_url: &str, _out_file: Option<&Path>, _max_secs: u32) -> Option<Vec<u8>> {
    None
}

/// The newest full release, if it is newer than `current`.
pub fn latest(current: &str) -> Result<Option<Release>, String> {
    let body = curl(API_LATEST, None, 20).ok_or("no answer from GitHub")?;
    let text = String::from_utf8_lossy(&body);
    match parse_release(&text) {
        Some(r) if is_newer(current, &r) => Ok(Some(r)),
        Some(_) => Ok(None),
        None => {
            // A repository with no full release yet answers 404 (curl fails above), so this is odd.
            Err("the answer of GitHub was not understood".into())
        }
    }
}

fn work_dir() -> PathBuf {
    std::env::temp_dir().join("MaterialMicUpdate")
}

/// Downloads the installer of `release` and checks it against the release's checksums.
pub fn download(release: &Release) -> Result<PathBuf, String> {
    let name = SETUP_NAME;
    let url = release.url(name).ok_or("the release has no installer")?;
    let sums_url = release.url("SHA256SUMS.txt").ok_or("the release has no checksums")?;
    let dir = work_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let sums = curl(sums_url, None, 30).ok_or("the checksums did not download")?;
    let sums = parse_sums(&String::from_utf8_lossy(&sums));
    let expected = sums.get(name).ok_or("the checksums do not list the installer")?;
    let file = dir.join(name);
    curl(url, Some(&file), 300).ok_or("the installer did not download")?;
    if sha256_hex(&file).as_deref() != Some(expected.as_str()) {
        let _ = std::fs::remove_file(&file);
        return Err("the installer does not match its checksum".into());
    }
    Ok(file)
}

/// Runs the downloaded installer quietly; it closes this program, updates it and opens it again.
#[cfg(windows)]
pub fn apply(setup: &Path, strong: bool) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED: u32 = 0x0000_0008;
    Command::new(setup)
        .args(["/S", "/launch"])
        .args(strong.then_some("/strong"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW | DETACHED)
        .spawn()
        .is_ok()
}

#[cfg(not(windows))]
pub fn apply(_setup: &Path, _strong: bool) -> bool {
    false
}

/// Where the looking and the installing are.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Status {
    /// Nothing has been looked for yet.
    #[default]
    Idle,
    Checking,
    UpToDate,
    /// A newer version exists (its number).
    Available(String),
    /// Downloading it (its number), then it installs.
    Installing(String),
    /// Looking or installing did not work (the number if one was found).
    Failed(Option<String>),
}

/// Where getting the stronger noise removal is (from the audio page).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StrongState {
    #[default]
    Idle,
    /// Downloading it; the receiver reopens when it is ready.
    Working,
    /// It could not be had; the receiver stays as it was.
    Failed,
}

#[derive(Default)]
struct State {
    strong: StrongState,
    status: Status,
    release: Option<Release>,
    look_now: bool,
    install_now: bool,
    last_look: Option<Instant>,
    retry_after: Option<Instant>,
}

#[derive(Default)]
pub struct Updater {
    state: Mutex<State>,
}

impl Updater {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn status(&self) -> Status {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).status.clone()
    }

    pub fn strong_state(&self) -> StrongState {
        self.state.lock().unwrap_or_else(|p| p.into_inner()).strong
    }

    /// The person asked for the stronger noise removal: fetch that receiver, put it in place of this
    /// one and reopen. When anything goes wrong the receiver stays as it is.
    pub fn install_strong(self: &Arc<Self>) {
        {
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            if s.strong == StrongState::Working || crate::denoise::STRONG {
                return;
            }
            s.strong = StrongState::Working;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            // When it worked this receiver is closing: it keeps saying "working" until it is gone.
            if swap_in_strong().is_err() {
                me.state.lock().unwrap_or_else(|p| p.into_inner()).strong = StrongState::Failed;
            }
        });
    }

    /// The person asked to look now.
    pub fn check_now(&self) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if !matches!(s.status, Status::Checking | Status::Installing(_)) {
            s.look_now = true;
        }
    }

    /// The person chose the other channel: what was found no longer counts, look again.
    pub fn channel_changed(&self) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if !matches!(s.status, Status::Installing(_)) {
            s.status = Status::Idle;
            s.release = None;
            s.install_now = false;
            s.look_now = true;
        }
    }

    /// The person asked to install the newer version now.
    pub fn install_now(&self) {
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if matches!(s.status, Status::Available(_) | Status::Failed(Some(_))) && s.release.is_some() {
            s.install_now = true;
            s.retry_after = None;
        }
    }

    /// Starts the helper thread. `mode` is the person's choice, `busy` says whether a phone is
    /// connected (a running update would cut the call), `strong` which installer to take.
    pub fn start(self: &Arc<Self>, current: &'static str, strong: bool, mode: impl Fn() -> Mode + Send + 'static, channel: impl Fn() -> Channel + Send + 'static, busy: impl Fn() -> bool + Send + 'static) {
        let me = self.clone();
        std::thread::spawn(move || {
            let born = Instant::now();
            loop {
                std::thread::sleep(Duration::from_secs(2));
                me.step(current, strong, mode(), channel(), busy(), born);
            }
        });
    }

    fn step(&self, current: &str, strong: bool, mode: Mode, channel: Channel, busy: bool, born: Instant) {
        // Whether to look now.
        let (look, install) = {
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            let due = mode != Mode::Off
                && match s.last_look {
                    None => born.elapsed() >= FIRST_LOOK,
                    Some(at) => at.elapsed() >= EVERY,
                };
            let look = (s.look_now || due) && !matches!(s.status, Status::Installing(_));
            if look {
                s.look_now = false;
                s.last_look = Some(Instant::now());
                s.status = Status::Checking;
            }
            let auto = mode == Mode::Auto && !busy && s.retry_after.map(|t| Instant::now() >= t).unwrap_or(true);
            (look, s.install_now || auto)
        };
        if look {
            let found = newest(current, channel);
            let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
            match found {
                Ok(Some(r)) => {
                    s.status = Status::Available(r.version.clone());
                    s.release = Some(r);
                }
                Ok(None) => {
                    s.status = Status::UpToDate;
                    s.release = None;
                }
                Err(_) => s.status = Status::Failed(None),
            }
        }
        if install {
            let release = {
                let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
                match (&s.status, s.release.clone()) {
                    (Status::Available(_), Some(r)) | (Status::Failed(Some(_)), Some(r)) => {
                        s.install_now = false;
                        s.status = Status::Installing(r.version.clone());
                        Some(r)
                    }
                    _ => {
                        s.install_now = false;
                        None
                    }
                }
            };
            if let Some(r) = release {
                // The receiver itself is swapped in place (no installer, no window); the installer is
                // the way back when that is not possible (a folder that cannot be written, say).
                let done = update_in_place(&r, strong).is_ok() || download(&r).map(|file| apply(&file, strong)).unwrap_or(false);
                let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
                if !done {
                    s.status = Status::Failed(Some(r.version.clone()));
                    s.retry_after = Some(Instant::now() + RETRY);
                }
                // When it worked, the installer closes this program: nothing more to do.
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{"tag_name":"v0.1.2","draft":false,"prerelease":false,"assets":[
      {"name":"MaterialMic-Setup.exe","browser_download_url":"https://github.com/AndrewMBx/MaterialMic/releases/download/v0.1.2/MaterialMic-Setup.exe"},
      {"name":"SHA256SUMS.txt","browser_download_url":"https://github.com/AndrewMBx/MaterialMic/releases/download/v0.1.2/SHA256SUMS.txt"},
      {"name":"MaterialMic-Setup-Strong.exe","browser_download_url":"https://evil.example/MaterialMic-Setup-Strong.exe"}]}"#;

    #[test]
    fn a_release_is_read_from_the_github_answer() {
        let r = parse_release(RELEASE).unwrap();
        assert_eq!(r.version, "0.1.2");
        assert_eq!(r.assets.len(), 3);
        assert!(r.url("MaterialMic-Setup.exe").is_some());
        assert!(r.url("SHA256SUMS.txt").is_some());
        assert!(r.url("nothing.exe").is_none());
    }

    #[test]
    fn only_this_projects_own_downloads_are_followed() {
        let r = parse_release(RELEASE).unwrap();
        assert!(r.url("MaterialMic-Setup-Strong.exe").is_none());
    }

    #[test]
    fn drafts_and_pre_releases_are_not_updates() {
        assert!(parse_release(&RELEASE.replace("\"prerelease\":false", "\"prerelease\":true")).is_none());
        assert!(parse_release(&RELEASE.replace("\"draft\":false", "\"draft\":true")).is_none());
        assert!(parse_release("not json").is_none());
        assert!(parse_release(&RELEASE.replace("v0.1.2", "v0.1.2-rc1")).is_none());
    }

    #[test]
    fn a_test_build_is_offered_when_it_is_another_commit() {
        let text = "build 0123456789abcdef\n";
        let r = parse_nightly(text, "fffffffffffffff").unwrap().unwrap();
        assert_eq!(r.version, "nightly 0123456");
        assert!(r.url(SETUP_NAME).is_some() && r.url(RECEIVER_NAME).is_some() && r.url("SHA256SUMS.txt").is_some());
        assert_eq!(parse_nightly(text, "0123456789abcdef").unwrap(), None);
        assert!(parse_nightly(text, "").unwrap().is_some(), "a local build is told about it");
        assert!(parse_nightly("Not Found", "").is_err());
    }

    #[test]
    fn newer_means_a_bigger_number() {
        let r = parse_release(RELEASE).unwrap();
        assert!(is_newer("0.1.1", &r));
        assert!(is_newer("0.0.99", &r));
        assert!(!is_newer("0.1.2", &r));
        assert!(!is_newer("0.1.10", &r));
        assert!(!is_newer("0.2.0", &r));
        // A tester on a release candidate is told about the release of the same number.
        assert!(is_newer("0.1.2-rc3", &r));
        assert!(!is_newer("0.1.3-rc1", &r));
    }

    #[test]
    fn there_is_one_installer_and_the_strong_receiver_is_a_separate_file() {
        assert_eq!(SETUP_NAME, "MaterialMic-Setup.exe");
        assert_eq!(STRONG_NAME, "MaterialMic-Receiver-Strong.exe");
        assert_eq!(RECEIVER_NAME, "MaterialMic-Receiver.exe");
    }

    #[test]
    fn the_checksums_are_read() {
        let a = "a".repeat(64);
        let b = "B".repeat(64);
        let text = format!("{a}  MaterialMic-Setup.exe\n{b} *MaterialMic.apk\nnot a line\nshort  x\n");
        let m = parse_sums(&text);
        assert_eq!(m.get("MaterialMic-Setup.exe"), Some(&a));
        assert_eq!(m.get("MaterialMic.apk"), Some(&"b".repeat(64)));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn a_file_is_checked_against_its_checksum() {
        let dir = std::env::temp_dir().join(format!("mm-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f.bin");
        std::fs::write(&file, b"abc").unwrap();
        // sha256("abc")
        assert_eq!(sha256_hex(&file).unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(sha256_hex(&dir.join("missing")).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_choice_made_in_the_installer_is_taken_once() {
        let dir = std::env::temp_dir().join(format!("mm-choice-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(take_installer_choice(&dir), None);
        write_installer_choice(&dir, Mode::Auto);
        assert_eq!(take_installer_choice(&dir), Some(Mode::Auto));
        assert_eq!(take_installer_choice(&dir), None, "the file is gone once it is taken");
        write_installer_choice(&dir, Mode::Notify);
        assert_eq!(take_installer_choice(&dir), Some(Mode::Notify));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn modes_go_to_and_from_their_place_in_a_list() {
        for m in [Mode::Off, Mode::Notify, Mode::Auto] {
            assert_eq!(Mode::from_index(m.index()), m);
        }
        assert_eq!(Mode::default(), Mode::Notify);
    }

    #[test]
    fn looking_and_installing_follow_the_chosen_mode() {
        // Nothing can be reached here, so every look fails; what matters is when it looks.
        let u = Updater::default();
        let born = Instant::now();
        u.step("0.0.1", false, Mode::Off, Channel::Stable, false, born);
        assert_eq!(u.status(), Status::Idle, "off never looks by itself");
        u.step("0.0.1", false, Mode::Notify, Channel::Stable, false, born);
        assert_eq!(u.status(), Status::Idle, "not before the first wait is over");
        u.check_now();
        u.step("0.0.1", false, Mode::Off, Channel::Stable, false, born);
        assert!(matches!(u.status(), Status::Failed(None)), "asking looks even when it is off");
    }
}

/// Where the downloaded receiver waits and where the one it replaces is kept until the next start.
fn strong_paths(exe: &Path) -> (PathBuf, PathBuf) {
    (exe.with_extension("new"), exe.with_extension("old"))
}

/// Removes the leftovers of a swap (the old file is busy until the receiver that was replaced ends).
pub fn clean_swap_leftovers() {
    if let Ok(exe) = std::env::current_exe() {
        let (new, old) = strong_paths(&exe);
        let _ = std::fs::remove_file(new);
        let _ = std::fs::remove_file(old);
    }
}

/// Puts `new` where this program is (a running program can be renamed, not overwritten), leaving the
/// old file next to it for the next start to remove. Undone if anything fails.
fn swap_exe(new: &Path) -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (_, old) = strong_paths(&exe);
    let _ = std::fs::remove_file(&old);
    if let Err(e) = std::fs::rename(&exe, &old) {
        let _ = std::fs::remove_file(new);
        return Err(e.to_string());
    }
    if let Err(e) = std::fs::rename(new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        let _ = std::fs::remove_file(new);
        return Err(e.to_string());
    }
    Ok(exe)
}

/// Downloads the receiver with strong isolation, swaps it in, starts it and closes this one.
fn swap_in_strong() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (new, _) = strong_paths(&exe);
    let _ = std::fs::remove_file(&new);
    download_strong(&new)?;
    let exe = swap_exe(&new)?;
    restart(&exe, None, true, false)
}

/// Updates without the installer: takes this release's receiver (the kind that runs now), checks it
/// against the release's checksums, swaps it in, starts it (in the tray) and closes this one.
pub fn update_in_place(release: &Release, strong: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let (new, _) = strong_paths(&exe);
    let _ = std::fs::remove_file(&new);
    let name = if strong { STRONG_NAME } else { RECEIVER_NAME };
    let sums = curl(release.url("SHA256SUMS.txt").ok_or("the release has no checksums")?, None, 30).ok_or("the checksums did not download")?;
    let expected = parse_sums(&String::from_utf8_lossy(&sums)).get(name).cloned().ok_or("the checksums do not list the receiver")?;
    curl(release.url(name).ok_or("the release has no receiver")?, Some(&new), 600).ok_or("the receiver did not download")?;
    if sha256_hex(&new).as_deref() != Some(expected.as_str()) {
        let _ = std::fs::remove_file(&new);
        return Err("the receiver does not match its checksum".into());
    }
    let exe = swap_exe(&new)?;
    // A test build has no number of its own: the installed list keeps the one it has.
    let number = Some(release.version.as_str()).filter(|v| !v.starts_with("nightly"));
    restart(&exe, number, strong, true)
}

#[cfg(windows)]
fn restart(exe: &Path, version: Option<&str>, strong: bool, quiet: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const DETACHED: u32 = 0x0000_0008;
    crate::setup_os::note_swapped(version, strong);
    Command::new(exe)
        .args(["--after", &std::process::id().to_string()])
        .args(quiet.then_some("--minimized"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(DETACHED)
        .spawn()
        .map_err(|e| e.to_string())?;
    crate::winshell::quit_running_instance();
    Ok(())
}

#[cfg(not(windows))]
fn restart(_exe: &Path, _version: Option<&str>, _strong: bool, _quiet: bool) -> Result<(), String> {
    Err("only on Windows".into())
}

/// Downloads the receiver with strong isolation that belongs to this installer's version, checks it
/// against the checksums of the same release, and leaves it at `dest`. A test build (the installer of
/// a nightly) has no release of its own, so the nightly one is tried next.
/// Set by the installer when the strong receiver was asked for but could not be had.
pub static STRONG_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn download_strong(dest: &Path) -> Result<(), String> {
    let tags = [format!("v{}", env!("CARGO_PKG_VERSION")), "nightly".to_string()];
    let mut why = String::from("no release has it");
    for tag in &tags {
        let Some(sums) = curl(&format!("{DOWNLOADS}/{tag}/SHA256SUMS.txt"), None, 30) else { continue };
        let sums = parse_sums(&String::from_utf8_lossy(&sums));
        let Some(expected) = sums.get(STRONG_NAME) else { continue };
        if curl(&format!("{DOWNLOADS}/{tag}/{STRONG_NAME}"), Some(dest), 600).is_none() {
            why = "the download did not finish".into();
            continue;
        }
        if sha256_hex(dest).as_deref() == Some(expected.as_str()) {
            return Ok(());
        }
        let _ = std::fs::remove_file(dest);
        why = "the file does not match its checksum".into();
    }
    Err(why)
}
