# ListaUI

Plovoucí lišta pro Windows 11 v Rustu, která nahrazuje hlavní panel.

- běží na každém monitoru a ukazuje okna, která jsou na něm
- Start a hledání aplikací, souborů a webu, připínání aplikací na lištu;
  při prvním spuštění převezme aplikace připnuté na panelu Windows
- hudba, zvuk i po aplikacích, Wi-Fi, baterie, programy běžící na pozadí
- baterie: výdrž, rychlost nabíjení, zdraví a počet nabití
- vytížení počítače: co ukazuje, si vybereš, po kliknutí uvidíš, co bere nejvíc
- historie schránky s hledáním a náhledem (Windows+V)
- počasí, kalendář s událostmi, úkoly, časovač a oznámení z Windows
- widgety na ploše, které se schovají a zastaví, když otevřeš okno
- světlý a tmavý vzhled, čtyři vlastní tapety, okno nastavení
- lišta se sama skrývá a vyjede po dotyku spodního okraje;
  kdo ji chce vidět pořád, má místo ní pás přes celou šířku

## Instalace

Stáhni `ListaUI-setup.exe` z [Releases](https://github.com/InnoXx1k/ListaUI/releases/latest)
a proklikej ho. Nepotřebuje práva správce. Soubor není podepsaný, takže Windows
může při prvním spuštění varovat.

Nové verze si program stahuje sám z Releases (jde vypnout). Před instalací ověří
otisk SHA-256, který uvádí GitHub.

Pravý klik na lištu → **Ukončit ListaUI** vrátí původní hlavní panel. Kdyby proces
někdo násilně ukončil, spusť ListaUI znovu a ukonči ji z nabídky.

Seznam Wi-Fi sítí dává Windows 11 (od 24H2) jen programům s povolenou polohou.

## Kam se připojuje

- [Open-Meteo.com](https://open-meteo.com/): počasí pro město, které zvolíš
- GitHub: kontrola a stažení nové verze

Historie schránky zůstává v paměti, na disk se ukládají jen připnuté texty.

## Sestavení

Na Windows: `cargo build --release`

Z Linuxu (potřebuje mingw-w64):
`cargo build --release --target x86_64-pc-windows-gnu`

Instalátor (potřebuje [NSIS](https://nsis.sourceforge.io/)):
`makensis -DVERSION=0.4.0 -DEXE=<cesta k ListaUI.exe> setup/setup.nsi`

## Kód

| Soubor | Co dělá |
| --- | --- |
| `main.rs` | start a ošetření chyb |
| `app.rs` | hlavní smyčka, spojuje lišty a okna |
| `model.rs`, `settings.rs` | data pro lišty a okna, uložené nastavení |
| `bar.rs` | lišta na jednom monitoru |
| `panel.rs`, `views.rs`, `views/` | vyskakovací okna a jejich obsah |
| `desktop.rs`, `wallpaper.rs` | widgety na ploše a tapety |
| `canvas.rs`, `graphics.rs` | kreslení přes Direct2D |
| `apps.rs`, `taskbar_pins.rs`, `windows_list.rs` | aplikace, připnuté na panelu Windows, otevřená okna |
| `status.rs`, `stats.rs`, `battery.rs`, `gpu.rs`, `processes.rs` | stav počítače a využití programů |
| `sound.rs`, `network.rs`, `media.rs` | zvuk, síť, přehrávače |
| `clipboard.rs`, `notifications.rs`, `tray.rs` | schránka, oznámení, programy na pozadí |
| `calendar.rs`, `planner.rs`, `weather.rs`, `http.rs` | datum, události a úkoly, počasí |
| `update.rs`, `autostart.rs`, `setup/` | aktualizace, spouštění s Windows, instalátor |
| `keys.rs`, `screens.rs`, `window.rs`, `system.rs` | klávesy, monitory, okna, hlavní panel |

## Licence

[GPL-3.0](LICENSE)
