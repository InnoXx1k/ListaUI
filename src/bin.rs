//! The recycle bin of Windows. Reading and emptying can take long, so it
//! happens on its own thread.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, PCWSTR, Result};

pub const FOLDER: &str = "shell:RecycleBinFolder";
const PAUSE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Content {
    pub files: u64,
    pub bytes: u64,
}

enum Command {
    Empty,
    Add(Vec<String>),
}

pub struct Bin {
    content: Arc<Mutex<Content>>,
    /// Why the last command did not work.
    error: Arc<Mutex<Option<String>>>,
    commands: Sender<Command>,
}

impl Bin {
    pub fn start() -> Self {
        let (content, error) = (Arc::default(), Arc::default());
        let (commands, received) = channel();
        let bin = Self {
            content,
            error,
            commands,
        };
        let (content, error) = (bin.content.clone(), bin.error.clone());
        std::thread::spawn(move || work(&content, &error, &received));
        bin
    }

    pub fn get(&self) -> Content {
        *self.content.lock().unwrap()
    }

    pub fn take_error(&self) -> Option<String> {
        self.error.lock().unwrap().take()
    }

    /// Deletes what is in it for good.
    pub fn empty(&self) {
        self.send(Command::Empty);
    }

    /// Moves the files into it.
    pub fn add(&self, files: Vec<String>) {
        self.send(Command::Add(files));
    }

    fn send(&self, command: Command) {
        self.commands
            .send(command)
            .expect("the thread runs as long as the bar");
    }
}

fn work(content: &Mutex<Content>, error: &Mutex<Option<String>>, commands: &Receiver<Command>) {
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .expect("a new thread has no other mode");
    loop {
        // A computer without the bin shows it as empty.
        *content.lock().unwrap() = read().unwrap_or_default();
        let result = match commands.recv_timeout(PAUSE) {
            Ok(Command::Empty) => empty(),
            Ok(Command::Add(files)) => add(&files),
            Err(RecvTimeoutError::Timeout) => Ok(()),
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if let Err(failure) = result {
            *error.lock().unwrap() = Some(failure.message());
        }
    }
}

fn read() -> Result<Content> {
    let mut info = SHQUERYRBINFO {
        cbSize: size_of::<SHQUERYRBINFO>() as u32,
        ..Default::default()
    };
    unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info)? };
    Ok(Content {
        files: info.i64NumItems as u64,
        bytes: info.i64Size as u64,
    })
}

fn empty() -> Result<()> {
    // The user has already confirmed it in our panel.
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION) }
}

fn add(files: &[String]) -> Result<()> {
    unsafe {
        let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        // Asks before it deletes something that does not fit into the bin.
        work.SetOperationFlags(FOF_ALLOWUNDO | FOF_WANTNUKEWARNING)?;
        for file in files {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None)?;
            work.DeleteItem(&item, None)?;
        }
        work.PerformOperations()
    }
}
