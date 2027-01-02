//! Reads the screen around the pointer, for the glass that bends it and for
//! the pointer that must be seen on everything. Nothing is kept.
//!
//! Windows makes the reader wait for the next frame, so it has its own thread
//! and the pointer never waits for it.

use super::bitmap::Bitmap;
use super::canvas::Behind;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::*;
use windows::core::Result;

/// Between two looks while the screen there changes.
const BETWEEN: Duration = Duration::from_millis(50);
/// The same when nothing there has changed for a while.
const RESTING: Duration = Duration::from_millis(200);
const WHILE: Duration = Duration::from_millis(600);

#[derive(Default)]
struct Shared {
    /// What should be read. None while nobody needs it.
    wanted: Mutex<Option<RECT>>,
    changed: Condvar,
    seen: Mutex<Behind>,
}

pub struct Reader(Arc<Shared>);

impl Reader {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        let for_thread = shared.clone();
        std::thread::spawn(move || read(&for_thread));
        Self(shared)
    }

    /// Reads the `large` area, unless what it reads now has the `small` one.
    pub fn want_with(&self, small: RECT, large: RECT) {
        let mut wanted = self.0.wanted.lock().unwrap();
        let has = wanted.is_some_and(|area| {
            area.left <= small.left
                && area.top <= small.top
                && area.right >= small.right
                && area.bottom >= small.bottom
        });
        if !has {
            *wanted = Some(large);
            self.0.changed.notify_one();
        }
    }

    pub fn rest(&self) {
        *self.0.wanted.lock().unwrap() = None;
    }

    pub fn seen(&self) -> MutexGuard<'_, Behind> {
        self.0.seen.lock().unwrap()
    }
}

fn read(shared: &Shared) -> ! {
    let mut last = None;
    let mut moving = Instant::now();
    let mut bitmap: Option<Bitmap> = None;
    loop {
        let area = {
            let mut wanted = shared.wanted.lock().unwrap();
            if *wanted == last {
                let pause = if moving.elapsed() < WHILE {
                    BETWEEN
                } else {
                    RESTING
                };
                wanted = shared.changed.wait_timeout(wanted, pause).unwrap().0;
            }
            while wanted.is_none() {
                // What was there is old by then.
                *shared.seen.lock().unwrap() = Behind::default();
                wanted = shared.changed.wait(wanted).unwrap();
            }
            wanted.unwrap()
        };
        let other = last != Some(area);
        last = Some(area);
        // Fails while the lock screen or a permission prompt is shown.
        match copy(&mut bitmap, area) {
            Ok(pixels) => {
                let mut seen = shared.seen.lock().unwrap();
                if other || seen.pixels != pixels {
                    if !other {
                        moving = Instant::now();
                    }
                    *seen = Behind {
                        pixels,
                        left: area.left,
                        top: area.top,
                        width: (area.right - area.left) as usize,
                        version: seen.version + 1,
                    };
                }
            }
            Err(_) => std::thread::sleep(RESTING),
        }
    }
}

fn copy(bitmap: &mut Option<Bitmap>, area: RECT) -> Result<Vec<[u8; 4]>> {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let size = (width as usize, height as usize);
    if bitmap.as_ref().map(|one| (one.width, one.height)) != Some(size) {
        *bitmap = Some(Bitmap::new(size.0, size.1)?);
    }
    let bitmap = bitmap.as_mut().expect("it was made just now");
    unsafe {
        let screen = GetDC(None);
        let (x, y) = (area.left, area.top);
        let done = BitBlt(bitmap.dc, 0, 0, width, height, Some(screen), x, y, SRCCOPY);
        ReleaseDC(None, screen);
        done?;
    }
    Ok(bitmap.pixels().to_vec())
}
