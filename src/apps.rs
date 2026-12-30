//! Installed programs and recently opened files for the Start panel.

use crate::lang::t;
use crate::{custom, system};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::Win32::UI::Shell::*;
use windows::core::{Error, HSTRING, Interface, PWSTR, Result, w};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    /// Opens the program and also gives its icon.
    pub path: String,
    /// File of a classic program, empty for apps from the Store.
    #[serde(default)]
    pub exe: String,
    /// Programs behind one button of the bar; empty for a single program.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub apps: Vec<App>,
}

impl App {
    /// AppUserModelID, by which Windows tells programs apart.
    pub fn id(&self) -> Option<&str> {
        self.path.strip_prefix(APPS_FOLDER)
    }

    /// Number zero is the first group.
    pub fn new_group(number: usize, first: App) -> Self {
        Self {
            name: t("Skupina").into(),
            path: format!("{GROUP}{number}"),
            exe: String::new(),
            apps: vec![first],
        }
    }

    pub fn is_group(&self) -> bool {
        self.path.starts_with(GROUP)
    }

    /// Opens the files in this program.
    pub fn open_files(&self, files: &[String]) -> Result<()> {
        if !self.exe.is_empty() {
            system::open_in(&self.exe, files);
            return Ok(());
        }
        let id = HSTRING::from(self.id().unwrap_or(&self.path));
        unsafe {
            let manager: IApplicationActivationManager =
                CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            for file in files {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None)?;
                let items: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item)?;
                manager.ActivateForFile(&id, &items, w!("open"))?;
            }
        }
        Ok(())
    }

    /// Whether a window of this owner belongs to the program.
    pub fn owns(&self, owner: &Owner, installed: &[App]) -> bool {
        let has_id = |app: &App| {
            app.id()
                .is_some_and(|id| id.eq_ignore_ascii_case(&owner.id))
        };
        // A program in a group has its own button while it runs.
        !self.is_group() && has_id(self)
            || self.path.eq_ignore_ascii_case(&owner.path)
            // Several programs can share one file, such as apps made from web pages.
            || self.exe.eq_ignore_ascii_case(&owner.path) && !installed.iter().any(has_id)
    }
}

const GROUP: &str = "group:";
pub const APPS_FOLDER: &str = "shell:AppsFolder\\";

/// Who a window belongs to.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Owner {
    /// File of the program, or its place in the folder of apps.
    pub path: String,
    /// AppUserModelID; empty when Windows does not know it.
    pub id: String,
}

#[derive(Clone, PartialEq, Default)]
pub struct Installed {
    pub apps: Arc<Vec<App>>,
    /// Why the list could not be read.
    pub error: Option<String>,
}

/// The list takes a while to read, so it fills in the background.
#[derive(Default)]
pub struct Apps(Arc<Mutex<Installed>>);

impl Apps {
    pub fn get(&self) -> Installed {
        self.0.lock().unwrap().clone()
    }

    /// Reads the list again, programs come and go.
    pub fn refresh(&self) {
        let list = self.0.clone();
        std::thread::spawn(move || {
            let start = std::time::Instant::now();
            let result = installed();
            let found = result.as_ref().map(Vec::len);
            crate::trace::write(&format!("list of apps {found:?} in {:?}", start.elapsed()));
            let mut list = list.lock().unwrap();
            list.error = result.as_ref().err().map(|error| error.message());
            if let Ok(apps) = result {
                list.apps = Arc::new(apps);
            }
        });
    }
}

/// The same folder that Windows shows in its own Start.
fn installed() -> Result<Vec<App>> {
    let mut apps = Vec::new();
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut next = [None];
        while items.Next(&mut next, None).is_ok()
            && let Some(item) = next[0].take()
        {
            let details: IShellItem2 = item.cast()?;
            let id = text(item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)?)?;
            let exe = if id == "Microsoft.Windows.Explorer" {
                // Leads to a virtual folder, but its windows belong to this file.
                explorer()?
            } else {
                // Missing for apps from the Store.
                details
                    .GetString(&PKEY_Link_TargetParsingPath)
                    .and_then(text)
                    .unwrap_or_default()
            };
            let path = format!("{APPS_FOLDER}{id}");
            let name = text(item.GetDisplayName(SIGDN_NORMALDISPLAY)?)?;
            apps.push(App {
                name: custom::name(&path).unwrap_or(name),
                path,
                exe,
                apps: Vec::new(),
            });
        }
    }
    apps.sort_by_key(|app| plain(&app.name));
    Ok(apps)
}

fn explorer() -> Result<String> {
    let folder = unsafe { SHGetKnownFolderPath(&FOLDERID_Windows, KF_FLAG_DEFAULT, None)? };
    Ok(format!("{}\\explorer.exe", text(folder)?))
}

pub fn text(text: PWSTR) -> Result<String> {
    unsafe {
        let copy = text.to_string();
        CoTaskMemFree(Some(text.0 as *const _));
        Ok(copy?)
    }
}

/// Files that Windows remembers as recently opened, newest first.
pub fn recent_files() -> Result<Vec<App>> {
    let folder = std::env::var_os("APPDATA")
        .ok_or_else(|| Error::new(E_FAIL, t("Chybí proměnná APPDATA")))?;
    let folder = PathBuf::from(folder).join("Microsoft\\Windows\\Recent");
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        // Folders are there too; their links have no other extension.
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        if path.extension().is_some_and(|extension| extension == "lnk") && name.contains('.') {
            files.push((
                entry.metadata()?.modified()?,
                App {
                    name: name.into_owned(),
                    path: path.to_string_lossy().into_owned(),
                    exe: String::new(),
                    apps: Vec::new(),
                },
            ));
        }
    }
    files.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
    Ok(files.into_iter().take(4).map(|(_, file)| file).collect())
}

/// Programs whose name contains the text; those starting with it go first.
pub fn search<'a>(apps: &'a [App], text: &str) -> Vec<&'a App> {
    let text = plain(text.trim());
    let mut found: Vec<&App> = apps
        .iter()
        .filter(|app| plain(&app.name).contains(&text))
        .collect();
    found.sort_by_key(|app| !plain(&app.name).starts_with(&text));
    found
}

/// Lower case without Czech accents, so "pocasi" finds "Počasí".
pub fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|letter| match letter {
            'á' => 'a',
            'č' => 'c',
            'ď' => 'd',
            'é' | 'ě' => 'e',
            'í' => 'i',
            'ň' => 'n',
            'ó' => 'o',
            'ř' => 'r',
            'š' => 's',
            'ť' => 't',
            'ú' | 'ů' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_ignores_accents_and_prefers_beginnings() {
        let app = |name: &str| App {
            name: name.into(),
            path: String::new(),
            exe: String::new(),
            apps: Vec::new(),
        };
        let apps = [app("Mapy a počasí"), app("Počasí"), app("Kalkulačka")];
        let names: Vec<&str> = search(&apps, "pocasi")
            .iter()
            .map(|app| app.name.as_str())
            .collect();
        assert_eq!(names, ["Počasí", "Mapy a počasí"]);
    }
}
