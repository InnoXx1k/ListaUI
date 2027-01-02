<p align="center"><img src="docs/logo.png" width="160" alt="ListaUI"></p>

# ListaUI

Lišta pro Windows 11 v Rustu, která nahrazuje hlavní panel. Zdarma a otevřená.

*A bar for Windows 11 written in Rust that replaces the taskbar, free and open source.
It speaks Czech and English. Get `ListaUI-setup.exe` from the
[latest release](https://github.com/InnoXx1k/ListaUI/releases/latest), send ideas and bugs to
[Issues](https://github.com/InnoXx1k/ListaUI/issues).*

![Plocha s widgety a rychlým nastavením](docs/plocha.jpg)

| Hledání | Motivy | Kostky |
| --- | --- | --- |
| ![Hledání převádí měny](docs/hledani.jpg) | ![Nastavení vzhledu](docs/nastaveni.jpg) | ![Motiv Kostky](docs/kostky.jpg) |

## Co to umí

**Lišta**
- běží na každém monitoru, dole, nahoře i na boku, v libovolné velikosti
- buď plovoucí ostrůvky, které se schovají, nebo pás přes celou šířku
- ikony přesuneš tažením, pravý klik na kteroukoli část ukáže její volby
- víc oken jedné aplikace za sebou, náhledy oken, vlastní Alt+Tab, ve kterém jdou okna i zavírat
- skupiny aplikací, vlastní názvy a ikony
- průběh stahování a odznaky na ikonách, polička na soubory, koš s velikostí a vysypáním
- programy na pozadí pod šipkou, připnout jde i jejich živé ikony

**Dynamický ostrůvek**
- hudba, časovač, stahování, oznámení, hlasitost a nabíječka na jednom místě
- přetáhneš ho myší kamkoli po liště i po ploše, zpátky ho vrátí pravý klik na plochu (Zobrazit další možnosti, Vrátit ostrůvek)
- ukáže každý přehrávač zvlášť, okno na něj přetažené se zmenší do rohu

**Start a hledání**
- aplikace, soubory, otevřená okna, schránka, nastavení i web
- počítá a převádí jednotky a měny: `15 % z 200`, `5 km na mi`, `100 eur`
- příkazy a připomínky: `tmavý režim`, `vypni za hodinu`, `připomeň mi za 10 min čaj`

**Rychlé nastavení a oznámení**
- Wi-Fi, Bluetooth, hotspot, letadlo, nerušit, spořič, noční světlo, promítání, hlasitost, jas
  a další dlaždice, které si přidáš a přeskládáš
- hlasitost, ztlumení i výstup zvuku pro každou aplikaci, výstupy jdou pojmenovat a skrýt
- kdo právě používá mikrofon nebo kameru, vypnutí mikrofonu zkratkou (lišta pak ukazuje přeškrtnutý mikrofon)
- oznámení v našem vzhledu, seskupená podle aplikace, jdou pozastavit

**Vzhled**
- 13 motivů pro lištu, okna i widgety, jeden si složíš sám
- 31 vlastních tapet, světlo podle denní doby nebo počasí
- barvy podle tapety nebo obalu písničky
- widgety na ploše: hodiny, kalendář, počasí, hudba, poznámky, odpočet, fotky,
  vizualizér, baterie zařízení; každému nastavíš velikost a průhlednost
- liška, která bydlí na liště, chodí po widgetech a hýbe se do hudby; jde přenést myší i schovat

**Kurzor myši**
- vlastní kurzor místo toho z Windows, plynule klouže, natáčí se a pruží, kliká se pořád přesně
- ze skla, kovu, inkoustu, plastelíny nebo v barvě motivu, velikost a míra klouzání
- zatřesením ho najdeš, ukáže zapnutý Caps Lock a ztlumený mikrofon
- přes celou obrazovku, nad nabídkou Start z Windows a u kurzorů, které si kreslí program, zůstává původní

**Práce**
- rozložení oken: uloží, co je otevřené a kde, a jedním klikem to vrátí
- profily, které se přepnou samy podle programu nebo hry
- vlastní klávesové zkratky, okno vždy navrchu, historie schránky (Windows+V)
- náhled souboru mezerníkem v Průzkumníku
- kalendář, úkoly, časovač, čas u obrazovky
- úklid starých a velkých souborů ve Stažených, mažeš jen ty

**Hry a baterie**
- ve hře se widgety a animace zastaví, vytížení a teplota grafiky můžou být v rohu
- výdrž, zdraví a nabití baterie, se zapnutým spořičem Windows se šetří

## Co je dobré vědět

Co nahrazuje části Windows, jde v nastavení vypnout a po ukončení se vrátí původní.

Nastavení Windows otevře jen přístupnost, bezdrátový displej, připojení nového
Bluetooth zařízení a směšovač hlasitosti. Letadlo vypne a zapne všechna rádia, protože
samotný režim letadlo programům Windows nenabízí. Nerušit, noční světlo a průběh na
ikonách používají rozhraní, která Microsoft nepopisuje, a mohou přestat fungovat po
aktualizaci Windows. Odznaky ukazují to, co si program sám kreslí na své tlačítko.

## Instalace

1. Stáhni `ListaUI-setup.exe` z [Releases](https://github.com/InnoXx1k/ListaUI/releases/latest) a proklikej ho.
   Nepotřebuje práva správce. Soubor není podepsaný, takže Windows může při prvním spuštění varovat.
2. Liška tě provede prvním nastavením. Znovu ji pustíš v Nastavení → O aplikaci.
3. Celé nastavení uložíš tamtéž do jednoho souboru, třeba pro nový počítač.

Nové verze program hledá po spuštění a pak jednou denně (jde vypnout). Stáhne je,
ověří otisk SHA-256, který uvádí GitHub, a nainstaluje je až po potvrzení.

Pravý klik na lištu → **Ukončit ListaUI** vrátí původní hlavní panel. Kdyby proces
někdo násilně ukončil, spusť ListaUI znovu a ukonči ji z nabídky.

Seznam Wi-Fi sítí dává Windows 11 (od 24H2) jen programům s povolenou polohou.

## Nápady a chyby

Napiš je do [Issues](https://github.com/InnoXx1k/ListaUI/issues). U chyby pomůže verze Windows
a co se dělo těsně předtím. V Nastavení → O aplikaci je tlačítko **Nahlásit chybu**, které to
předvyplní. Než cokoli odešleš, uvidíš to.

## Kam se připojuje

- [Open-Meteo.com](https://open-meteo.com/): počasí pro město, které zvolíš
- [ČNB](https://www.cnb.cz/): kurzy, když v hledání převádíš měny
- GitHub: kontrola a stažení nové verze

Historie schránky zůstává v paměti, na disk se ukládají jen připnuté texty.
Čas u obrazovky zůstává v počítači.

## Sestavení

Na Windows: `cargo build --release`

Z Linuxu (potřebuje mingw-w64):
`cargo build --release --target x86_64-pc-windows-gnu`

Instalátor (potřebuje [NSIS](https://nsis.sourceforge.io/)):
`makensis -DVERSION=0.0.8 -DEXE=<cesta k ListaUI.exe> setup/setup.nsi`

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
| `desktop.rs`, `photos.rs`, `spectrum.rs` | widgety na ploše, fotky a hudba pro ně |
| `wallpaper.rs`, `wallpaper/`, `live.rs` | tapety, sníh a světlušky |
| `style.rs`, `share.rs`, `backup.rs`, `dialogs.rs`, `theme.rs` | motivy, vzhled a celé nastavení v souboru, okna pro výběr souborů, tmavý režim |
| `island.rs`, `desktop_menu.rs`, `fox.rs`, `fox/` | dynamický ostrůvek a jeho řádek v nabídce plochy, liška |
| `pointer.rs`, `pointer/` | kurzor myši: pohyb, tvary a kreslení |
| `layouts.rs`, `custom.rs`, `peek.rs` | rozložení oken, vlastní názvy a ikony, náhled mezerníkem |
| `bin.rs`, `downloads.rs`, `screen_time.rs` | koš, úklid Stažených, čas u obrazovky |
| `privacy.rs`, `routes.rs`, `temperature.rs`, `crash.rs` | mikrofon a kamera, výstup zvuku aplikací, teplota grafiky, návrat po pádu |
| `lang.rs`, `english.txt` | jazyky |
| `canvas.rs`, `graphics.rs` | kreslení přes Direct2D |
| `apps.rs`, `taskbar_pins.rs`, `windows_list.rs`, `jump_list.rs` | aplikace, připnuté na panelu Windows, otevřená okna, jejich nabídky |
| `thumbnail.rs`, `tint.rs` | náhledy oken, barva podle tapety |
| `quick.rs`, `focus.rs`, `night_light.rs`, `power.rs`, `displays.rs`, `registry.rs` | rychlé nastavení |
| `brightness.rs`, `devices.rs`, `picker.rs` | jas, baterie zařízení, kapátko |
| `taskband.rs`, `dragging.rs`, `shelf.rs` | průběh a odznaky, přetahování souborů, polička |
| `calc.rs`, `rates.rs` | počítání a kurzy v hledání |
| `status.rs`, `stats.rs`, `battery.rs`, `gpu.rs`, `processes.rs` | stav počítače a využití programů |
| `sound.rs`, `network.rs`, `media.rs` | zvuk, síť, přehrávače |
| `clipboard.rs`, `notifications.rs`, `tray.rs` | schránka, oznámení, programy na pozadí |
| `calendar.rs`, `planner.rs`, `weather.rs`, `http.rs` | datum, události a úkoly, počasí |
| `update.rs`, `autostart.rs`, `setup/` | aktualizace, spouštění s Windows, instalátor |
| `keys.rs`, `keyboard.rs`, `screens.rs`, `window.rs`, `system.rs` | klávesy, monitory, okna, hlavní panel |

## Autoři

Nápad, návrh a testování: InnoXx. Kód: Claude (AI).

## Licence

[GPL-3.0](LICENSE). Písma v `assets/fonts` mají licenci SIL OFL 1.1.
