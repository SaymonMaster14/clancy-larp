//! Updates: DISABLED in this fork. Upstream's check downloaded a release and installed it
//! over the launcher's folder; here the folders around the launcher are our build folders
//! (`F:\JOGOS\larp-*`), which an upstream release must never overwrite. [`latest`] therefore
//! never reaches the network and [`install`] always fails; the version helpers stay for the
//! header and the tests.

use std::path::{Path, PathBuf};

use crate::paths::{LAUNCHER_EXE, RELEASE_DOWNLOAD, Root};

/// A release's version as numbers (`v1.5.6` or `1.5.6`).
#[allow(dead_code)] // kept (and tested) though nothing here checks releases any more
pub fn version_of(text: &str) -> Option<(u32, u32, u32)> {
    let t = text.trim().trim_start_matches('v');
    let mut p = t.split('.');
    let a = p.next()?.parse().ok()?;
    let b = p.next()?.parse().ok()?;
    let c = p.next()?.parse().ok()?;
    p.next().is_none().then_some((a, b, c))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: (u32, u32, u32),
    pub tag: String,
}

#[allow(dead_code)] // kept (and tested) though nothing here installs releases any more
impl Release {
    pub fn version_text(&self) -> String {
        format!("{}.{}.{}", self.version.0, self.version.1, self.version.2)
    }
    pub fn name(&self) -> String {
        format!("Clancy-{}.zip", self.version_text())
    }
    pub fn zip_url(&self) -> String {
        format!("{RELEASE_DOWNLOAD}/{}/{}", self.tag, self.name())
    }
}

#[allow(dead_code)]
pub fn release_of_tag(tag: &str) -> Option<Release> {
    Some(Release { version: version_of(tag)?, tag: tag.trim().to_owned() })
}

/// The latest release: always `None` in this fork (no network call). Updates are done by
/// hand from the fork's page, never by overwriting a build folder from here.
#[allow(dead_code)] // kept as the (refusing) entry point the old callers used
pub fn latest() -> anyhow::Result<Option<Release>> {
    Ok(None)
}

/// The `tag_name` of a release's JSON (kept for the tests; the fork never fetches one).
#[allow(dead_code)]
fn tag_in_json(json: &str) -> Option<String> {
    let at = json.find("\"tag_name\"")? + "\"tag_name\"".len();
    let rest = json[at..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_owned())
}

/// What the installation is doing, for the window.
pub type Progress = std::sync::Arc<std::sync::Mutex<String>>;

/// Installing a release over a folder: refused in this fork, unconditionally (see the
/// module note). Kept as a function so every old caller fails loudly instead of copying
/// anything; nothing is downloaded, renamed or robocopied.
#[allow(dead_code)] // kept as the (refusing) entry point the old callers used
pub fn install(_root: &Root, _release: &Release, _progress: &Progress) -> anyhow::Result<()> {
    anyhow::bail!("updates are disabled in this fork (build folders are never overwritten from here)")
}

pub fn old_path(exe: &Path) -> PathBuf {
    let mut s = exe.as_os_str().to_owned();
    s.push(".old");
    PathBuf::from(s)
}

/// At the start: what an update left (the previous launcher renamed) and what the PowerShell
/// launcher's folders kept after updates (they only add files), which antivirus programs flag.
pub fn tidy(root: &Root) {
    let me = root.dir.join(LAUNCHER_EXE);
    let _ = std::fs::remove_file(old_path(&me));
    if root.packaged && me.is_file() {
        for leftover in ["launcher.ps1", "install-deps.ps1", "install-deps.cmd"] {
            let _ = std::fs::remove_file(root.dir.join(leftover));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_tags() {
        assert_eq!(version_of("v1.5.6"), Some((1, 5, 6)));
        assert_eq!(version_of("1.10.0"), Some((1, 10, 0)));
        assert_eq!(version_of("v2026.12.06.1"), None);
        assert!(version_of("v1.5.6").unwrap() > version_of("1.5.5").unwrap());
        let r = release_of_tag("v1.5.6").unwrap();
        assert_eq!(r.zip_url(), "https://github.com/ka1qux/clancy-larp/releases/download/v1.5.6/Clancy-1.5.6.zip");
        assert_eq!(tag_in_json(r#"{"url":"x","tag_name": "v1.5.6","name":"y"}"#).as_deref(), Some("v1.5.6"));
    }
}
