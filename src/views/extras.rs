//! Settings of desktop widgets, the first steps and the news after an update.

use super::home::{delete_button, month_grid, write};
use super::{Action, EDGE, GAP, INNER, Look, Slide, State, View, settings as pages};
use crate::bar::Widget;
use crate::calendar::{self, Month};
use crate::fox::Pose;
use crate::graphics::{Align, Font, area};
use crate::lang::{fill, t};
use crate::model::Model;
use crate::settings::{Bars, DesktopWidget, Edge, IslandPlace, Language, WidgetLook};
use crate::style::Style;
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
const STEPS: usize = 7;

/// The fox shows what is new and lets the user choose at once.
pub fn guide(model: &Model, step: usize) -> View {
    const WIDTH: f32 = 520.0;
    const HEIGHT: f32 = 430.0;
    const SPACE: f32 = 28.0;
    let settings = &model.settings;
    let mut view = View {
        width: WIDTH,
        height: HEIGHT,
        ..Default::default()
    };
    let inner = WIDTH - 2.0 * SPACE;
    let (pose, title, text) = match step {
        0 => (
            Pose::IsHappy,
            t("Vítej v ListaUI"),
            t(
                "Jsem liška a provedu tě. Lišta nahrazuje panel Windows. Kdykoli ji ukončíš pravým klikem a panel Windows se vrátí tak, jak byl.",
            ),
        ),
        1 => (
            Pose::Walks,
            t("Kde má lišta být?"),
            t(
                "Může se schovávat a vyjet po dotyku myší s okrajem, nebo být vidět pořád. Okna pak končí vedle ní.",
            ),
        ),
        2 => (
            Pose::Sits,
            t("Vyber si vzhled"),
            t(
                "Motiv změní lištu, okénka, widgety i tapetu. V nastavení jsou další a taky vlastní.",
            ),
        ),
        3 => (
            Pose::Nods,
            t("Dynamický ostrůvek"),
            t(
                "Ukazuje hudbu, časovač, stahování a oznámení. Klik ho zvětší, kolečko mění hlasitost. Když na něj přetáhneš okno, zmenší se do rohu.",
            ),
        ),
        4 => (
            Pose::Walks,
            t("Všechno jde přesunout"),
            t(
                "Ikony na liště přesuneš tažením myši. Pravý klik na kteroukoli část ukáže, co s ní jde dělat, i jak ji skrýt. Na plochu si přidáš widgety a do poličky odložíš soubory: stačí je přetáhnout na lištu.",
            ),
        ),
        5 => (
            Pose::Sits,
            t("Hledání umí i příkazy"),
            t(
                "Zkus napsat 15 % z 200, 100 eur, ztlum, vypni za hodinu nebo připomeň mi za 10 minut čaj. Najde i otevřená okna, schránku a nastavení Windows.",
            ),
        ),
        _ => (
            Pose::IsHappy,
            t("A to jsem já"),
            t(
                "Bydlím na liště. Pohlaď mě kliknutím! V noci spím, k hudbě kývu a ozvu se, když dochází místo na disku. Průvodce si kdykoli pustíš znovu v nastavení pod O aplikaci.",
            ),
        ),
    };
    let place = area(SPACE, 22.0, 108.0, 90.0);
    view.add(place, Look::Fox(pose), None);
    let place = area(SPACE + 124.0, 66.0, inner - 124.0, 34.0);
    view.text(place, title, (Font::Title, Align::Left), 1.0);
    let place = area(WIDTH - 44.0, 12.0, 32.0, 32.0);
    view.button(place, "\u{E711}", Font::Symbol, false, Action::Close);
    let place = area(SPACE, 130.0, inner, 90.0);
    view.text(place, text, (Font::Body, Align::Left), 0.85);

    let row = |top| area(SPACE, top, inner, 36.0);
    let choice = |name: &str, action, used| (name.to_string(), action, used);
    match step {
        0 => {
            let languages = [(Language::Czech, "Čeština"), (Language::English, "English")];
            let english = crate::lang::is_english();
            let tabs = languages.map(|(language, name)| {
                let used = (language == Language::English) == english;
                choice(name, Action::SetLanguage(language), used)
            });
            view.tabs(row(240.0), &tabs);
        }
        1 => {
            view.tabs(row(224.0), &edges(settings.edge));
            let hide = Action::Toggle(Switch::Autohide);
            let modes = [(t("Schovávat"), true), (t("Pořád vidět"), false)];
            let tabs = modes
                .map(|(name, autohide)| choice(name, hide.clone(), settings.autohide == autohide));
            view.tabs(row(268.0), &tabs);
        }
        2 => {
            const LOOKS: [Style; 8] = [
                Style::Lista,
                Style::Glass,
                Style::Black,
                Style::Fox,
                Style::Neon,
                Style::Pastel,
                Style::Paper,
                Style::Blocks,
            ];
            let width = (inner - 3.0 * GAP) / 4.0;
            for (index, style) in LOOKS.into_iter().enumerate() {
                let left = SPACE + (index % 4) as f32 * (width + GAP);
                let top = 184.0 + (index / 4) as f32 * 88.0;
                pages::sample(&mut view, settings, style, area(left, top, width, 62.0));
            }
        }
        3 => {
            let place =
                |name, place| choice(name, Action::SetIsland(place), settings.island == place);
            let tabs = [
                place(t("V liště"), IslandPlace::Bar),
                place(t("Nahoře na ploše"), IslandPlace::Top),
                place(t("Vypnutý"), IslandPlace::Off),
            ];
            view.tabs(row(240.0), &tabs);
        }
        6 => {
            let show = Action::Toggle(Switch::ShowFox);
            let tabs = [
                choice(t("Zůstaň na liště"), show.clone(), settings.show_fox),
                choice(t("Schovej se"), show, !settings.show_fox),
            ];
            view.tabs(row(240.0), &tabs);
        }
        _ => {}
    }

    let bottom = HEIGHT - 54.0;
    let count = fill("{} / {}", &[&(step + 1), &STEPS]);
    let place = area(SPACE, bottom, 80.0, 34.0);
    view.text(place, &count, (Font::Small, Align::Left), 0.5);
    let button = |index: f32| area(WIDTH - SPACE - 110.0 - index * 118.0, bottom, 110.0, 34.0);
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
fn news(view: &mut View, pose: Pose, title: &str, text: &str) {
    let top = view.block(48.0);
    let place = area(EDGE, top, 58.0, 48.0);
    view.add(place, Look::Fox(pose), None);
    let line = |offset| area(EDGE + 68.0, top + offset, INNER - 102.0, 22.0);
    view.text(line(3.0), title, (Font::Strong, Align::Left), 1.0);
    view.text(line(24.0), text, (Font::Small, Align::Left), 0.7);
    delete_button(view, top, 32.0, Action::Close);
}

/// The first start of a new version.
pub fn updated(view: &mut View) {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    let title = fill(t("Aktualizováno na {}"), &[&VERSION]);
    news(view, Pose::IsHappy, &title, t("Podívej se, co přibylo"));
    let page = format!("https://github.com/InnoXx1k/ListaUI/releases/tag/v{VERSION}");
    view.buttons(&[
        (t("Co je nového"), Action::Open(page)),
        (t("Průvodce"), Action::ShowGuide),
    ]);
}

pub fn crashed(view: &mut View) {
    news(
        view,
        Pose::Worries,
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
