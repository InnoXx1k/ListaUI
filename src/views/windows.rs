//! Pictures of open windows: above the bar and while switching with Alt+Tab.

use super::{Action, Look, State, View};
use crate::graphics::{Align, Area, Font, area};
use crate::windows_list::Window;

const EDGE: f32 = 10.0;
const HEADER: f32 = 30.0;

/// Appears above the button of the windows. `space` is the size of the screen.
pub fn preview(windows: &[Window], space: (f32, f32)) -> View {
    const ALONE: f32 = 262.0;
    let (columns, width) = match windows.len() {
        1 => (1, ALONE),
        count => grid(count, space),
    };
    let mut view = tiles(windows, columns, width);
    for (index, window) in windows.iter().enumerate() {
        let tile = tile(index, columns, width);
        let place = area(tile.right - 31.0, tile.top + 3.0, 26.0, 26.0);
        let close = Action::CloseWindow(window.hwnd);
        view.button(place, "\u{E711}", Font::SmallSymbol, false, close);
    }
    view
}

fn tile(index: usize, columns: usize, width: f32) -> Area {
    let height = tile_height(width);
    let left = EDGE + (index % columns) as f32 * width;
    let top = EDGE + (index / columns) as f32 * height;
    area(left + 3.0, top + 3.0, width - 6.0, height - 6.0)
}

fn tile_height(width: f32) -> f32 {
    HEADER + picture_height(width) + 14.0
}

fn tiles(windows: &[Window], columns: usize, width: f32) -> View {
    let rows = windows.len().div_ceil(columns);
    let mut view = View {
        width: 2.0 * EDGE + columns as f32 * width,
        height: 2.0 * EDGE + rows as f32 * tile_height(width),
        ..Default::default()
    };
    for (index, window) in windows.iter().enumerate() {
        let tile = tile(index, columns, width);
        view.add(tile, Look::Hover, Some(Action::ShowWindow(window.hwnd)));
        let inner = width - 20.0;
        let place = area(tile.left + 7.0, tile.top + 2.0, inner - 28.0, 26.0);
        heading(&mut view, window, place);
        let top = tile.top + HEADER;
        let place = area(tile.left + 7.0, top, inner, picture_height(width));
        picture(&mut view, window, place);
    }
    view
}

/// All windows, `space` is the size of the screen.
pub fn switcher(windows: &[Window], state: &State, space: (f32, f32)) -> View {
    let (columns, width) = grid(windows.len(), space);
    let mut view = tiles(windows, columns, width);
    let selected = tile(state.selected, columns, width);
    view.add(selected, Look::Outline, None);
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
        rows * tile_height(*size) < height * 0.85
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
            assert!(rows * tile_height(width) < 864.0, "{count}");
        }
    }
}
