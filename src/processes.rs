//! Which programs use the most of the computer.

use crate::gpu::Shares;
use crate::settings::Meter;
use crate::windows_list;
use std::collections::HashMap;
use std::time::Instant;
use windows::Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation};
use windows::Win32::Foundation::STATUS_INFO_LENGTH_MISMATCH;
use windows::Win32::System::WindowsProgramming::SYSTEM_PROCESS_INFORMATION;
use windows::core::Result;

/// How many programs are listed.
const MOST: usize = 6;

#[derive(Clone, PartialEq, Debug)]
pub struct Usage {
    pub name: String,
    /// Empty for parts of Windows, which have no file to take an icon from.
    pub path: String,
    /// Percent, or bytes for memory, or bytes per second for the disk.
    pub value: f32,
    /// 0 to 1, for the bar under the name.
    pub share: f32,
}

struct Process {
    id: u32,
    name: String,
    /// Time on the processor in units of 100 ns.
    busy: i64,
    memory: i64,
    /// Everything read and written since the start.
    transferred: i64,
}

#[derive(Default)]
pub struct Processes {
    /// Busy time and transferred bytes at the last reading.
    before: HashMap<u32, (i64, i64)>,
    read_at: Option<Instant>,
}

impl Processes {
    /// Differences need two readings, so the first one shows nothing
    /// for the processor and the disk.
    pub fn top(&mut self, meter: Meter, graphics: &Shares) -> Result<Vec<Usage>> {
        let processes = read()?;
        let now = Instant::now();
        let passed = self.read_at.replace(now).map(|before| now - before);
        let seconds = passed.map_or(1.0, |passed| passed.as_secs_f32());
        let threads = std::thread::available_parallelism()?.get() as f32;

        // One program often runs as many processes.
        let mut programs: HashMap<&str, (f32, u32)> = HashMap::new();
        for process in &processes {
            let before = self.before.get(&process.id);
            let (busy, transferred) = before
                .copied()
                .unwrap_or((process.busy, process.transferred));
            let value = match meter {
                Meter::Processor => {
                    (process.busy - busy).max(0) as f32 / 1e7 / seconds / threads * 100.0
                }
                Meter::Memory => process.memory as f32,
                Meter::Graphics => graphics.get(&process.id).copied().unwrap_or(0.0),
                Meter::Disk | Meter::Download => {
                    (process.transferred - transferred).max(0) as f32 / seconds
                }
            };
            let program = programs.entry(&process.name).or_insert((0.0, process.id));
            program.0 += value;
        }
        let mut programs: Vec<(&str, f32, u32)> = programs
            .into_iter()
            .map(|(name, (value, id))| (name, value, id))
            .filter(|(_, value, _)| *value > 0.05)
            .collect();
        programs.sort_by(|a, b| b.1.total_cmp(&a.1));
        let most = programs.first().map_or(1.0, |program| program.1);
        let top = programs.into_iter().take(MOST);
        let top = top.map(|(name, value, id)| Usage {
            name: name.trim_end_matches(".exe").to_string(),
            path: windows_list::process_path(id).unwrap_or_default(),
            value,
            share: value / most,
        });
        let top = top.collect();
        self.before = processes
            .iter()
            .map(|process| (process.id, (process.busy, process.transferred)))
            .collect();
        Ok(top)
    }
}

/// All processes in one call, including those that cannot be opened.
/// The layout of the reserved parts has stayed the same since Windows Vista.
fn read() -> Result<Vec<Process>> {
    // u64 keeps the records aligned.
    let mut buffer = vec![0u64; 128 * 1024];
    loop {
        let size = (buffer.len() * 8) as u32;
        let start = buffer.as_mut_ptr() as *mut _;
        let mut needed = 0;
        let status =
            unsafe { NtQuerySystemInformation(SystemProcessInformation, start, size, &mut needed) };
        if status != STATUS_INFO_LENGTH_MISMATCH {
            status.ok()?;
            break;
        }
        buffer = vec![0; buffer.len() * 2];
    }

    let mut processes = Vec::new();
    let mut offset = 0;
    loop {
        let record =
            unsafe { &*(buffer.as_ptr().byte_add(offset) as *const SYSTEM_PROCESS_INFORMATION) };
        let number =
            |at: usize| i64::from_le_bytes(record.Reserved1[at..at + 8].try_into().unwrap());
        // The process with number 0 stands for the idle time.
        if record.UniqueProcessId.0 as usize != 0 {
            let name = &record.ImageName;
            let letters =
                unsafe { std::slice::from_raw_parts(name.Buffer.0, name.Length as usize / 2) };
            processes.push(Process {
                id: record.UniqueProcessId.0 as u32,
                name: String::from_utf16_lossy(letters),
                busy: number(32) + number(40),
                memory: number(0),
                transferred: record.Reserved7[3] + record.Reserved7[4],
            });
        }
        if record.NextEntryOffset == 0 {
            return Ok(processes);
        }
        offset += record.NextEntryOffset as usize;
    }
}
