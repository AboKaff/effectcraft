//! Where things live on the computer, and installing a downloaded build.
//!
//! Install folder: %LOCALAPPDATA%\Programs\EffectCraft Abdullah (no administrator needed, and the
//! official EffectCraft in Program Files is left alone). The updater keeps its state there too.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

use crate::net::BuildInfo;

pub const APP_EXE: &str = "effectcraft.exe";
pub const UPDATER_EXE: &str = "effectcraft-updater.exe";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub installed: Option<String>,
    pub info: Option<BuildInfo>,
    pub autostart: bool,
    /// A release the user chose "Later" for: background checks don't show it again.
    pub later: Option<String>,
}

pub fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("EffectCraft Abdullah")
}

fn state_path() -> PathBuf {
    install_dir().join("updater-state.json")
}

pub fn load() -> State {
    fs::read_to_string(state_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(s: &State) {
    let _ = fs::create_dir_all(install_dir());
    if let Ok(j) = serde_json::to_string_pretty(s) {
        let _ = fs::write(state_path(), j);
    }
}

/// EffectCraft's settings folder, where installed ScriptUI panels go.
fn panels_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("EffectCraft").join("Scripts").join("ScriptUI Panels"))
}

/// EffectCraft's Scripts folder: scripts there are in File ▸ Scripts and take keyboard shortcuts.
fn scripts_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("EffectCraft").join("Scripts"))
}

/// Copy the build's scripts (`Scripts/<folder>/*.jsx` in the install folder, such as Ease Lab's
/// shortcut scripts) into EffectCraft's Scripts folder, replacing only files that differ. Runs
/// after each install and when the updater starts, so a build unpacked by an older updater, which
/// left them in the install folder, still gets them.
pub fn sync_scripts() {
    let (src, Some(dest)) = (install_dir().join("Scripts"), scripts_dir()) else { return };
    let mut files = Vec::new();
    collect(&src, &mut files);
    for f in files {
        let Ok(rel) = f.strip_prefix(&src) else { continue };
        let to = dest.join(rel);
        if fs::read(&f).ok() != fs::read(&to).ok() {
            let _ = put(&f, &to);
        }
    }
}

/// Leftovers of the last update (`*.old`, renamed because they were running).
pub fn clean_old() {
    if let Ok(rd) = fs::read_dir(install_dir()) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "old") {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

pub fn sha256_file(p: &Path) -> Result<String, String> {
    let mut f = fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = std::io::Read::read(&mut f, &mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The checksum SHA256SUMS.txt lists for `name`.
pub fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        let (h, n) = (it.next()?, it.next()?);
        (n.trim_start_matches('*') == name).then(|| h.to_ascii_lowercase())
    })
}

/// Replace `dest` with `src`, renaming a file in use out of the way first (Windows lets a
/// running program be renamed, not overwritten).
fn put(src: &Path, dest: &Path) -> Result<(), String> {
    if let Some(d) = dest.parent() {
        fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    if dest.exists() && fs::remove_file(dest).is_err() {
        let old = dest.with_extension(format!("{}.old", dest.extension().and_then(|e| e.to_str()).unwrap_or("")));
        let _ = fs::remove_file(&old);
        fs::rename(dest, &old).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    fs::copy(src, dest).map(|_| ()).map_err(|e| format!("{}: {e}", dest.display()))
}

/// Unpack the verified zip into the install folder; panels go to EffectCraft's panels folder.
pub fn unpack(zip_path: &Path) -> Result<(), String> {
    let dir = install_dir();
    let staging = dir.with_extension("staging");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    let file = fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    zip.extract(&staging).map_err(|e| e.to_string())?;

    let mut files = Vec::new();
    collect(&staging, &mut files);
    for f in files {
        let rel = f.strip_prefix(&staging).map_err(|e| e.to_string())?;
        let dest = match rel.components().next() {
            Some(c) if c.as_os_str() == "ScriptUI Panels" => match panels_dir() {
                Some(p) => p.join(rel.strip_prefix("ScriptUI Panels").unwrap_or(rel)),
                None => continue,
            },
            _ => dir.join(rel),
        };
        put(&f, &dest)?;
    }
    let _ = fs::remove_dir_all(&staging);
    sync_scripts();
    Ok(())
}

fn collect(d: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() { collect(&p, out) } else { out.push(p) }
        }
    }
}

pub fn app_path() -> PathBuf {
    install_dir().join(APP_EXE)
}

pub fn launch_app() -> Result<(), String> {
    std::process::Command::new(app_path()).current_dir(install_dir()).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
fn hidden(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd
}

/// Whether any effectcraft.exe is running.
pub fn app_running() -> bool {
    let out = hidden(std::process::Command::new("tasklist").args(["/FI", "IMAGENAME eq effectcraft.exe", "/NH"])).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("effectcraft.exe")).unwrap_or(false)
}

pub fn close_app() {
    let _ = hidden(std::process::Command::new("taskkill").args(["/IM", "effectcraft.exe", "/T"])).status();
}

/// PowerShell with the script passed as UTF-16 base64, so Arabic names survive.
fn powershell(script: &str) -> Result<(), String> {
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let ok = hidden(std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &base64(&utf16)]))
        .status()
        .map_err(|e| e.to_string())?;
    if ok.success() { Ok(()) } else { Err("powershell failed".into()) }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                s.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Start menu shortcuts for EffectCraft and the updater.
pub fn shortcuts() -> Result<(), String> {
    let dir = install_dir();
    let q = |p: &Path| p.display().to_string().replace('\'', "''");
    let script = format!(
        "$s = New-Object -ComObject WScript.Shell; $m = [Environment]::GetFolderPath('Programs');\
         $a = $s.CreateShortcut(\"$m\\EffectCraft (Abdullah).lnk\"); $a.TargetPath = '{app}'; $a.WorkingDirectory = '{dir}'; $a.Save();\
         $b = $s.CreateShortcut(\"$m\\محدّث EffectCraft.lnk\"); $b.TargetPath = '{upd}'; $b.WorkingDirectory = '{dir}'; $b.Save();\
         $c = $s.CreateShortcut(\"$m\\ملاحظات تطوير EffectCraft.lnk\"); $c.TargetPath = '{upd}'; $c.Arguments = '--notes'; $c.WorkingDirectory = '{dir}'; $c.Save()",
        app = q(&dir.join(APP_EXE)),
        upd = q(&dir.join(UPDATER_EXE)),
        dir = q(&dir)
    );
    powershell(&script)
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "EffectCraftAbdullahUpdater";

/// Check at Windows sign-in (`--background`: the window opens only when an update is ready).
pub fn set_autostart(on: bool) -> Result<(), String> {
    let mut cmd = std::process::Command::new("reg");
    if on {
        let exe = install_dir().join(UPDATER_EXE);
        cmd.args(["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &format!("\"{}\" --background", exe.display()), "/f"]);
    } else {
        cmd.args(["delete", RUN_KEY, "/v", RUN_NAME, "/f"]);
    }
    let st = hidden(&mut cmd).status().map_err(|e| e.to_string())?;
    if st.success() || !on { Ok(()) } else { Err("reg failed".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_found_by_name() {
        let s = "ABC123  effectcraft-abdullah-windows-x86_64.zip\ndef456 *effectcraft-updater.exe\n";
        assert_eq!(expected_sum(s, "effectcraft-updater.exe").as_deref(), Some("def456"));
        assert_eq!(expected_sum(s, "effectcraft-abdullah-windows-x86_64.zip").as_deref(), Some("abc123"));
        assert_eq!(expected_sum(s, "other.zip"), None);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn unpack_places_files_and_panels() {
        let tmp = std::env::temp_dir().join(format!("ecu-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        // SAFETY of the test: env changes are process-wide; this is the only test touching them.
        unsafe {
            std::env::set_var("LOCALAPPDATA", tmp.join("local"));
            std::env::set_var("APPDATA", tmp.join("roaming"));
        }
        let zp = tmp.join("b.zip");
        {
            let mut w = zip::ZipWriter::new(fs::File::create(&zp).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("effectcraft.exe", o).unwrap();
            std::io::Write::write_all(&mut w, b"new").unwrap();
            w.start_file("ScriptUI Panels/Ease Lab.jsx", o).unwrap();
            std::io::Write::write_all(&mut w, b"panel").unwrap();
            w.start_file("Scripts/Ease Lab/Apply.jsx", o).unwrap();
            std::io::Write::write_all(&mut w, b"apply").unwrap();
            w.finish().unwrap();
        }
        fs::create_dir_all(install_dir()).unwrap();
        fs::write(app_path(), b"old").unwrap();
        unpack(&zp).unwrap();
        assert_eq!(fs::read(app_path()).unwrap(), b"new");
        let panel = tmp.join("roaming/EffectCraft/Scripts/ScriptUI Panels/Ease Lab.jsx");
        assert_eq!(fs::read(panel).unwrap(), b"panel");
        let script = tmp.join("roaming/EffectCraft/Scripts/Ease Lab/Apply.jsx");
        assert_eq!(fs::read(script).unwrap(), b"apply", "scripts reach File ▸ Scripts");
        let _ = fs::remove_dir_all(&tmp);
    }
}
