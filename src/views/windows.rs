//! Pictures of open windows: above the bar and while switching with Alt+Tab.

use super::{Action, Look, State, View};
use crate::graphics::{Align, Area, Font, area};
use crate::windows_list::Window;

const EDGE: f32 = 10.0;
const HEADER: f32 = 30.0;

/// Appears above the button of the window.
pub fn preview(window: &Window) -> View {
    const WIDTH: f32 = 256.0;
    const PICTURE: f32 = 142.0;
    let mut view = View {
        width: WIDTH,
        height: EDGE + HEADER + PICTURE + EDGE,
        ..Default::default()
    };
    let show = Some(Action::ShowWindow(window.hwnd));
    let all = area(4.0, 4.0, WIDTH - 8.0, view.height - 8.0);
    view.add(all, Look::Hover, show);
    let inner = WIDTH - 2.0 * EDGE;
    heading(&mut view, window, area(EDGE, 6.0, inner - 32.0, HEADER));
    let place = area(WIDTH - EDGE - 26.0, 8.0, 26.0, 26.0);
    let close = Action::CloseWindow(window.hwnd);
    view.button(place, "\u{E711}", Font::SmallSymbol, false, close);
    picture(&mut view, window, area(EDGE, EDGE + HEADER, inner, PICTURE));
    view
}

/// All windows, `space` is the size of the screen.
pub fn switcher(windows: &[Window], state: &State, space: (f32, f32)) -> View {
    let (columns, width) = grid(windows.len(), space);
    let height = HEADER + picture_height(width) + 14.0;
    let rows = windows.len().div_ceil(columns);
    let mut view = View {
        width: 2.0 * EDGE + columns as f32 * width,
        height: 2.0 * EDGE + rows as f32 * height,
        ..Default::default()
    };
    for (index, window) in windows.iter().enumerate() {
        let left = EDGE + (index % columns) as f32 * width;
        let top = EDGE + (index / columns) as f32 * height;
        let tile = area(left + 3.0, top + 3.0, width - 6.0, height - 6.0);
        view.add(tile, Look::Hover, Some(Action::ShowWindow(window.hwnd)));
        if index == state.selected {
            view.add(tile, Look::Outline, None);
        }
        let inner = width - 20.0;
        heading(&mut view, window, area(left + 10.0, top + 5.0, inner, 26.0));
        let place = area(
            left + 10.0,
            top + HEADER + 3.0,
            inner,
            picture_height(width),
        );
        picture(&mut view, window, place);
    }
    view
}

/// Columns and their width, so that all the windows fit on the screen.
fn grid(count: usize, (width, height): (f32, f32)) -> (usize, f32) {
    let sizes = [250.0, 210.0, 170.0, 130.0, 100.0];
    let columns = |size: f32| {
        (((width * 0.9) / size) as usize)
            .clamp(1, 7)
            .min(count.max(1))
    };
    let fits = |size: &f32| {
        let rows = count.div_ceil(columns(*size)) as f32;
        rows * (HEADER + picture_height(*size) + 14.0) < height * 0.85
    };
    let size = sizes.into_iter().find(fits).unwrap_or(sizes[4]);
    (columns(size), size)
}

fn picture_height(width: f32) -> f32 {
    ((width - 20.0) * 0.6).round()
}

fn heading(view: &mut View, window: &Window, place: Area) {
    let middle = (place.top + place.bottom) / 2.0;
    let icon = area(place.left + 2.0, middle - 8.0, 16.0, 16.0);
    view.icon(icon, &window.path, &window.title);
    let width = place.right - place.left - 26.0;
    let text = area(place.left + 26.0, middle - 11.0, width, 22.0);
    let style = (Font::Normal, Align::Left);
    view.text(text, &window.title, style, 1.0);
}

fn picture(view: &mut View, window: &Window, place: Area) {
    // Windows keeps no picture of a minimized window.
    if window.minimized {
        view.add(place, Look::Card, None);
        let (x, y) = (
            (place.left + place.right) / 2.0,
            (place.top + place.bottom) / 2.0,
        );
        let icon = area(x - 20.0, y - 20.0, 40.0, 40.0);
        view.icon(icon, &window.path, &window.title);
    } else {
        view.add(place, Look::Window(window.hwnd), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_windows_still_fit() {
        for count in 1..60 {
            let (columns, width) = grid(count, (1536.0, 864.0));
            let rows = count.div_ceil(columns) as f32;
            assert!(columns as f32 * width < 1536.0);
            assert!(
                rows * (HEADER + picture_height(width) + 14.0) < 864.0,
                "{count}"
            );
        }
    }
}
