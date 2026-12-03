//! What GitHub says: the newest official EffectCraft release, the newest personal build, and the
//! state of the build workflow. Public endpoints, no sign-in.

use serde::Deserialize;
use std::io::Read;
use std::time::Duration;

pub const OFFICIAL: &str = "storytold/effectcraft";
pub const FORK: &str = "AboKaff/effectcraft";
pub const WORKFLOW: &str = "personal-build.yml";
pub const ZIP: &str = "effectcraft-abdullah-windows-x86_64.zip";
const UA: &str = concat!("EffectCraft-Abdullah-Updater/", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
pub struct BuildInfo {
    pub upstream: String,
    pub release: String,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub personal: Vec<String>,
    /// Personal changes the official release may now have on its own (personal/upstream-watch.tsv).
    #[serde(default)]
    pub overlap: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Build {
    pub tag: String,
    pub page: String,
    pub zip_url: String,
    pub sums_url: String,
    pub info: Option<BuildInfo>,
    /// NOTES.md of that build (development notes).
    pub notes: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    Running,
    Failed { url: String },
    Done,
}

#[derive(Clone, Debug, Default)]
pub struct Remote {
    pub official: Option<String>,
    pub build: Option<Build>,
    pub run: Option<Run>,
    pub error: Option<String>,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(60)).user_agent(UA).build()
}

fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let r = agent().get(url).set("Accept", "application/vnd.github+json").call().map_err(describe)?;
    r.into_json::<T>().map_err(|e| e.to_string())
}

fn describe(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(403 | 429, _) => "GitHub rate limit, try again in a while".into(),
        ureq::Error::Status(404, _) => "not found (404)".into(),
        ureq::Error::Status(c, _) => format!("HTTP {c}"),
        ureq::Error::Transport(t) => t.to_string(),
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}
#[derive(Deserialize)]
struct Runs {
    workflow_runs: Vec<RunJson>,
}
#[derive(Deserialize)]
struct RunJson {
    status: String,
    conclusion: Option<String>,
    html_url: String,
}

/// Ask GitHub everything at once. A failing part leaves its field empty and notes the error.
pub fn check() -> Remote {
    let mut out = Remote::default();
    match get_json::<Release>(&format!("https://api.github.com/repos/{OFFICIAL}/releases/latest")) {
        Ok(r) => out.official = Some(r.tag_name),
        Err(e) => out.error = Some(e),
    }
    match get_json::<Release>(&format!("https://api.github.com/repos/{FORK}/releases/latest")) {
        Ok(r) => {
            let url = |n: &str| r.assets.iter().find(|a| a.name == n).map(|a| a.browser_download_url.clone());
            if let (Some(zip_url), Some(sums_url)) = (url(ZIP), url("SHA256SUMS.txt")) {
                let info = url("build.json").and_then(|u| get_json::<BuildInfo>(&u).ok());
                let notes = url("NOTES.md").and_then(|u| text(&u).ok());
                out.build = Some(Build { tag: r.tag_name, page: r.html_url, zip_url, sums_url, info, notes });
            }
        }
        Err(e) if e.contains("404") => {} // no personal build yet
        Err(e) => out.error = out.error.or(Some(e)),
    }
    if let Ok(r) = get_json::<Runs>(&format!("https://api.github.com/repos/{FORK}/actions/workflows/{WORKFLOW}/runs?per_page=1")) {
        out.run = r.workflow_runs.into_iter().next().map(|w| match (w.status.as_str(), w.conclusion.as_deref()) {
            ("completed", Some("failure" | "timed_out" | "startup_failure")) => Run::Failed { url: w.html_url },
            ("completed", _) => Run::Done,
            _ => Run::Running,
        });
    }
    out
}

pub fn text(url: &str) -> Result<String, String> {
    agent().get(url).call().map_err(describe)?.into_string().map_err(|e| e.to_string())
}

/// Stream `url` into `dest`, reporting (done, total) bytes.
pub fn download(url: &str, dest: &std::path::Path, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
    let r = agent().get(url).call().map_err(describe)?;
    let total: u64 = r.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut reader = r.into_reader();
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        std::io::Write::write_all(&mut file, &buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    Ok(())
}

/// `v0.26.0` → (0, 26, 0); anything after the third number is ignored.
pub fn version(tag: &str) -> Option<(u64, u64, u64)> {
    let core = tag.trim_start_matches('v').split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(version("v0.26.0") > version("v0.9.9"));
        assert_eq!(version("v0.26.0-abdullah.1a2b3c4"), version("v0.26.0"));
        assert_eq!(version("nonsense"), None);
    }
}
