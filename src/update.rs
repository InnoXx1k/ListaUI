//! New versions from the releases on GitHub.
//!
//! The installer from the release is downloaded, checked and started. It closes
//! the bar, replaces it and starts it again.

use crate::http;
use crate::lang::{fill, t};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows::core::{Error, Result};

const LATEST: &str = "https://api.github.com/repos/InnoXx1k/ListaUI/releases/latest";
const INSTALLER: &str = "ListaUI-setup.exe";
const BETWEEN_CHECKS: Duration = Duration::from_secs(24 * 60 * 60);
/// Right after signing in, the computer is often still offline.
const AFTER_FAILURE: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, PartialEq, Debug)]
pub enum Update {
    /// Nobody asked for new versions yet.
    Unknown,
    Checking,
    UpToDate,
    Failed(String),
    Ready(Download),
    /// Only an installed bar can be replaced.
    NotInstalled,
}

/// The installer of a new version, which waits for the user.
#[derive(Clone, PartialEq, Debug)]
pub struct Download {
    pub version: String,
    installer: PathBuf,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    /// Such as "sha256:0a1b…", computed by GitHub.
    digest: String,
}

pub struct Updates {
    update: Arc<Mutex<Update>>,
    checked: Option<Instant>,
}

impl Updates {
    pub fn new() -> Self {
        Self {
            update: Arc::new(Mutex::new(Update::Unknown)),
            checked: None,
        }
    }

    /// Looks for a new version when it is time to.
    pub fn check(&mut self) {
        let wait = match self.get() {
            Update::Checking | Update::Ready(_) | Update::NotInstalled => return,
            Update::Failed(_) => AFTER_FAILURE,
            Update::Unknown | Update::UpToDate => BETWEEN_CHECKS,
        };
        if self.checked.is_some_and(|checked| checked.elapsed() < wait) {
            return;
        }
        self.checked = Some(Instant::now());
        *self.update.lock().unwrap() = Update::Checking;
        let shared = self.update.clone();
        std::thread::spawn(move || {
            let found = find().unwrap_or_else(|error| Update::Failed(error.message()));
            *shared.lock().unwrap() = found;
        });
    }

    pub fn get(&self) -> Update {
        self.update.lock().unwrap().clone()
    }
}

fn find() -> Result<Update> {
    // The installer puts the uninstaller next to the program.
    let program = std::env::current_exe()?;
    if !program.with_file_name("uninstall.exe").exists() {
        return Ok(Update::NotInstalled);
    }
    let release: Release = serde_json::from_slice(&http::get(LATEST)?)
        .map_err(|error| fail(fill(t("Nečekaná odpověď GitHubu: {}"), &[&error])))?;
    if version(&release.tag_name) <= version(env!("CARGO_PKG_VERSION")) {
        return Ok(Update::UpToDate);
    }
    let asset = release.assets.iter().find(|asset| asset.name == INSTALLER);
    let asset = asset.ok_or_else(|| fail(t("Vydání nemá instalaci").into()))?;
    let installer = http::get(&asset.browser_download_url)?;
    if asset.digest != format!("sha256:{}", sha256(&installer)?) {
        return Err(fail(t("Stažená aktualizace je poškozená").into()));
    }
    let path = std::env::temp_dir().join(INSTALLER);
    std::fs::write(&path, installer)?;
    Ok(Update::Ready(Download {
        version: release.tag_name.trim_start_matches('v').to_string(),
        installer: path,
    }))
}

impl Download {
    pub fn install(&self) -> Result<()> {
        std::process::Command::new(&self.installer)
            .arg("/S")
            .spawn()?;
        Ok(())
    }
}

fn fail(text: String) -> Error {
    Error::new(E_FAIL, text)
}

/// "v0.10.2" as numbers, because as text it would be before "v0.9".
fn version(text: &str) -> Vec<u32> {
    let parts = text.trim_start_matches('v').split('.');
    parts.map(|part| part.parse().unwrap_or(0)).collect()
}

fn sha256(bytes: &[u8]) -> Result<String> {
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut hash) }.ok()?;
    Ok(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_as_numbers() {
        assert!(version("v0.10.0") > version("0.9.3"));
        assert!(version("v0.0.4") <= version("0.0.4"));
    }

    #[test]
    fn hashes_like_github() {
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(sha256(b"abc").unwrap(), expected);
    }
}
