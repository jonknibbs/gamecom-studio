//! Is there a newer version? The editor asks GitHub for the project's latest release: at
//! start, at most once a day, unless the person turned it off (Help › Check for updates at
//! start), and whenever they choose Help › Check for updates.
//!
//! It asks with `curl`, which comes with Windows 10 and later, macOS and Linux, so the editor
//! carries no HTTP or TLS code of its own. The ask runs on a thread of its own and the window
//! never waits for it. Nothing is sent but the request itself (the user agent names the
//! editor and its version); nothing is downloaded but the release's description.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The project's latest release, as GitHub's API describes it.
pub const LATEST: &str = "https://api.github.com/repos/jonknibbs/gc-complete-studio/releases/latest";

/// The releases' page, for when the latest one names no page of its own.
pub const RELEASES: &str = "https://github.com/jonknibbs/gc-complete-studio/releases";

/// How long after a check the next one at start waits (seconds).
pub const DAY: u64 = 24 * 60 * 60;

/// A release: its version (without the tag's `v`) and its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub url: String,
}

/// The release in GitHub's answer for the latest release (a JSON object with `tag_name` and
/// `html_url`). Drafts and pre-releases aren't offered.
pub fn parse_latest(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = v["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix('v').unwrap_or(tag).to_owned();
    parts(&version)?;
    let url = v["html_url"].as_str().filter(|u| u.starts_with("https://")).unwrap_or(RELEASES).to_owned();
    Some(Release { version, url })
}

/// A version's numbers: `0.2.0` is (0, 2, 0). A missing number counts as 0; anything after a
/// `-` or `+` (a pre-release, build data) is left off.
fn parts(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut n = core.split('.').map(|p| p.parse::<u64>());
    let major = n.next()?.ok()?;
    let minor = n.next().unwrap_or(Ok(0)).ok()?;
    let patch = n.next().unwrap_or(Ok(0)).ok()?;
    if n.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Whether `latest` is newer than `running`.
pub fn is_newer(latest: &str, running: &str) -> bool {
    match (parts(latest), parts(running)) {
        (Some(l), Some(r)) => l > r,
        _ => false,
    }
}

/// What a check found: a newer release, none (this is the latest), or why it couldn't tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    Newer(Release),
    Latest,
    Failed(String),
}

/// What a check found, from what was fetched, for the version running.
pub fn judge(fetched: Result<String, String>, running: &str) -> Found {
    match fetched {
        Err(e) => Found::Failed(e),
        Ok(json) => match parse_latest(&json) {
            Some(r) if is_newer(&r.version, running) => Found::Newer(r),
            Some(_) => Found::Latest,
            None => Found::Failed("GitHub's answer didn't name a release.".into()),
        },
    }
}

/// Fetch `url` with curl: its body, or why not.
pub fn fetch(url: &str) -> Result<String, String> {
    let mut c = std::process::Command::new("curl");
    c.args(["--silent", "--show-error", "--fail", "--location", "--max-time", "15"])
        .args(["--header", "Accept: application/vnd.github+json"])
        .args(["--user-agent", concat!("gcstudio/", env!("CARGO_PKG_VERSION"))])
        .arg(url)
        .stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up
    }
    let out = c.output().map_err(|e| format!("Couldn't run curl: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("curl: ").to_owned();
        return Err(if err.is_empty() { "The check didn't get an answer.".into() } else { err });
    }
    String::from_utf8(out.stdout).map_err(|_| "GitHub's answer wasn't text.".into())
}

/// What does the fetching: `fetch` of `LATEST`, or a test's stand-in.
pub type Fetcher = std::sync::Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

/// The fetcher the editor uses.
pub fn github() -> Fetcher {
    std::sync::Arc::new(|| fetch(LATEST))
}

/// A check under way on its own thread; `manual` when the person asked for it (they hear
/// the answer whatever it is; a check at start speaks only of a newer version).
pub struct Check {
    rx: Receiver<Found>,
    pub manual: bool,
}

impl Check {
    /// Start one. `wake` is called when it has an answer (to repaint the window).
    pub fn start(fetcher: Fetcher, manual: bool, wake: impl Fn() + Send + 'static) -> Check {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(judge(fetcher(), env!("CARGO_PKG_VERSION")));
            wake();
        });
        Check { rx, manual }
    }

    /// Its answer, once there is one.
    pub fn poll(&self) -> Option<Found> {
        match self.rx.try_recv() {
            Ok(f) => Some(f),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Found::Failed("The check stopped.".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.10.0", "0.9.3"), "numbers, not text");
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0"));
        assert!(!is_newer("0.2.0-beta", "0.2.0"), "a pre-release counts as its version");
        assert!(!is_newer("nonsense", "0.1.0"));
        assert!(!is_newer("1.2.3.4", "0.1.0"));
    }

    #[test]
    fn reads_githubs_latest_release() {
        let json = r#"{"tag_name": "v0.2.0", "html_url": "https://github.com/jonknibbs/gc-complete-studio/releases/tag/v0.2.0", "draft": false, "prerelease": false, "name": "GC COMplete Studio 0.2.0"}"#;
        let r = parse_latest(json).unwrap();
        assert_eq!(r.version, "0.2.0");
        assert!(r.url.ends_with("/tag/v0.2.0"));
        // No page, or one that isn't https: the releases' page.
        assert_eq!(parse_latest(r#"{"tag_name": "0.3.1"}"#).unwrap(), Release { version: "0.3.1".into(), url: RELEASES.into() });
        assert_eq!(parse_latest(r#"{"tag_name": "v0.3.1", "html_url": "file:///c:/x"}"#).unwrap().url, RELEASES);
        assert_eq!(parse_latest(r#"{"tag_name": "v0.3.0", "prerelease": true}"#), None);
        assert_eq!(parse_latest(r#"{"message": "Not Found"}"#), None);
        assert_eq!(parse_latest("<html>"), None);
    }

    #[test]
    fn judges_what_was_fetched() {
        let release = |tag: &str| Ok(format!(r#"{{"tag_name": "{tag}", "html_url": "https://example.com/r"}}"#));
        assert_eq!(judge(release("v0.2.0"), "0.1.0"), Found::Newer(Release { version: "0.2.0".into(), url: "https://example.com/r".into() }));
        assert_eq!(judge(release("v0.1.0"), "0.1.0"), Found::Latest);
        assert_eq!(judge(release("v0.1.0"), "0.2.0"), Found::Latest, "a build newer than the latest release");
        assert_eq!(judge(Err("offline".into()), "0.1.0"), Found::Failed("offline".into()));
        assert!(matches!(judge(Ok("{}".into()), "0.1.0"), Found::Failed(_)));
    }

    #[test]
    fn a_check_answers_from_its_thread() {
        let check = Check::start(std::sync::Arc::new(|| Ok(r#"{"tag_name": "v99.0.0"}"#.into())), true, || {});
        let found = loop {
            if let Some(f) = check.poll() {
                break f;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(matches!(found, Found::Newer(r) if r.version == "99.0.0"));
    }
}
