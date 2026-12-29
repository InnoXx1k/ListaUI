//! Settings of desktop widgets, the first steps and the news after an update.

use super::home::{delete_button, month_grid, write};
use super::{Action, EDGE, GAP, INNER, Look, Slide, State, View};
use crate::bar::Widget;
use crate::calendar::{self, Month};
use crate::graphics::{Align, FOX, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{Bars, DesktopWidget, Edge, Language, WidgetLook};
use crate::views::Switch;

pub fn notes(view: &mut View, model: &Model, state: &State) {
    let notes = &model.planner.notes;
    view.title(t("Poznámky"), "");
    if notes.is_empty() {
        view.message(t("Zatím nic"));
    }
    view.count = notes.len();
    view.visible = 8;
    for (index, note) in notes.iter().enumerate().skip(state.scroll).take(8) {
        let top = view.card(36.0);
        let place = area(EDGE + 12.0, top, INNER - 52.0, 36.0);
        view.text(place, note, (Font::Normal, Align::Left), 1.0);
        delete_button(view, top, 36.0, Action::DeleteNote(index));
    }
    write(view, &state.input, t("Napsat poznámku"));
}

pub fn countdown(view: &mut View, model: &Model, month: Month, input: &str) {
    let chosen = model.settings.countdown.as_ref();
    let name = chosen.map_or("", |countdown| &countdown.name);
    view.title(t("Odpočet"), name);
    write(view, input, t("Na co čekáš? Třeba dovolená"));
    let today = calendar::today();
    let selected = chosen.map_or_else(calendar::next_new_year, |countdown| countdown.date);
    month_grid(view, month, |view, day, place| {
        if day == selected {
            view.add(place, Look::Outline, None);
        }
        let look = Look::Text {
            text: day.day.to_string(),
            font: if day == today {
                Font::Strong
            } else {
                Font::Normal
            },
            align: Align::Center,
            opacity: if day < today { 0.35 } else { 0.95 },
        };
        let choose = (day >= today).then_some(Action::ChooseDate(day));
        view.add(place, look, choose);
    });
}

/// Pages of the guide.
const STEPS: usize = 4;

pub fn guide(model: &Model, step: usize) -> View {
    const WIDTH: f32 = 460.0;
    const SPACE: f32 = 28.0;
    let settings = &model.settings;
    let mut view = View {
        width: WIDTH,
        height: 360.0,
        ..Default::default()
    };
    let inner = WIDTH - 2.0 * SPACE;
    let (symbol, title) = match step {
        0 => ("\u{E8FC}", t("Vítej v ListaUI")),
        1 => ("\u{E7C4}", t("Kde má lišta být?")),
        2 => ("\u{E8B7}", t("Všechno jde přesunout")),
        _ => ("\u{E721}", t("Hledání umí i počítat")),
    };
    let place = area(SPACE, 26.0, inner, 40.0);
    view.text(place, symbol, (Font::BigSymbol, Align::Left), 0.9);
    let place = area(SPACE, 76.0, inner, 30.0);
    view.text(place, title, (Font::Title, Align::Left), 1.0);
    let place = area(WIDTH - 44.0, 12.0, 32.0, 32.0);
    view.button(place, "\u{E711}", Font::Symbol, false, Action::Close);

    let text = match step {
        0 => t(
            "Lišta nahrazuje panel Windows. Kdykoli ji ukončíš pravým klikem a panel Windows se vrátí tak, jak byl.",
        ),
        1 => t(
            "Může se schovávat a vyjet po dotyku myší s okrajem, nebo být vidět pořád. Okna pak končí vedle ní.",
        ),
        2 => t(
            "Ikony na liště přesuneš tažením myši. Pravý klik na kteroukoli část ukáže, co s ní jde dělat, i jak ji skrýt. Na plochu si přidáš widgety a do poličky odložíš soubory: stačí je přetáhnout na lištu.",
        ),
        _ => t(
            "Zkus napsat 15 % z 200, 5 km na mi nebo 100 eur. Enter výsledek zkopíruje. Aplikaci připneš do Startu špendlíkem u výsledku hledání.",
        ),
    };
    let place = area(SPACE, 114.0, inner, 90.0);
    view.text(place, text, (Font::Body, Align::Left), 0.85);

    let row = |top| area(SPACE, top, inner, 36.0);
    match step {
        0 => {
            let languages = [(Language::Czech, "Čeština"), (Language::English, "English")];
            let english = crate::lang::is_english();
            let tabs = languages.map(|(language, name)| {
                let used = (language == Language::English) == english;
                (name.to_string(), Action::SetLanguage(language), used)
            });
            view.tabs(row(216.0), &tabs);
        }
        1 => {
            view.tabs(row(200.0), &edges(settings.edge));
            let hide = Action::Toggle(Switch::Autohide);
            let modes = [(t("Schovávat"), true), (t("Pořád vidět"), false)];
            let tabs = modes.map(|(name, autohide)| {
                (
                    name.to_string(),
                    hide.clone(),
                    settings.autohide == autohide,
                )
            });
            view.tabs(row(244.0), &tabs);
        }
        _ => {}
    }

    let count = fill("{} / {}", &[&(step + 1), &STEPS]);
    let place = area(SPACE, 306.0, 80.0, 34.0);
    view.text(place, &count, (Font::Small, Align::Left), 0.5);
    let button = |index: f32| area(WIDTH - SPACE - 110.0 - index * 118.0, 306.0, 110.0, 34.0);
    if step > 0 {
        let back = Action::GuideStep(step - 1);
        view.button(button(1.0), t("Zpět"), Font::Normal, false, back);
    }
    if step + 1 < STEPS {
        let next = Action::GuideStep(step + 1);
        view.button(button(0.0), t("Dál"), Font::Strong, true, next);
    } else {
        view.button(button(0.0), t("Hotovo"), Font::Strong, true, Action::Close);
    }
    view
}

pub fn edges(used: Edge) -> [(String, Action, bool); 4] {
    [
        (Edge::Bottom, t("Dole")),
        (Edge::Top, t("Nahoře")),
        (Edge::Left, t("Vlevo")),
        (Edge::Right, t("Vpravo")),
    ]
    .map(|(edge, name)| (name.to_string(), Action::SetEdge(edge), used == edge))
}

/// Fox on the left, text next to it.
fn news(view: &mut View, title: &str, text: &str) {
    let top = view.block(48.0);
    let place = area(EDGE, top, 48.0, 48.0);
    view.text(place, FOX, (Font::BigSymbol, Align::Center), 1.0);
    let line = |offset| area(EDGE + 60.0, top + offset, INNER - 94.0, 22.0);
    view.text(line(3.0), title, (Font::Strong, Align::Left), 1.0);
    view.text(line(24.0), text, (Font::Small, Align::Left), 0.7);
    delete_button(view, top, 32.0, Action::Close);
}

/// The first start of a new version.
pub fn updated(view: &mut View) {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    let title = fill(t("Aktualizováno na {}"), &[&VERSION]);
    news(view, &title, t("Podívej se, co přibylo"));
    let page = format!("https://github.com/InnoXx1k/ListaUI/releases/tag/v{VERSION}");
    view.buttons(&[
        (t("Co je nového"), Action::Open(page)),
        (t("Průvodce"), Action::ShowGuide),
    ]);
}

pub fn crashed(view: &mut View) {
    news(
        view,
        t("ListaUI spadla"),
        t("Už běží. Pomoz chybu opravit."),
    );
    view.buttons(&[
        (t("Nahlásit chybu"), Action::ReportBug),
        (t("Zavřít"), Action::Close),
    ]);
}

/// The panel that belongs to a widget, if it has one.
pub fn panel_of(widget: crate::settings::DesktopWidget) -> Option<Widget> {
    use crate::settings::DesktopWidget;
    match widget {
        DesktopWidget::Weather => Some(Widget::Weather),
        DesktopWidget::Notes => Some(Widget::Notes),
        DesktopWidget::Countdown => Some(Widget::Countdown),
        _ => None,
    }
}

/// Background and colour of one desktop widget.
pub fn widget_look(view: &mut View, model: &Model, kind: DesktopWidget) {
    let settings = &model.settings;
    let look = settings.widget_look(kind);
    view.title(super::desktop::name(kind), t("Vzhled widgetu"));
    for (name, slide) in [
        (t("Pozadí"), Slide::WidgetOpacity(kind)),
        (t("Barva"), Slide::WidgetHue(kind)),
    ] {
        let top = view.card(64.0);
        let place = area(EDGE + 12.0, top + 6.0, INNER - 24.0, 18.0);
        view.text(place, name, (Font::Normal, Align::Left), 0.9);
        let place = area(EDGE + 12.0, top + 30.0, INNER - 24.0, 24.0);
        view.slider(place, slide, settings);
    }
    if kind == DesktopWidget::Visualizer {
        let top = view.block(48.0);
        let step = (INNER + GAP) / Bars::ALL.len() as f32;
        // Quiet, loud, quiet.
        let sample = [0.3, 0.6, 1.0, 0.7, 0.4];
        for (index, bars) in Bars::ALL.into_iter().enumerate() {
            let place = area(EDGE + index as f32 * step, top, step - GAP, 48.0);
            view.add(place, Look::Card, Some(Action::SetBars(kind, bars)));
            let inside = area(place.left + 10.0, top + 10.0, step - GAP - 20.0, 28.0);
            view.add(inside, Look::Bars(sample.into(), bars), None);
            if look.bars == bars {
                view.add(place, Look::Outline, None);
            }
        }
    }
    if look != WidgetLook::default() {
        view.buttons(&[(t("Podle motivu"), Action::ResetWidget(kind))]);
    }
}
