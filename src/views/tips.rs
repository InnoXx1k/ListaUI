//! What buttons without a full name do, shown when the pointer stays over them.

use super::{Action, Switch, View, quick};
use crate::bar::{Kind, Widget};
use crate::graphics::{Align, Font, area};
use crate::lang::t;
use crate::model::Model;
use crate::settings::Tile;
use crate::system::Leave;

pub const LONGEST: f32 = 230.0;

pub fn tip(text: &str, (width, height): (f32, f32)) -> View {
    let mut view = View {
        width: width + 24.0,
        height: height + 16.0,
        ..Default::default()
    };
    // A little more space, so that rounding does not break the line.
    let place = area(12.0, 8.0, width + 4.0, height + 2.0);
    view.text(place, text, (Font::Body, Align::Left), 0.95);
    view
}

pub fn of_tile(tile: Tile) -> &'static str {
    match tile {
        Tile::Wifi => t("Zapne nebo vypne Wi-Fi. Šipka ukáže sítě."),
        Tile::Bluetooth => t("Zapne nebo vypne Bluetooth. Šipka ukáže zařízení."),
        Tile::Airplane => t("Vypne najednou všechna bezdrátová spojení."),
        Tile::Hotspot => t("Sdílí připojení k internetu s mobilem a dalšími zařízeními."),
        Tile::Sound => t("Ztlumí nebo zapne zvuk. Šipka ukáže výstupy a hlasitost aplikací."),
        Tile::Clipboard => t("Historie toho, co kopíruješ."),
        Tile::Battery => t("Stav baterie, spotřeba a opotřebení."),
        Tile::Saver => t("Omezí spotřebu, aby baterie vydržela déle. Funguje bez nabíječky."),
        Tile::NightLight => t("Teplejší barvy obrazovky, večer šetří oči."),
        Tile::Focus => t("Oznámení nevyskakují, jen čekají v seznamu."),
        Tile::Project => t("Co ukáže druhá obrazovka nebo projektor."),
        Tile::Accessibility => t("Otevře ve Windows lupu, čtení obrazovky a další pomůcky."),
        Tile::Microphone => t("Ztlumí nebo zapne mikrofon pro všechny aplikace."),
        Tile::Awake => t("Počítač neusne a obrazovka nezhasne."),
        Tile::Dark => t("Přepne Windows a aplikace mezi světlým a tmavým vzhledem."),
        Tile::Screenshot => t("Vyfotí část obrazovky, kterou označíš."),
        Tile::Picker => t("Zkopíruje barvu z libovolného místa na obrazovce."),
        Tile::Hdr => t("Jasnější a sytější obraz ve filmech a hrách, které HDR umí."),
        Tile::Refresh => t("Kolikrát za sekundu se obraz překreslí."),
        Tile::Game => t("Zastaví widgety a animace, ať má hra víc výkonu."),
        Tile::Profile => t("Přepne sadu ikon a widgetů."),
        Tile::Layouts => t("Otevře uložená okna tam, kde byla."),
        Tile::ScreenTime => t("Kolik času trávíš v jaké aplikaci."),
        Tile::Shuffle => t("Namaluje novou variantu tapety."),
        Tile::Timer => t("Odpočet, na konci se ozve."),
        Tile::Lock => t("Zamkne počítač."),
        Tile::Desktop => t("Schová okna a ukáže plochu, podruhé je vrátí."),
        Tile::Notifications => t("Seznam oznámení."),
        Tile::Bin => t("Co je v koši a kolik to zabírá. Soubory do něj můžeš přetáhnout."),
    }
}

/// None for buttons that say everything themselves.
pub fn of_action(action: &Action) -> Option<&'static str> {
    Some(match action {
        Action::ChooseTile(tile) | Action::PinTile(tile) => of_tile(*tile),
        Action::ChooseTiles(quick::Mode::PinToBar) => t("Vybrat tlačítka pro lištu"),
        Action::ChooseTiles(_) => t("Vybrat dlaždice"),
        Action::OpenSettings => t("Nastavení ListaUI"),
        Action::Launch(target) if target == "ms-settings:" => t("Nastavení Windows"),
        Action::Launch(target) if target == "ms-settings:yourinfo" => t("Účet"),
        Action::Leave(Leave::Lock) => t("Zamknout"),
        Action::ShowWaysToLeave => t("Vypnout, restartovat, uspat"),
        Action::PinApp(_) => t("Připnout do Startu nebo odepnout"),
        Action::ChooseTray(_) => t("Vybrat ikony pro lištu"),
        Action::DismissNotifications(_) => t("Smazat oznámení"),
        Action::HideBanner(_) => t("Schovat, v seznamu zůstane"),
        Action::Toggle(Switch::ShowRecent) => t("Schovat nebo ukázat nedávné soubory"),
        Action::Undo => t("Vrátit poslední změnu"),
        Action::Pin(_) => t("Připnout, aby nezmizelo"),
        Action::ShowOutputs(_) => t("Kde aplikace hraje"),
        Action::ShowOutputMenu(_) => t("Přejmenovat nebo skrýt"),
        Action::MuteApp(_, true) => t("Ztlumit aplikaci"),
        Action::MuteApp(_, false) => t("Zapnout zvuk aplikace"),
        Action::ForgetKeys(_) => t("Zrušit zkratku"),
        Action::Copy(_) => t("Zkopírovat"),
        Action::Delete(_) => t("Smazat"),
        Action::DeleteProfile(_) => t("Smazat profil"),
        Action::ShowTriggers(_) => t("Kdy se má profil přepnout sám"),
        Action::DeleteLayout(_) => t("Smazat rozložení"),
        _ => return None,
    })
}

pub fn of_button(kind: Kind, model: &Model) -> Option<String> {
    let text = match kind {
        Kind::Tile(tile) => return Some(quick::look(tile, model).name),
        Kind::Tray(key) => {
            let icon = model.tray.iter().find(|icon| icon.key == key)?;
            return Some(icon.tip.clone()).filter(|tip| !tip.is_empty());
        }
        // Windows have their pictures.
        Kind::App(_) => return None,
        Kind::Pinned(number) => {
            let mut pins = model.settings.bar_pins.iter();
            return pins
                .find(|app| crate::bar::pin_number(app) == number)
                .map(|app| app.name.clone());
        }
        Kind::Widget(widget) => match widget {
            Widget::System => t("Vytížení počítače, po kliknutí i podle aplikací"),
            Widget::Start => t("Start"),
            Widget::Search => t("Hledat aplikace, soubory a web"),
            Widget::Weather => t("Počasí a předpověď"),
            Widget::Quick => t("Rychlé nastavení"),
            Widget::Clipboard => t("Schránka"),
            Widget::Privacy if model.microphone_muted => t("Mikrofon je ztlumený"),
            Widget::Privacy => t("Něco používá mikrofon nebo kameru"),
            Widget::Bin => return Some(format!("{}: {}", t("Koš"), super::bin::note(model))),
            Widget::Shelf => t("Polička na soubory"),
            Widget::Keyboard => t("Jazyk klávesnice, kliknutím další"),
            Widget::Tray => t("Aplikace na pozadí"),
            Widget::Sound => {
                t("Hlasitost, změníš ji i kolečkem. Prostřední tlačítko přepne výstup.")
            }
            Widget::Battery => t("Baterie"),
            Widget::Clock => t("Kalendář, úkoly a oznámení"),
            Widget::Timer => t("Časovač"),
            Widget::Corner => t("Zobrazit plochu"),
            _ => return None,
        },
    };
    Some(text.into())
}
