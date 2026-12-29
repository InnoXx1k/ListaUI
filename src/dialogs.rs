//! Windows dialogs for choosing files. They block their thread, so each runs
//! on its own and the main loop asks for the answer.

use crate::apps::{App, text};
use crate::lang::t;
use std::sync::{Arc, Mutex};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

#[derive(Clone, PartialEq, Debug)]
pub enum Question {
    PhotoFolder,
    SaveTheme,
    OpenTheme,
    SaveAll,
    OpenAll,
    /// Own icon of the program.
    Picture(App),
}

#[derive(Default)]
pub struct Dialogs(Arc<Mutex<Vec<(Question, String)>>>);

impl Dialogs {
    pub fn ask(&self, question: Question) {
        let answers = self.0.clone();
        std::thread::spawn(move || {
            // Closing the dialog is also an answer, there is nothing to do then.
            if let Ok(path) = show(&question) {
                answers.lock().unwrap().push((question, path));
            }
        });
    }

    pub fn answers(&self) -> Vec<(Question, String)> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

fn show(question: &Question) -> Result<String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let dialog: IFileDialog = match question {
            Question::SaveTheme | Question::SaveAll => {
                let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?;
                dialog.cast()?
            }
            _ => {
                let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
                dialog.cast()?
            }
        };
        if *question == Question::PhotoFolder {
            dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
        } else if matches!(question, Question::Picture(_)) {
            let name = HSTRING::from(t("Obrázky"));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: w!("*.png;*.ico;*.jpg;*.jpeg;*.webp;*.bmp;*.gif"),
            }])?;
        } else if matches!(question, Question::SaveAll | Question::OpenAll) {
            let name = HSTRING::from(t("Záloha ListaUI"));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: w!("*.listazaloha"),
            }])?;
            dialog.SetDefaultExtension(w!("listazaloha"))?;
        } else {
            let name = HSTRING::from(t("Vzhled ListaUI"));
            dialog.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(name.as_ptr()),
                pszSpec: w!("*.listaui"),
            }])?;
            dialog.SetDefaultExtension(w!("listaui"))?;
        }
        if *question == Question::SaveTheme {
            dialog.SetFileName(&HSTRING::from(t("Můj vzhled")))?;
        }
        if *question == Question::SaveAll {
            dialog.SetFileName(&HSTRING::from(t("Moje ListaUI")))?;
        }
        dialog.Show(None)?;
        text(dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?)
    }
}
