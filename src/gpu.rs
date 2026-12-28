//! Load of the graphics card, from the counters that Task Manager uses.

use std::collections::HashMap;
use windows::Win32::System::Performance::*;
use windows::core::{PCWSTR, w};

/// Percent by process number.
pub type Shares = HashMap<u32, f32>;

pub struct Gpu {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl Gpu {
    /// None when Windows has no such counters, for example without a driver.
    pub fn open() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        let mut counter = PDH_HCOUNTER::default();
        let path = w!("\\GPU Engine(*)\\Utilization Percentage");
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 {
                return None;
            }
            // From now on the query closes itself.
            let mut gpu = Self { query, counter };
            if PdhAddEnglishCounterW(query, path, 0, &mut counter) != 0 {
                return None;
            }
            gpu.counter = counter;
            PdhCollectQueryData(query);
            Some(gpu)
        }
    }

    /// Load of the whole card and of each program since the last reading.
    pub fn read(&mut self) -> (u8, Shares) {
        // Cards have several engines; the busiest one says how busy the card is.
        let mut engines: HashMap<String, f32> = HashMap::new();
        let mut processes: HashMap<u32, f32> = HashMap::new();
        for (name, value) in self.values() {
            // Such as "pid_1234_luid_0x0_0xA1B2_phys_0_eng_3_engtype_3D".
            let Some((process, engine)) = split(&name) else {
                continue;
            };
            *engines.entry(engine.to_string()).or_default() += value;
            let share = processes.entry(process).or_default();
            *share = share.max(value);
        }
        let busiest = engines.into_values().fold(0.0, f32::max);
        (busiest.min(100.0).round() as u8, processes)
    }

    fn values(&self) -> Vec<(String, f32)> {
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut size, mut count) = (0, 0);
            let format = PDH_FMT_DOUBLE;
            let read = PdhGetFormattedCounterArrayW;
            if read(self.counter, format, &mut size, &mut count, None) != PDH_MORE_DATA {
                return Vec::new();
            }
            // The names are stored behind the items, so the size is in bytes.
            let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut items =
                vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item)];
            let start = Some(items.as_mut_ptr());
            if read(self.counter, format, &mut size, &mut count, start) != 0 {
                return Vec::new();
            }
            items[..count as usize]
                .iter()
                .filter(|item| item.FmtValue.CStatus == 0)
                .map(|item| {
                    let name = item.szName.to_string().unwrap_or_default();
                    (name, item.FmtValue.Anonymous.doubleValue as f32)
                })
                .collect()
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

fn split(name: &str) -> Option<(u32, &str)> {
    let (process, engine) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((process.parse().ok()?, engine))
}

#[cfg(test)]
mod tests {
    #[test]
    fn splits_the_name_of_a_counter() {
        let name = "pid_1234_luid_0x0_0xA1B2_phys_0_eng_3_engtype_3D";
        let engine = "luid_0x0_0xA1B2_phys_0_eng_3_engtype_3D";
        assert_eq!(super::split(name), Some((1234, engine)));
    }
}
