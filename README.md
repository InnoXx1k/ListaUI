# ListaUI

Plovoucí lišta pro Windows 11 v Rustu, která nahrazuje hlavní panel.

- běží na každém monitoru a ukazuje okna, která jsou na něm
- Start a hledání aplikací, souborů a webu, připínání aplikací na lištu;
  při prvním spuštění převezme aplikace připnuté na panelu Windows
- pravý klik na aplikaci nabídne její vlastní položky (nové okno, nedávné soubory)
- náhledy oken po najetí na ikonu a vlastní Alt+Tab
- rychlé nastavení: Wi-Fi, Bluetooth, hotspot, hlasitost, jas a další;
  co z něj chceš mít přímo na liště, si připneš špendlíkem
- hudba, zvuk i po aplikacích, přepínání výstupu zvuku, ukazatel hlasitosti a jasu
- programy běžící na pozadí pod šipkou; jejich živé ikony jdou připnout na lištu
- baterie: výdrž, rychlost nabíjení, zdraví a počet nabití
- vytížení počítače: co ukazuje, si vybereš, po kliknutí uvidíš, co bere nejvíc
- historie schránky s hledáním a náhledem (Windows+V)
- počasí, kalendář s událostmi, úkoly, časovač a oznámení z Windows
- widgety na ploše: tažením za okraj změníš velikost a podle ní se upraví obsah,
  pravým klikem je zarovnáš na devět míst obrazovky;
  když otevřeš okno, schovají se a zastaví
- světlý a tmavý vzhled, barvy podle tapety, devět vlastních tapet, které jdou náhodně zamíchat
- profily: každý má své ikony, widgety a první ostrůvek
- herní režim: widgety a animace stojí, když je něco přes celou obrazovku
- lišta se sama skrývá a vyjede po dotyku spodního okraje;
  kdo ji chce vidět pořád, vypne skrývání tady nebo ve Windows a má pás přes celou šířku

Co nahrazuje části Windows, jde v nastavení vypnout a po ukončení se vrátí původní.
Přepnout režim letadlo, spořič baterie, noční světlo, nerušit a přístupnost
programům Windows spolehlivě nedovolí, tyhle dlaždice proto otevřou jejich nastavení.

## Instalace

Stáhni `ListaUI-setup.exe` z [Releases](https://github.com/InnoXx1k/ListaUI/releases/latest)
a proklikej ho. Nepotřebuje práva správce. Soubor není podepsaný, takže Windows
může při prvním spuštění varovat.

Nové verze program hledá po spuštění a pak jednou denně (jde vypnout). Stáhne je,
ověří otisk SHA-256, který uvádí GitHub, a nainstaluje je až po potvrzení.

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
`makensis -DVERSION=0.0.6 -DEXE=<cesta k ListaUI.exe> setup/setup.nsi`

## Vydání

Zvyš verzi v `Cargo.toml`, napiš změny do `setup/novinky.md` a pošli to do `main`.
GitHub Actions projdou testy na Windows a vydají novou verzi samy.

## Kód

| Soubor | Co dělá |
| --- | --- |
| `main.rs` | start a ošetření chyb |
| `app.rs` | hlavní smyčka, spojuje lišty a okna |
| `model.rs`, `settings.rs` | data pro lišty a okna, uložené nastavení |
| `bar.rs` | lišta na jednom monitoru |
| `panel.rs`, `views.rs`, `views/` | vyskakovací okna a jejich obsah |
| `desktop.rs`, `wallpaper.rs`, `wallpaper/` | widgety na ploše a tapety |
| `canvas.rs`, `graphics.rs` | kreslení přes Direct2D |
| `apps.rs`, `taskbar_pins.rs`, `windows_list.rs`, `jump_list.rs` | aplikace, připnuté na panelu Windows, otevřená okna, jejich nabídky |
| `thumbnail.rs`, `tint.rs` | náhledy oken, barva podle tapety |
| `quick.rs`, `brightness.rs` | Wi-Fi, Bluetooth a hotspot, jas |
| `status.rs`, `stats.rs`, `battery.rs`, `gpu.rs`, `processes.rs` | stav počítače a využití programů |
| `sound.rs`, `network.rs`, `media.rs` | zvuk, síť, přehrávače |
| `clipboard.rs`, `notifications.rs`, `tray.rs` | schránka, oznámení, programy na pozadí |
| `calendar.rs`, `planner.rs`, `weather.rs`, `http.rs` | datum, události a úkoly, počasí |
| `update.rs`, `autostart.rs`, `setup/` | aktualizace, spouštění s Windows, instalátor |
| `keys.rs`, `screens.rs`, `window.rs`, `system.rs` | klávesy, monitory, okna, hlavní panel |

## Autoři

Nápad, návrh a testování: InnoXx. Kód: Claude (AI).

## Licence

[GPL-3.0](LICENSE)
