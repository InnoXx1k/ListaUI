//! What happens after a crash: a second small process waits for the end of the
//! bar and starts it again. The reason is kept for the report.

use crate::http::encode;
use crate::lang::{fill, t};
use crate::{settings, show_error, system};
use serde::{Deserialize, Serialize};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
use windows::Win32::System::Threading::*;
use windows::core::Result;

pub const EXIT_CODE: i32 = 101;
/// Windows ends programs with this one when the user signs out.
const SIGNED_OUT: u32 = 0x4001_0004;
const WATCH: &str = "--watch";
const FILE: &str = "crash.json";
/// A bar that keeps crashing right after the start is left alone.
const MOST_CRASHES: u32 = 3;
const QUICKLY: Duration = Duration::from_secs(60);
const ISSUES: &str = "https://github.com/InnoXx1k/ListaUI/issues/new";

#[derive(Default, Serialize, Deserialize)]
struct Crash {
    reason: String,
    /// How many of them came shortly after the start, one after another.
    count: u32,
    /// The user has not been told yet.
    new: bool,
}

/// Number of the process to watch, when this one was started for that.
pub fn watched(arguments: &mut impl Iterator<Item = String>) -> Option<u32> {
    if arguments.next()? != WATCH {
        return None;
    }
    arguments.next()?.parse().ok()
}

pub fn start_watching() -> Result<()> {
    Command::new(std::env::current_exe()?)
        .args([WATCH, &std::process::id().to_string()])
        .creation_flags(CREATE_NO_WINDOW.0)
        .spawn()?;
    Ok(())
}

pub fn remember(reason: &str) {
    let mut crash = settings::load::<Crash>(FILE).unwrap_or_default();
    crash.reason = reason.into();
    // There is nobody to tell when even this does not work.
    let _ = settings::save(FILE, &crash);
}

/// Waits until the bar ends and starts it again, unless it was meant to end.
pub fn watch(process: u32) {
    let started = Instant::now();
    let Some(code) = wait(process) else {
        return;
    };
    if code == 0 || code == SIGNED_OUT {
        return;
    }
    let mut crash = settings::load::<Crash>(FILE).unwrap_or_default();
    if crash.reason.is_empty() {
        crash.reason = format!("exit code {code:#X}");
    }
    let quickly = started.elapsed() < QUICKLY;
    crash.count = if quickly { crash.count + 1 } else { 1 };
    crash.new = true;
    let gives_up = crash.count >= MOST_CRASHES;
    if gives_up {
        crash.count = 0;
    }
    let reason = crash.reason.clone();
    let saved = settings::save(FILE, &crash);
    let program = std::env::current_exe();
    if !gives_up
        && saved.is_ok()
        && program.is_ok_and(|program| Command::new(program).spawn().is_ok())
    {
        return;
    }
    system::restore_windows();
    show_error(&fill(t("ListaUI opakovaně padá: {}"), &[&reason]));
}

/// Returns how the process ended.
fn wait(process: u32) -> Option<u32> {
    let rights = PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION;
    unsafe {
        let handle = OpenProcess(rights, false, process).ok()?;
        WaitForSingleObject(handle, INFINITE);
        let mut code = 0;
        let result = GetExitCodeProcess(handle, &mut code);
        let _ = CloseHandle(handle);
        result.ok().map(|()| code)
    }
}

/// True once after a crash.
pub fn is_new() -> Result<bool> {
    let mut crash: Crash = settings::load(FILE)?;
    let new = std::mem::take(&mut crash.new);
    if new {
        settings::save(FILE, &crash)?;
    }
    Ok(new)
}

/// Page on GitHub with everything filled in; the user sends it, or not.
pub fn report() -> Result<String> {
    let crash: Crash = settings::load(FILE)?;
    let reason = without_name(&crash.reason, &system::user_name());
    let mut body = format!(
        "{}\n\n\n---\nListaUI {}\nWindows {}\n",
        t("Co se stalo a co jsi předtím dělal(a)?"),
        env!("CARGO_PKG_VERSION"),
        build(),
    );
    if !reason.is_empty() {
        body += &format!("```\n{reason}\n```\n");
    }
    Ok(format!("{ISSUES}?body={}", encode(&body)))
}

/// Paths contain the name of the user, which is nobody's business.
fn without_name(text: &str, name: &str) -> String {
    text.replace(name, "***")
}

fn build() -> String {
    let mut version = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // Never fails according to its documentation.
    let _ = unsafe { windows::Wdk::System::SystemServices::RtlGetVersion(&mut version) };
    let OSVERSIONINFOW {
        dwMajorVersion: major,
        dwBuildNumber: build,
        ..
    } = version;
    format!("{major}.{build}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_it_was_started_for() {
        let run = |arguments: &[&str]| watched(&mut arguments.iter().map(|one| one.to_string()));
        assert_eq!(run(&["--watch", "42"]), Some(42));
        assert_eq!(run(&[]), None);
        assert_eq!(run(&["else"]), None);
    }

    #[test]
    fn reports_hide_the_user() {
        let text = without_name("C:\\Users\\Jana\\a.rs", "Jana");
        assert_eq!(text, "C:\\Users\\***\\a.rs");
    }
}
