//! Files dragged by the mouse: into our windows and out of them.

use crate::clipboard;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;
use windows::core::{HSTRING, Ref, Result, implement};

/// What is happening over one of our windows, in screen pixels.
#[derive(Clone, Debug)]
pub enum Event {
    Over(HWND, (i32, i32)),
    Left,
    Dropped(HWND, (i32, i32), Vec<String>),
}

thread_local! {
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
}

/// Windows calls us in the middle of other work, so the main loop reads the
/// events later.
pub fn events() -> Vec<Event> {
    EVENTS.take()
}

fn tell(event: Event) {
    EVENTS.with_borrow_mut(|events| {
        // Only the last place matters.
        if matches!(
            (events.last(), &event),
            (Some(Event::Over(..)), Event::Over(..))
        ) {
            events.pop();
        }
        events.push(event);
    });
}

/// Lets the user drop files on the window.
pub fn accept(window: HWND) -> Result<()> {
    let target: IDropTarget = Target {
        window: window.0 as isize,
        takes: Default::default(),
    }
    .into();
    unsafe { RegisterDragDrop(window, &target) }
}

pub fn refuse(window: HWND) {
    // Fails only if the window has never accepted anything.
    let _ = unsafe { RevokeDragDrop(window) };
}

#[implement(IDropTarget)]
struct Target {
    /// Handle of the window; the library wants types for all threads.
    window: isize,
    /// The dragged thing contains files.
    takes: AtomicBool,
}

impl Target {
    fn window(&self) -> HWND {
        HWND(self.window as _)
    }

    /// Files are never moved, only opened or remembered.
    fn answer(&self, allowed: *mut DROPEFFECT) {
        unsafe {
            *allowed = match self.takes.load(Relaxed) {
                true if (*allowed).contains(DROPEFFECT_LINK) => DROPEFFECT_LINK,
                true => *allowed & DROPEFFECT_COPY,
                false => DROPEFFECT_NONE,
            }
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let format = files_format();
        let data = data.ok()?;
        let takes = unsafe { data.QueryGetData(&format) }.is_ok();
        self.takes.store(takes, Relaxed);
        self.DragOver(Default::default(), point, effect)
    }

    fn DragOver(
        &self,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        if self.takes.load(Relaxed) {
            tell(Event::Over(self.window(), (point.x, point.y)));
        }
        self.answer(effect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        tell(Event::Left);
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        point: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        tell(Event::Left);
        if self.takes.load(Relaxed) {
            unsafe {
                let mut medium = data.ok()?.GetData(&files_format())?;
                let files = clipboard::files(HDROP(medium.u.hGlobal.0));
                ReleaseStgMedium(&mut medium);
                tell(Event::Dropped(self.window(), (point.x, point.y), files));
            }
        }
        self.answer(effect);
        Ok(())
    }
}

fn files_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
        ..Default::default()
    }
}

/// Starts dragging a file out and waits until the user drops it.
pub fn drag_out(window: HWND, path: &str) -> Result<()> {
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        let effects = DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK;
        SHDoDragDrop(Some(window), &data, None, effects)?;
    }
    Ok(())
}
