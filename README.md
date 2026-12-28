# ListaUI

Plovoucí lišta pro Windows 11 v Rustu, která nahrazuje hlavní panel.

- běží na každém monitoru a ukazuje okna, která jsou na něm
- Start, otevřená okna, hudba, procesor a paměť, síť, zvuk, baterie, hodiny
- vlastní vyskakovací okna: hlasitost i po aplikacích, Wi-Fi sítě, kalendář,
  přehrávač, vytížení systému
- kolečko myši nad ikonou zvuku mění hlasitost
- lišta se sama skrývá a vyjede po dotyku spodního okraje (jde vypnout)
- šipka vedle hodin ukáže programy běžící na pozadí
- světlý a tmavý vzhled podle systému nebo podle volby
- při celoobrazovkové aplikaci se lišta na daném monitoru schová
- pravý klik → **Ukončit ListaUI** vrátí původní hlavní panel

Seznam Wi-Fi sítí dává Windows 11 (od 24H2) jen programům s povolenou polohou.

Kdyby proces někdo násilně ukončil, spusť ListaUI znovu a ukonči ji z nabídky.

## Sestavení

Na Windows: `cargo build --release`

Z Linuxu (potřebuje mingw-w64):
`cargo build --release --target x86_64-pc-windows-gnu`

## Kód

| Soubor | Co dělá |
| --- | --- |
| `main.rs` | start a ošetření chyb |
| `app.rs` | hlavní smyčka, spojuje lišty a okna |
| `model.rs`, `settings.rs` | data pro lišty a okna, uložené nastavení |
| `tray.rs` | ikony programů na pozadí |
| `bar.rs` | lišta na jednom monitoru |
| `panel.rs` | vyskakovací okno: kreslení a ovládání |
| `views.rs` | obsah jednotlivých oken |
| `graphics.rs` | kreslení přes Direct2D |
| `status.rs`, `stats.rs` | stav počítače |
| `sound.rs`, `network.rs`, `media.rs` | zvuk, síť, přehrávače |
| `calendar.rs` | výpočty s daty |
| `screens.rs`, `window.rs`, `windows_list.rs`, `system.rs` | monitory, okna, hlavní panel |

## Licence

[GPL-3.0](LICENSE)
