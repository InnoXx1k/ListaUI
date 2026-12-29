//! History of the clipboard: list on the left, chosen entry on the right.

use super::home::ago;
use super::{Action, Filter, Look, Picture, State, View};
use crate::apps::plain;
use crate::clipboard::{Content, Entry};
use crate::graphics::{Align, Area, Color, Font, area, rgba};
use crate::lang::{fill, t};
use crate::model::Model;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const WIDTH: f32 = 720.0;
const HEIGHT: f32 = 500.0;
const EDGE: f32 = 14.0;
const LIST: f32 = 400.0;
const ROW: f32 = 50.0;
const ROWS: usize = 7;
const PREVIEW: Area = area(
    EDGE + LIST + 14.0,
    66.0,
    WIDTH - LIST - 2.0 * EDGE - 14.0,
    388.0,
);

pub fn clipboard(model: &Model, state: &State, filter: Filter) -> View {
    let mut view = View {
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    let place = area(EDGE, EDGE, LIST, 40.0);
    view.input(place, &state.input, t("Hledat, co jsi kopíroval"));
    let filters = [
        (Filter::All, t("Vše")),
        (Filter::Pictures, t("Obrázky")),
        (Filter::Texts, t("Texty")),
        (Filter::Files, t("Soubory")),
    ];
    let tabs = filters.map(|(one, name)| (name.to_string(), Action::Show(one), one == filter));
    let place = area(PREVIEW.left, EDGE, PREVIEW.right - PREVIEW.left, 40.0);
    view.tabs(place, &tabs);

    let searched = plain(state.input.trim());
    let found: Vec<&Entry> = model
        .clipboard
        .iter()
        .filter(|entry| belongs(&entry.content, filter) && contains(&entry.content, &searched))
        .collect();
    view.count = found.len();
    view.is_list = true;
    view.visible = ROWS;
    list(&mut view, &found, state);
    view.add(PREVIEW, Look::Card, None);
    match found.get(state.selected) {
        Some(entry) => preview(&mut view, entry),
        None => {
            let text = if model.clipboard.is_empty() {
                t("Zatím nic, stačí něco zkopírovat")
            } else {
                t("Nic takového tu není")
            };
            view.text(PREVIEW, text, (Font::Normal, Align::Center), 0.6);
        }
    }
    hints(&mut view);
    view
}

fn belongs(content: &Content, filter: Filter) -> bool {
    match filter {
        Filter::All => true,
        Filter::Pictures => matches!(content, Content::Picture { .. }),
        Filter::Texts => matches!(content, Content::Text(_)),
        Filter::Files => matches!(content, Content::Files(_)),
    }
}

fn contains(content: &Content, searched: &str) -> bool {
    searched.is_empty()
        || match content {
            Content::Text(text) => plain(text).contains(searched),
            Content::Files(files) => files.iter().any(|file| plain(file).contains(searched)),
            Content::Picture { .. } => false,
        }
}

fn list(view: &mut View, found: &[&Entry], state: &State) {
    let mut top = 62.0;
    let mut heading = None;
    let visible = found.iter().enumerate().skip(state.scroll).take(ROWS);
    for (index, entry) in visible {
        if heading != Some(entry.pinned) {
            heading = Some(entry.pinned);
            let name = if entry.pinned {
                t("Připnuté")
            } else {
                t("Nedávné")
            };
            let place = area(EDGE + 6.0, top, 200.0, 20.0);
            view.text(place, name, (Font::Small, Align::Left), 0.6);
            top += 20.0;
        }
        row(view, entry, index, top, index == state.selected);
        top += ROW;
    }
}

fn row(view: &mut View, entry: &Entry, index: usize, top: f32, selected: bool) {
    let place = area(EDGE, top + 1.0, LIST, ROW - 2.0);
    if selected {
        view.add(place, Look::Outline, None);
    }
    picture(view, entry, area(EDGE + 6.0, top + 6.0, 38.0, 38.0), false);
    let width = LIST - 90.0;
    let line = |offset, height| area(EDGE + 54.0, top + offset, width, height);
    let title = title(&entry.content);
    view.text(line(7.0, 20.0), &title, (Font::Normal, Align::Left), 1.0);
    let note = [ago(entry.time), note(&entry.content)];
    let note = note.iter().filter(|part| !part.is_empty());
    let note = note.cloned().collect::<Vec<_>>().join(" · ");
    view.text(line(26.0, 16.0), &note, (Font::Small, Align::Left), 0.6);
    let action = if selected {
        Action::Paste(entry.id)
    } else {
        Action::Select(index)
    };
    view.add(place, Look::Hover, Some(action));
    if entry.pinned {
        let place = area(EDGE + LIST - 34.0, top + 11.0, 28.0, 28.0);
        let unpin = Action::Pin(entry.id);
        view.button(place, "\u{E718}", Font::Symbol, false, unpin);
    }
}

fn picture(view: &mut View, entry: &Entry, place: Area, large: bool) {
    let symbol = match &*entry.content {
        Content::Picture { .. } => {
            let look = Look::Thumbnail {
                id: entry.id,
                bmp: Picture(entry.content.clone()),
                whole: large,
            };
            return view.add(place, look, None);
        }
        Content::Files(files) => {
            let name = file_name(&files[0]);
            return view.icon(place, &files[0], name);
        }
        Content::Text(text) => {
            if let Some(color) = color(text) {
                return view.add(place, Look::Swatch(color), None);
            }
            if link(text).is_some() {
                "\u{E71B}"
            } else {
                "\u{E8A5}"
            }
        }
    };
    view.add(place, Look::Card, None);
    let font = if large { Font::BigSymbol } else { Font::Symbol };
    view.text(place, symbol, (font, Align::Center), 0.8);
}

fn preview(view: &mut View, entry: &Entry) {
    let (left, width) = (PREVIEW.left + 12.0, PREVIEW.right - PREVIEW.left - 24.0);
    let line = |top: f32, height| area(left, PREVIEW.top + top, width, height);
    match &*entry.content {
        Content::Picture { .. } => picture(view, entry, line(12.0, 290.0), true),
        Content::Text(text) if color(text).is_none() && link(text).is_none() => {
            // More would not fit and only slow the drawing down.
            let start: String = text.chars().take(1500).collect();
            view.text(line(12.0, 290.0), &start, (Font::Body, Align::Left), 0.95);
        }
        content => {
            let middle = left + width / 2.0;
            let place = area(middle - 34.0, PREVIEW.top + 80.0, 68.0, 68.0);
            picture(view, entry, place, true);
            let center = (Font::Strong, Align::Center);
            view.text(line(164.0, 22.0), &title(content), center, 1.0);
            let text = match content {
                Content::Files(files) => files.join("\n"),
                Content::Text(text) => text.trim().to_string(),
                Content::Picture { .. } => String::new(),
            };
            view.text(line(190.0, 110.0), &text, (Font::Body, Align::Center), 0.7);
        }
    }
    let note = fill(t("zkopírováno {}"), &[&ago(entry.time)]);
    view.text(line(312.0, 18.0), &note, (Font::Small, Align::Center), 0.6);

    let mut buttons = vec![("\u{E8C8}", Action::Copy(entry.id))];
    if let Some(target) = target(&entry.content) {
        buttons.push(("\u{E8A7}", Action::Launch(target)));
    }
    let pin = if entry.pinned { "\u{E77A}" } else { "\u{E718}" };
    buttons.push((pin, Action::Pin(entry.id)));
    buttons.push(("\u{E74D}", Action::Delete(entry.id)));
    let top = PREVIEW.top + 340.0;
    let mut right = left + width;
    for (symbol, action) in buttons.into_iter().rev() {
        let place = area(right - 34.0, top, 34.0, 36.0);
        view.button(place, symbol, Font::Symbol, false, action);
        right -= 40.0;
    }
    let place = area(left, top, right - left - 2.0, 36.0);
    view.button(
        place,
        t("Vložit"),
        Font::Strong,
        true,
        Action::Paste(entry.id),
    );

    view.keys = vec![
        (VK_RETURN, false, Action::Paste(entry.id)),
        (VK_RETURN, true, Action::Copy(entry.id)),
        (VK_P, true, Action::Pin(entry.id)),
        (VK_DELETE, false, Action::Delete(entry.id)),
    ];
}

fn hints(view: &mut View) {
    let top = HEIGHT - 34.0;
    let mut left = EDGE;
    for (key, name, key_width, name_width) in [
        ("Enter", t("Vložit"), 44.0, 46.0),
        ("Ctrl+Enter", t("Jen kopírovat"), 72.0, 82.0),
        ("Ctrl+P", t("Připnout"), 50.0, 58.0),
        ("Del", t("Smazat"), 34.0, 50.0),
        ("Esc", t("Zavřít"), 34.0, 46.0),
    ] {
        let place = area(left, top, key_width, 20.0);
        view.add(place, Look::Card, None);
        view.text(place, key, (Font::Small, Align::Center), 0.9);
        let place = area(left + key_width + 6.0, top, name_width, 20.0);
        view.text(place, name, (Font::Small, Align::Left), 0.6);
        left += key_width + name_width + 14.0;
    }
    let place = area(WIDTH - 114.0, top, 100.0, 20.0);
    let count = fill(t("položek: {}"), &[&view.count]);
    view.text(place, &count, (Font::Small, Align::Right), 0.6);
}

fn title(content: &Content) -> String {
    match content {
        Content::Text(text) => {
            let start = text.trim_start().lines().next().unwrap_or_default();
            // A long line is cut by the end of the row anyway.
            start.chars().take(120).collect()
        }
        Content::Files(files) => match files.len() {
            1 => file_name(&files[0]).to_string(),
            count => format!("{} +{}", file_name(&files[0]), count - 1),
        },
        Content::Picture { .. } => t("Obrázek").into(),
    }
}

fn note(content: &Content) -> String {
    match content {
        Content::Picture { width, height, .. } => format!("{width} × {height}"),
        Content::Text(text) if text.chars().count() > 60 => {
            fill(t("znaků: {}"), &[&text.chars().count()])
        }
        _ => String::new(),
    }
}

fn file_name(path: &str) -> &str {
    path.trim_end_matches('\\')
        .rsplit('\\')
        .next()
        .unwrap_or(path)
}

/// What opens when the user wants to see the original.
fn target(content: &Content) -> Option<String> {
    match content {
        Content::Text(text) => link(text),
        Content::Files(files) => Some(files[0].clone()),
        Content::Picture { .. } => None,
    }
}

fn link(text: &str) -> Option<String> {
    let text = text.trim();
    let is_link = text.starts_with("https://") || text.starts_with("http://");
    (is_link && !text.contains(char::is_whitespace)).then(|| text.to_string())
}

/// Colours are often copied as "#2F7CF6".
fn color(text: &str) -> Option<Color> {
    let digits = text.trim().strip_prefix('#')?;
    if digits.len() != 6 {
        return None;
    }
    Some(rgba(u32::from_str_radix(digits, 16).ok()?, 1.0))
}
