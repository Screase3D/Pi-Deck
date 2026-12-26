# Architektur

## Überblick

```
 pideck-shell (Qt/QML)   pideck-overlay (Qt/QML)   pideckctl (auch als MCP-Server)
        │  Benutzer            │  Benutzer             │  Benutzer
        └──────────────────────┴───── D-Bus, polkit ───┘
                                      │
                                 pideckd (Rust, Root)
              Sensoren · Lüfter · Profile · Bootconfig · Pakete · NAS · Journal
```

| Teil | Aufgabe | Rechte |
|---|---|---|
| `crates/pideck-core` | Datentypen, Regeln, Simulation | keine |
| `crates/pideckd` | Systemdienst, einzige Stelle mit Root | Root, mit systemd eingegrenzt |
| `crates/pideckctl` | Kommandozeile für alles, was der Dienst kann, `doctor` für die Vorprüfung und `mcp` für den KI-Assistenten | Benutzer |
| `crates/pideck-session` | Eigene Sitzung ohne Desktop: startet labwc und die Oberfläche, kennt fremde Fenster, fragt nach Passwörtern | Benutzer |
| `ui/shell` | Oberfläche, als eigene Sitzung oder als Fenster | Benutzer |
| `ui/overlay` | Schnellmenü, Leistungsanzeige und Touch-Tasten über dem Spiel | Benutzer, Zugriff auf `uinput` |
| `packaging/` | `.deb`, systemd-Units, polkit-Regeln, Sitzungsdateien | |

## Systemdienst

D-Bus-Name `io.github.screase3d.PiDeck1`, alles unter einem Objektpfad:

| Interface | Methoden | Signale |
|---|---|---|
| `Sensors` | `Snapshot`, `History`, `Machine` | |
| `Settings` | `Get`, `Set`, `Host`, `Timezones` | `Changed` |
| `Shares` | `List`, `Add`, `Remove` | `Changed` |
| `Apps` | `List`, `Preview`, `Install`, `Remove`, `PreviewUpgrade`, `Upgrade`, `PreviewRepair`, `Repair`, `Leftovers` | `StatusChanged` |
| `Assistant` | `Status`, `Check`, `Propose`, `Decide`, `CarryOut` | `Changed` |
| `Journal` | `List`, `Undo` | |
| `Boot` | `Status`, `TryOut`, `Keep`, `Cancel`, `Search`, `Test` | |
| `SelfTest` | `Checks`, `Run` | |
| `Updates` | `Status`, `Check`, `Install` | `StatusChanged` |

Strukturierte Daten gehen als JSON über den Bus. So benutzen Oberfläche, Kommandozeile und MCP-Server dasselbe Format, und die Kodierung ist in `pideck-core` mit Tests festgehalten. Weitere Bereiche (Pakete, NAS) kommen mit ihren Meilensteinen dazu.

Jede Änderung ist „diese Einstellung bekommt diesen Wert“ (`Setting`). Damit hat jede einen Rückweg: den vorigen Wert.

Lesen darf jeder angemeldete Benutzer. Ändern braucht eine polkit-Aktion, die am Gerät ohne Passwort erlaubt ist, über SSH ein Administrator-Passwort oder `sudo`. Eingriffe mit Risiko (Boot, Pakete entfernen) fragen immer nach.

### Journal

Jede Änderung wird vor der Ausführung gespeichert: Zeit, Auslöser (Oberfläche, CLI, KI), Operation, alter Wert, neuer Wert, Neustart nötig, Rückweg. Ablage in SQLite unter `/var/lib/pideck/`, geänderte Dateien zusätzlich als Kopie. „Zurücknehmen“ ist selbst eine Änderung und steht ebenfalls im Journal.

Startet der Dienst und findet einen Eintrag, der nie fertig wurde, war der Strom weg oder der Dienst ist abgestürzt. Dann stellt er den alten Wert wieder her.

### Bootconfig und Auto-Tuner

- Pi-Deck schreibt nur in einen markierten Block am Ende der `config.txt` und lässt den Rest in Ruhe. Die erste Fassung bleibt als `config.txt.before-pideck` liegen.
- **Eigene Zeilen des Nutzers** (`arm_freq`, `gpu_freq`, `over_voltage_delta` und so weiter) sind der Ausgangspunkt. Der Block enthält nur, was davon abweicht, und „Zurück auf Standard“ heißt: zurück zu diesen Zeilen. Bedingte Abschnitte wie `[pi4]` zählen nicht mit.
- **Ein Block statt `include`:** Für den Probestart entsteht `tryboot.txt` als vollständige Kopie der `config.txt` mit dem neuen Block. Übernommen wird danach derselbe Text. So gilt genau das, was ausprobiert wurde.
- `SetRebootParameter("0 tryboot")` über logind lädt `tryboot.txt` genau einmal. Nach jedem weiteren Neustart gilt wieder die normale `config.txt`.
- Direkt in die `config.txt` kommen nur die Werte eines laufenden Probestarts und die Standardwerte. Alles andere lehnt der Dienst ab, auch beim Zurücknehmen aus dem Verlauf.
- Ein Probestart steht nicht im Verlauf, weil er nichts dauerhaft ändert. Der Verlauf beginnt mit dem Übernehmen.
- Der Stand steht vor jedem Neustart in `boot.json`. Kommt das Deck mit den alten Werten zurück, gilt der Probestart als abgestürzt.
- **Stresstest:** Ein eigener Prozess lastet alle Kerne aus (Fließkomma, Speicher, SHA-256) und vergleicht jedes Ergebnis mit dem bekannten richtigen. Rechenfehler zeigen einen zu hohen Takt lange vor dem Absturz. Unterspannung, Drosselung und 84,5 °C beenden ihn ebenfalls. Der eigene Prozess schützt den Dienst und damit den Lüfter.
- **Auto-Tuner:** Zustandsautomat in `tuner.rs`. Er prüft zuerst den Standardtakt, geht dann in 100-MHz-Schritten hoch, gibt bei Rechenfehlern in Schritten von 15 mV mehr Spannung und testet das Ergebnis 10 Minuten lang. Nach höchstens 30 Neustarts ist Schluss. Das Ergebnis läuft als Probestart, bis der Nutzer es behält.
- Während eines Probestarts schaltet der Dienst den Hardware-Watchdog über systemd ein, falls er aus ist. Hängt das Deck schon vor dem Start von Linux, hilft nur Aus- und Einschalten.
- Spannung nur über `over_voltage_delta`, damit die dynamische Regelung aktiv bleibt. Kein `force_turbo`.
- Der gefundene Takt ist die Obergrenze. „Leise“ begrenzt darunter über `scaling_max_freq`, „Balance“ und „Turbo“ gehen bis ganz nach oben. Balance taktet bei wenig Last herunter, Turbo bleibt oben. Kein Wechsel braucht einen Neustart.
- Probestart und Suche verlangen das Passwort eines Administrators, Behalten und Abbrechen nicht.

### Lüfter

Kurve mit Hysterese im Dienst, Ausgabe über `pwm-fan` des Kernels. Die Regelung des Kernels läuft weiter und greift ein, wenn die Temperatur eine seiner Stufen überschreitet. Der Dienst vergleicht deshalb jede Sekunde und korrigiert.

- Ab 80 °C läuft der Lüfter immer voll, unabhängig von der Kurve. Ebenso, wenn der Temperatursensor ausfällt.
- Beim Beenden bekommt der Kernel den Lüfter zurück. Nach einem Absturz erledigt das `ExecStopPost`, bei einem Hänger beendet der systemd-Watchdog den Dienst.
- Später trägt Pi-Deck die Kurve zusätzlich vereinfacht auf vier Stufen in die Firmware ein (Meilenstein 3), damit der Lüfter auch ohne Dienst passend läuft.

### Updates

- Quelle sind die Releases dieses Repos. Die Adresse steht fest im Programm, weil das Paket als Root installiert wird.
- Ein Release entsteht automatisch, sobald auf `main` eine neue Versionsnummer in `Cargo.toml` steht und `CHANGELOG.md` einen Abschnitt dafür hat. Dieser Abschnitt wird der Text des Releases.
- Geladen wird nur, was zu Architektur und Versionsnummer passt. Vor der Installation prüft der Dienst die SHA-256-Summe und ob das Paket wirklich `pideck` in der erwarteten Version ist.
- `apt` läuft in einer eigenen Unit (`pideck-update`), weil das Paket den Dienst selbst austauscht. Ob es geklappt hat, stellt der neue Dienst beim Start fest.
- Zurücknehmen im Verlauf installiert die vorige Version.
- Beim Start löscht der Dienst alte Pakete aus `/var/cache/pideck`, das vorige bleibt für den Weg von Hand.
- Ein Update installiert keine empfohlenen Pakete, damit es klein bleibt und nicht an fremden Quellen scheitert. Was dadurch fehlt, meldet der Befund `parts-missing`. Seine Abhilfe (`Request::AddParts`) installiert genau die Pakete aus dem Feld `Recommends` von `pideck` und steht wie jedes Programm im Verlauf.
- Der Dienst sieht einmal am Tag nach, installiert aber nie von selbst.
- Liegt ein Token in `/etc/pideck/credentials/github-token`, benutzt ihn der Dienst. Nötig ist er nur für ein privates Repo.
- **Offen:** Die Prüfsumme schützt vor Übertragungsfehlern, aber nicht vor einem übernommenen GitHub-Konto. Als Nächstes kommt eine Signatur mit eigenem Schlüssel dazu.

### Installation

`install.sh` sieht erst nach und handelt dann. Die Weiche ist, ob schon ein Desktop da ist (`/usr/share/wayland-sessions` und `xsessions`, ohne Pi-Deck und labwc selbst):

| Gefunden | Was dazukommt |
|---|---|
| Desktop und Login-Manager | nur `pideck`, dazu Ton, Portal oder NetworkManager, falls sie fehlen |
| Desktop ohne Login-Manager | dasselbe, SDDM auf Nachfrage |
| nichts davon (Lite) | SDDM auf labwc, Xwayland, Ton, Bluetooth, Kamera, USB-Laufwerke und Netzfreigaben, Portale, NetworkManager, Sprachen, Schriften und schlanke Programme. Pi-Deck wird die Sitzung, das Startziel `graphical.target` |

Pakete, die es nur in Raspberry Pi OS gibt (`pi-bluetooth`, `raspi-config`, `rpicam-apps`), lässt das Skript weg, wenn apt sie nicht kennt. Land, Sprache, Zeitzone, Tastatur und WLAN-Land fragt danach die Ersteinrichtung auf dem Deck ab.

Es installiert nur Pakete aus Debian und Raspberry Pi OS und das eine `.deb` von Pi-Deck. Was es zusätzlich holt, ist als „automatisch“ markiert und geht bei der Deinstallation mit `apt autoremove` wieder. Ein eigenes Abbild gibt es bewusst nicht: Das müsste bei jeder Version von Raspberry Pi OS neu gebaut und auf jedem Modell geprüft werden.

`tests/install.sh` spielt die Fälle mit Attrappen durch. `tests/lite.sh` nimmt eine virtuelle Maschine mit Debian 13 ohne Desktop, installiert mit dem echten Skript, meldet sich am Bildschirm an und deinstalliert wieder (`.github/workflows/lite.yml`). Was davon am Pi hängt, zeigt nur das Deck.

### Programme

Der Katalog ist eine feste Liste im Dienst (`crates/pideck-core/src/catalog.rs`). Zum Installieren kommt über D-Bus die Kennung eines Eintrags, oder für alles andere `apt:name` und `flatpak:kennung` (siehe „Alle Programme“). Nie eine Adresse, eine Datei oder ein Befehl.

| Quelle | Wofür | Warum |
|---|---|---|
| Debian Trixie | alles, was dort liegt | Regel, Updates kommen mit dem System |
| Flathub | PPSSPP, RetroArch, Moonlight | PPSSPP und Moonlight fehlen in Trixie, RetroArch ist dort älter |
| Hersteller | Google Chrome für ARM64, Claude Code | gibt es nur dort. Chrome richtet seine Updatequelle selbst ein, die von Claude Code legt der Dienst an, wenn der Schlüssel den bekannten Fingerabdruck hat |

| GitHub-Release | Wine (Hangover) | Debians Wine führt auf ARM keine Programme für Intel-Prozessoren aus. Hangover übersetzt nur das Programm selbst, Wine läuft nativ. Pakete für Trixie gibt es nur im Release |
| Valve | Steam für ARM64 | nur eine Beta aus Valves Updatequelle, kein Paket |

- **GitHub-Release** (`Origin::Release`): Projekt und Ende des Dateinamens stehen fest. Die SHA-256-Summe aus der GitHub-API muss zum Archiv passen, darin zählen nur Pakete der erwarteten Familie mit dem passenden Namen. Das schützt vor kaputten Downloads, nicht vor einem übernommenen Projekt. Updates kommen nicht von selbst
- **Steam** (`Origin::Entry`): Als Root kommen nur Pakete aus Debian und ein Starter dazu. Den Client holt `pideckctl steam start` beim ersten Start als normaler Benutzer in den persönlichen Ordner, mit den Prüfsummen aus Valves Liste. Valve unterstützt Steam auf ARM nicht offiziell
- **4K-Kernel:** Programme für Intel-Prozessoren erwarten 4K-Seiten, der übliche Kernel des Pi 5 hat 16K. Nach der Installation bietet die Oberfläche den Wechsel als Probestart an
- **Windows-Programme** (`wine.cpp`, `WindowsPage.qml`): `.exe`, `.msi`, `.bat` und `.lnk` gehen immer an `wine start /unix`. Beim ersten Mal richtet `wineboot` den Ordner ein. Was Installationsprogramme ins Startmenü legen, findet der Launcher in Unterordnern von `applications`
- **Vorher fragen:** `apt-get --simulate` und `--print-uris` liefern Zahl und Größe der Pakete. Würde eine Installation etwas entfernen, lehnt der Dienst sie ab.
- **Ausführen:** eigene Einheit `pideck-packages` über `systemd-run`, weil `pideckd` selbst nicht ins System schreiben darf. Immer nur ein Auftrag, mit festen Argumentlisten und ohne Shell.
- **Zurücknehmen:** Das Journal merkt sich, welche Pakete mit einem Programm neu kamen. Beim Entfernen gehen genau diese mit, sofern sie nach Auskunft von apt niemand sonst braucht. Bei Flatpak bleiben Spielstände, Laufzeitumgebungen ohne Programm gehen mit.
- **Abbruch:** Nach einem Stromausfall steht der Eintrag als unterbrochen im Verlauf. Repariert wird nichts von selbst, die Liste zeigt immer, was wirklich installiert ist.
- **Herkunft prüfen:** apt und Flatpak prüfen Signaturen. Chrome kommt über HTTPS direkt von Google, und das Paket muss den erwarteten Namen tragen.

- **Mehrere hintereinander:** Der Dienst nimmt weiter nur einen Auftrag an. Die Warteschlange liegt in der Oberfläche (`Main.qml`), jedes Programm bekommt so seinen eigenen Eintrag im Verlauf. Sie steht in den Einstellungen und geht nach einem Neustart weiter.

#### Alle Programme

Die Seite „Entdecken“ zeigt neben dem Katalog alles aus Debian und Flathub.

- **Debian** (`ui/shell/src/shelf.*`): Beschreibungen, Kategorien und Bilder stehen in den AppStream-Daten der Paketquellen. Das Paket `appstream` lässt apt sie mit den Paketlisten holen, `libappstreamqt` liest sie in einem eigenen Thread. Das erste Mal dauert einige Sekunden, danach liegt ein Zwischenspeicher bereit
- **Flathub** (`store.*`): die Schnittstelle, die auch flathub.org benutzt, `https://flathub.org/api/v2`. Suchworte gehen also dorthin. Ohne Antwort bleibt Debian. Gezeigt wird nur, was es für diesen Prozessor gibt
- **Zusammenlegen:** Gleiche Kennung heißt gleiches Programm, sonst gleicher Name und Paketname. Debian steht vorn, weil es klein ist und mit dem System aktualisiert wird
- **Fremde Texte:** Von Beschreibungen bleiben nur Absätze, Listen und Hervorhebungen. Bilder und Webseiten nur über HTTPS
- **Weitere Pakete** ohne Beschreibung kommen aus `apt-cache search`, ohne Bibliotheken und andere Teile
- **Installieren** (`crates/pideckd/src/packages/addition.rs`): Der Dienst nimmt genau einen Namen an und prüft Form und Vorhandensein. Das zweite ist nötig, weil apt einen unbekannten Namen für ein Muster hält und dann etwas anderes nimmt. Würde etwas entfernt, lehnt er ab. Es gelten nur die Paketquellen des Systems und Flathub
- **Journal:** ein Eintrag wie bei „Aufräumen“, der Rückweg entfernt das Programm und was nur dafür kam
- **Assistent:** darf weiter nur aus dem Katalog installieren

`ui/tests/store_test.cpp` prüft das mit erfundenen Programmen und fragt in CI einmal das echte Flathub.

Pi-Apps wird nicht eingebunden: Dessen Skripte laufen mit vollen Rechten und haben keinen Rückweg, den der Dienst garantieren könnte.

### Aufräumen

Entfernen lässt sich auch, was nicht im Katalog steht (`crates/pideck-core/src/programs.rs`, `crates/pideckd/src/packages/removal.rs`). Der Dienst nimmt dafür `apt:name`, `flatpak:kennung` oder `group:kennung` an. Namen müssen den Regeln von Debian entsprechen und installiert sein, zurück kommen sie über den Verlauf.

- **Vorschläge:** eine feste Liste von Gruppen mit einem Grund, etwa Bürosoftware oder Spiele des Desktops. Genannt wird nur, was da ist, und ein zweiter Browser nur, wenn ein besserer installiert ist. Von selbst geht nie etwas.
- **Was bleibt:** wesentliche Pakete nach Debian, Kernel, Firmware, Netzwerk, SSH, Anmeldung, Bild, Ton, Plasma als Rückfall und alles, was `pideck` braucht oder empfiehlt. Was davon abhängt, steht gar nicht erst in der Liste, und nähme apt eines davon mit, lehnt der Dienst ab.
- **Listenpakete:** Entfernt man ein Programm aus `kde-standard`, geht auch dieses Listenpaket, und apt hielte danach den ganzen Desktop für ungenutzt. Deshalb werden die übrigen Mitglieder vorher als gewünscht markiert. Welche Bibliotheken wirklich übrig bleiben, fragt der Dienst apt mit einer Kopie dieser Markierungen (`Dir::State::extended_states`).
- **Zurücknehmen:** Das Journal hält alle entfernten Pakete und ihre Markierungen fest. Zurück kommen sie in der heutigen Version, mit den alten Einstellungen, weil `remove` und nicht `purge` benutzt wird. Einstellungen entfernter Pakete löscht erst der eigene Punkt unter Speicher, und das endgültig.

### Dienste

Die Seite zeigt eingeschaltete Units (`service`, `socket`, `timer`) mit Beschreibung, Startzeit und dem Speicher, den nur ihre Prozesse benutzen (`RssAnon`, weil der Kernel des Pi Speicher nicht pro Dienst zählt). `services::check_switchable` sperrt alles, womit man sich aussperren würde: Netzwerk, SSH, Anmeldung, Bild, Ton, Firewall und die Teile von systemd. Ausschalten heißt `disable` und `stop`, auch für das zugehörige `socket`, `timer` oder `path`.

### System

Name, Zeitzone, Sprache, Tastatur, WLAN-Land, SSH und die Sitzung nach dem Einschalten sind Einstellungen wie alle anderen: mit Prüfung, Journal und Rückweg (`crates/pideck-core/src/host.rs`). Sie verlangen das Passwort eines Administrators.

- **Sprache:** schaltet sie in `/etc/locale.gen` ein, baut sie mit `locale-gen` und setzt `LANG` mit `update-locale`. Gilt ab der nächsten Anmeldung
- **Tastatur:** nur `XKBLAYOUT` und `XKBVARIANT` in `/etc/default/keyboard`, das lesen Konsole und Anmeldebildschirm
- **WLAN-Land:** eine Datei in `/etc/modprobe.d` und sofort `iw reg set`. Steht das Land schon in der Startzeile des Kernels (Imager, `raspi-config`), ändert es `raspi-config`, damit nur ein Werkzeug diese Zeile anfasst
- **Sitzung:** Bei SDDM steht die Wahl in `/etc/sddm.conf.d/zz-pideck.conf` und in `state.conf`, bei LightDM in dessen Konfiguration. Fremde Dateien ändert der Dienst nur an dieser einen Stelle. Andere Anmeldebildschirme erkennt er und lässt die Wahl dann weg.
- **Fortschritt:** apt meldet ihn über einen eigenen Kanal (`APT::Status-Fd=3`), der in dieselbe Ausgabe führt. Kanal 1 darf es nicht sein: apt schließt ihn für dpkg, und dann scheitert jedes Paketskript, das etwas ausgibt. Bis 1.0 war das so und ließ `man-db` halb fertig zurück
- **Nicht mittendrin ausschalten:** Jeder Lauf von apt und dpkg steckt in `systemd-inhibit --what=shutdown --mode=block`. Die Oberfläche fragt vorher und bietet an, danach von selbst auszuschalten. Probestarts lehnt der Dienst so lange ab
- **Abgebrochene Installationen:** Bleibt trotzdem etwas halb fertig, zum Beispiel ohne Strom, verweigert apt alles andere. `packages/repair.rs` liest die Zustände aus `/var/lib/dpkg/status`. 20 Sekunden nach dem Start und vor jedem Auftrag läuft `dpkg --configure -a`, denn der Nutzer hatte der Installation schon zugestimmt. Alles Weitere (`apt-get --fix-broken install`) fragt nach, sobald etwas entfernt werden müsste. Schlägt es fehl, versucht es der Dienst nicht bei jedem Start erneut. Dazu gibt es den Befund `packages-broken` und `pideckctl system repair`
- **Meldungen von apt:** `catalog::trouble` macht daraus eine Zeile, mit den Paketen, um die es geht. Die Erklärung des neuen Lösers von apt 3 lässt sie weg
- **Updates:** `apt-get upgrade` mit `--with-new-pkgs`, geänderte Konfigurationsdateien bleiben. Entfernt wird dabei nichts. Es gibt keinen Rückweg, weil ältere Pakete meist nicht mehr angeboten werden. Deshalb fragt die Oberfläche vorher, und das Journal hält fest, was sich geändert hat. Danach aktualisiert `flatpak update` die Programme von Flathub. Antwortet Flathub nicht, geht der Rest trotzdem weiter.

### Schalter

`tweak.rs` kennt eine feste Liste. Jeder Schalter ist eine kleine eigene Datei oder ein Wert von systemd, steht im Journal und hat damit einen Rückweg. Was es auf dem Gerät nicht gibt, zeigt die Oberfläche nicht an.

| Schalter | Was passiert |
|---|---|
| `wifi-awake` | `wifi.powersave=2` in `/etc/NetworkManager/conf.d`, für die laufende Verbindung zusätzlich `iw … set power_save off` |
| `game-memory` | vier Werte unter `/etc/sysctl.d` für Auslagern in komprimierten Speicher, nur wenn zram genutzt wird. Die alten Werte stehen in derselben Datei und gelten nach dem Ausschalten sofort wieder |
| `foreground` | `CPUWeight=30` für `system.slice` |
| `watchdog` | `RuntimeWatchdogSec=15s`, startet ein hängendes Deck neu |
| `skip-cloud-init` | die dokumentierte Datei `/etc/cloud/cloud-init.disabled` |
| `boot-logo` | wählt das Plymouth-Thema `pideck` und baut danach die Startdateien aller Kernel neu, in einer eigenen Einheit (`pideck-splash`). Das vorige Thema merkt sich der Dienst |
| `login-screen` | wählt das SDDM-Thema `pideck` in `/etc/sddm.conf.d/zz-pideck-theme.conf`. Ohne die Datei gilt wieder das vorige. Nur mit SDDM und dessen Programm für Qt 6 |
| `quick-stop` | `DefaultTimeoutStopSec=12s` für System und Benutzer, Debian wartet 90 Sekunden |
| `kept-log` | `Storage=persistent` und `SystemMaxUse=100M` für journald. Raspberry Pi OS hält Meldungen sonst nur im RAM |
| `lean-downloads` | `APT::Keep-Downloaded-Packages "false"` |
| `quick-installs` | entfernt `/var/lib/man-db/auto-update`, dann baut nur noch der nächtliche Lauf das Verzeichnis der Handbücher |
| `no-indexer` | `/etc/xdg/baloofilerc`, gilt ab der nächsten Anmeldung in Plasma |
| `phone-door` | öffnet in firewalld oder ufw die Ports 8475 und 8476/tcp für den Austausch mit dem Handy und den Fernzugriff, sofort und auf Dauer. Nur mit einer eingeschalteten Firewall. „Alles einschalten“ lässt ihn aus |
| `internet-time` | `timedatectl set-ntp true`. Fehlt ein Zeitdienst, holt ihn das Installationsskript oder der Befund „Pi-Deck könnte mehr“ |

Die Einstellungen des Bootloaders liest Pi-Deck nur. Ändern muss sie der Nutzer selbst mit `rpi-eeprom-config`, weil ein abgebrochenes Schreiben das Gerät unbrauchbar machen kann, bis man es über eine SD-Karte rettet. Beim Entfernen des Pakets verschwinden alle Dateien der Schalter.

### Warnungen

Der Dienst warnt, wenn die Temperatur fünf Sekunden über der eingestellten Grenze liegt, wenn die Spannung einbricht und wenn die Firmware drosselt. Kurze Einbrüche zwischen zwei Messungen erkennt er am Gedächtnis der Firmware (`get_throttled`). Das D-Bus-Signal `Sensors.Alert` kommt auch, während ein anderes Programm vorn ist, dann als Benachrichtigung des Desktops. Die letzten 50 Warnungen bleiben in `alerts.json`. Während eines Belastungstests schweigt er.

### Strom

`vcgencmd pmic_read_adc` liefert die Eingangsspannung und die Werte der einzelnen Schienen, `get_throttled` die Ereignisse. Display, USB und Wandlerverluste misst der Pi nicht. Dieser Anteil wird über einen einstellbaren Grundwert geschätzt und in der Oberfläche so benannt. Das PD-Modul meldet keinen Akkustand, die Restlaufzeit ergibt sich aus Kapazität und Verbrauch.

### Selbsttest

Der Selbsttest beantwortet, was auf diesem Deck wirklich geht. Er hat zwei Hälften:

- **Der Dienst** (`crates/pideck-core/src/selftest.rs`, `crates/pideckd/src/selftest.rs`) kennt 18 Punkte. Über D-Bus kommt nur der Name eines Punktes. Die Antwort besteht aus Ergebnis (`passed`, `doubt`, `failed`, `skipped`), Messwerten und einem Grund als Kennung. Die Regeln dazu sind reine Funktionen mit Tests, das Messen sitzt im Dienst.
- **Die Oberfläche** (`exam.*`, `SelfTestPage.qml`, `ExamBox.qml`) prüft, was ohne Bildschirm nicht geht: Grafik, Flüssigkeit, Bildrand, Farben, Touch, Tasten, Ton und Kamera. Wo nur ein Mensch es sehen oder hören kann, fragt sie.

Dauerhaft ändert der Test nichts. Der Lüfter läuft kurz voll und dann langsam, was von selbst nach zwölf Sekunden endet, und über 80 °C gilt weiter die Notregel. „Ändern und zurück“ schaltet das Profil um und nimmt das über das Journal zurück. Ob ein Probestart hier schon einmal geklappt hat, steht im Verlauf, neu gestartet wird für den Test nicht.

Der Bericht landet unter `~/Documents`, mit den Fakten aus `pideckctl doctor` und ohne Adressen und Namen von Rechnern.

## Oberfläche

`pideck-shell` ist ein normales Programm ohne besondere Rechte. Alles am System läuft über `pideckd`.

- Der C++-Teil unter `ui/shell/src` ist klein: Verbindung zum Dienst (`Daemon`), installierte Programme (`Programs`, `launcher`), Sitzung und offene Fenster (`Desk`), WLAN (`Network`), eigene Hintergründe (`Pictures`), Einstellungen der Oberfläche (`Prefs`), Abmelden und Ausschalten über logind (`Session`), Fokus mit den Pfeiltasten (`Navigator`), Abdunkeln und Mauszeiger (`Idle`) und zwei gezeichnete Elemente (`LineShape`, `Meter`). Alles Sichtbare ist QML.
- `Theme.qml` enthält als einzige Datei Farben und Maße, `Fmt.qml` macht aus Werten Text.
- Alle Aufrufe an den Dienst sind asynchron. Dateien liest und schreibt ein eigener Thread. Einzige Ausnahme sind die Einstellungen der Oberfläche, die einmal vor dem ersten Bild geladen werden.
- Gezeichnet wird für 1024 × 600, größere Bildschirme vergrößern das Ganze.
- Liegt ein anderes Programm davor, fragt die Oberfläche keine Messwerte ab.
- Antwortet der Dienst nicht, verschwinden die Messwerte. Alte Zahlen sehen nie aus wie aktuelle.
- Hintergründe der Startseite bestehen aus einem Bild und Teilen davor, die sich kurz bewegen und dann ruhen. `docs/design/hintergruende/zeichnen.py` erzeugt sie. Was in `Scenes.qml` als `bright` markiert ist, trägt dunkle Schrift. Eigene Bilder werden verkleinert nach `~/.local/share/pideck/backgrounds` kopiert.
- Nach einem Update läuft das Fenster noch mit der alten Version und bietet den Neustart an.
- `tests/interface.sh` öffnet jede Seite mit simuliertem Pi, speichert Bilder und schlägt bei jeder QML-Warnung fehl.

## Eigene Sitzung

Der Anmeldebildschirm startet `pideck-session`. Das ruft labwc mit eigener Konfiguration auf (`packaging/session/rc.xml`), und labwc startet die Oberfläche. KDE bleibt daneben installiert.

```
SDDM → pideck-session → labwc → pideck-session inside → pideck-shell
                                                           └─ pideck-session helper
```

- **Warum labwc:** Es ist klein, liegt in Trixie und ist auf Raspberry Pi OS der Standard. Es bietet die Protokolle für fremde Fenster und für Flächen über allem anderen. KWin bietet das erste nicht. Fenster füllen den Bildschirm ohne Rahmen, Dialoge bleiben klein in der Mitte.
- **Fremde Fenster:** Der Helfer meldet sie der Oberfläche über Standardein- und -ausgabe als JSON-Zeilen und führt Wünsche aus: nach vorn holen, schließen. Welches Programm zu einem Fenster gehört, ergibt sich aus dem, was zuletzt gestartet wurde, sonst aus dem Namen.
- **Bilder der Fenster:** Der Compositor kopiert nur ganze Bildschirme (`wlr-screencopy`). Weil Programme den Bildschirm füllen, nimmt der Helfer das Bild im letzten Moment auf, bevor Pi-Deck nach vorn kommt (`glance.rs`), höchstens 120 ms lang. Es liegt verkleinert im Laufzeitverzeichnis des Nutzers und verschwindet mit dem Fenster.
- **Nebeneinander:** labwc ordnet Fenster nur auf Tasten hin an. Der Helfer holt beide nach vorn und drückt dafür Super + Strg + Pfeil auf einer eigenen virtuellen Tastatur, für ungleiche Teile Super + Strg + 1 bis 4 (Bereiche in `rc.xml`). Das Paar merkt er sich und holt später beide zusammen zurück.
- **Zwischenablage:** Der Helfer liest jeden kopierten Text mit (`wlr-data-control`, `clips.rs`) und bietet ihn wieder an, wenn das Programm endet, aus dem er kam. Den Verlauf hält die Oberfläche nur im RAM. Was ein Passwortmanager markiert (`x-kde-passwordManagerHint`), und alles außer Text bleibt außen vor. Einfügen heißt: Fenster nach vorn, dann Strg + V, im Terminal Strg + Umschalt + V.
- **Aussehen anderer Programme:** Der Helfer legt Vorgaben für GTK und foot in ein Verzeichnis der Sitzung, das in `XDG_CONFIG_DIRS` steht (`dress.rs`). Dateien des Nutzers gehen immer vor und werden nie geändert. Hell oder dunkel und die Farbe stehen zusätzlich in `org.gnome.desktop.interface`, das lesen auch Browser über das Portal.
- **KDE-Programme** finden andere Programme nur über eine Menüdatei. Mit Plasma gilt in der Sitzung dessen Menü (`XDG_MENU_PREFIX=plasma-`), ohne legt der Helfer eine eigene mit allen Programmen in dasselbe Verzeichnis. Danach baut `kbuildsycoca6` die Liste neu
- **Arbeitsflächen** (`crates/pideck-session/src/spaces.rs`): Gruppen von Fenstern, die nur der Helfer kennt. Beim Wechsel holt er die Fenster der neuen Fläche nach vorn und minimiert danach die anderen, damit dazwischen kein fremdes die Tastatur bekommt. Die Arbeitsflächen von labwc bleiben ungenutzt: Deren Protokoll sagt nicht, welches Fenster wo liegt, und auf jeder müsste auch Pi-Deck sein. Zwei, die sich den Bildschirm teilen, ziehen zusammen um. Holt etwas anderes ein Fenster hervor, zum Beispiel Alt und Tab, wechselt der Helfer dorthin. Leere Flächen fallen weg, die Nummern bleiben lückenlos
- **Übersicht** (`SpacesBox.qml`): alle Flächen mit den letzten Bildern ihrer Fenster. Ein verschobenes Fenster ändert erst nur die Zuordnung. Auf der sichtbaren Fläche erscheint es, wenn die Oberfläche wieder Platz macht
- **Kleines Fenster:** Ein Bereich in `rc.xml` je Ecke und `ToggleAlwaysOnTop`, vom Helfer über Tasten ausgelöst wie bei „Nebeneinander“. Es gehört zu keiner Fläche und bleibt deshalb beim Wechsel. Öffnet Pi-Deck ein Menü oder eine Frage, minimiert der Helfer es solange
- **Fokus:** Qt bittet bei jedem `forceActiveFocus` den Compositor, das Fenster nach vorn zu holen (`xdg-activation`). Solange ein Programm gewählt wird (`Desk.leaving`), nimmt sich die Oberfläche deshalb keinen Fokus
- **Rückweg:** Ein schmaler Griff am rechten Rand liegt über jedem Programm. Eine Berührung öffnet das Schnellmenü, Schließen führt zurück ins Programm. Wer ihn hält, landet beim vorigen Programm. Am Rand entlang nach oben oder unten geht es zur nächsten oder vorigen Arbeitsfläche. Die Reihenfolge merkt sich der Helfer, die andere Hälfte eines Paars zählt dabei nicht. Bei Hitze, Unterspannung und wartenden Vorschlägen wird er rot. Auf der Tastatur geht es mit der Super-Taste, und noch einmal gedrückt zurück.
- **Power-Taster:** Der Helfer bittet logind, ihn in Ruhe zu lassen (`handle-power-key`). labwc sieht ihn als Taste und ruft `pideck-session power` auf, die Oberfläche fragt dann. Antwortet sie nicht, schaltet derselbe Aufruf das Deck aus. Endet der Helfer, gilt wieder das Verhalten von logind.
- **Passwörter:** Der Helfer meldet sich bei polkit als Agent an. Die Frage erscheint in der Oberfläche, die Antwort geht an das Prüfprogramm von polkit und wird nirgends gespeichert.
- **Bildschirm aus:** Der Helfer lässt sich vom Compositor melden, wenn eine Weile keine Eingabe kam (`ext-idle-notify`). Programme, die ein Video zeigen, verhindern das selbst. Controller sieht der Compositor nicht, darum wartet die Oberfläche zusätzlich, bis auch von dort nichts mehr kam. Die nächste Eingabe schaltet wieder ein.
- **Sperren:** `swaylock` in den Farben von Pi-Deck, dahinter der Hintergrund der Startseite oder ein eigenes Bild. Es zeichnet die Oberfläche nach jeder Änderung einmal in eine Datei (`LockPicture.qml`). Die Sperre liegt im Compositor (`ext-session-lock`), sie hält auch, wenn `swaylock` oder die Oberfläche abstürzt. Eigene Einblendungen, auch die Bildschirmtastatur, sind dann nicht zu sehen. Vor dem ersten Mal sagt die Oberfläche deshalb, dass es eine Tastatur braucht.
- **Anmelden:** Pi-Deck ersetzt SDDM nicht, sondern bringt ein Thema dafür mit (`ui/login`). Ein eigener Anmeldedienst liefe als Root, müsste PAM, logind und den Wechsel der Konsole selbst beherrschen, und ein Fehler darin sperrt den Nutzer aus. Bei einem kaputten Thema nimmt SDDM sein eingebautes. Das Thema kennt nur QtQuick und das, was SDDM hineinreicht, `login_test.cpp` hat Stellvertreter dafür.
- **Anmelden ohne Desktop:** Mit `packaging/greeter/sddm.conf` läuft der Anmeldebildschirm auf labwc (`pideck-session greeter`) statt auf Xorg. Xorg findet auf dem Pi 5 ohne Zusatzpaket die Grafikkarte nicht, und so fehlt es ganz. `install.sh` legt die Datei nur ab, wenn es SDDM selbst installiert hat.
- **Ohne Passwort starten:** `Setting::Autologin` schreibt Nutzer und Sitzung in eine eigene Datei von SDDM. Erlaubt sind nur Menschen mit Konto auf dem Gerät, und der Assistent darf es nicht einschalten.
- **Absturz:** Stürzt die Oberfläche ab, startet sie neu, offene Programme laufen weiter. Nach vier schnellen Abstürzen endet die Sitzung, und auf dem Anmeldebildschirm lässt sich der Desktop wählen.
- **WLAN:** Unter KDE liegt das Passwort oft in KWallet, das es ohne Desktop nicht gibt. Die Oberfläche erkennt das am Verbindungsprofil und fragt vor dem Umschalten danach. NetworkManager speichert es dann selbst.
- `tests/session.sh` startet die ganze Sitzung ohne Bildschirm und prüft den Weg in ein Programm und zurück.

Ohne eigene Sitzung läuft Pi-Deck als normales Programm auf dem Desktop. Dann gibt es keine Liste offener Programme und keinen Griff.

## Über anderen Programmen

Alles, was über Programmen liegt, zeichnet der Helfer selbst (`paint.rs`, Layer-Shell): Griff, Mitteilungen, Balken für die Lautstärke, Messwerte und Bildschirmtastatur. So bleibt die Oberfläche ein normales Fenster und muss dafür nicht nach vorn. Schriften, Farben und Symbole sind dieselben. Entschieden wird in `OnTop.qml`, der Helfer führt nur aus.

- **Vorschaubilder** (`thumbs.cpp`): nach dem Standard von freedesktop unter `~/.cache/thumbnails/large`, höchstens zwei gleichzeitig. Vom Netzlaufwerk nur Bilder bis 4 MB und keine Videos, sonst zieht jeder Blick in einen Ordner alles herüber
- **Zeichen:** `ui/shell/signs/signs.txt` entsteht mit `make.py` aus emojibase-data (MIT). Eingesetzt wird über die Zwischenablage, die der Helfer danach auf den alten Text zurückstellt. Tippen mit `wtype` ist bei zusammengesetzten Emojis nicht verlässlich
- **Bild bearbeiten** (`sketch.cpp`): Jede Änderung ist ein neues Bild, zurück geht es über die alten. Der Helfer bietet das fertige Bild den Programmen an, weil er nicht mit dem Fenster verschwindet
- **Vom letzten Mal:** Die Oberfläche notiert offene Programme mit Fläche und öffnet sie nacheinander. Erst das Fenster zeigt, wer es ist
- **Leiste** (`bar.rs`): Der Helfer kennt Flächen und Fenstertitel, der Rest kommt aus `OnTop.qml`. Sie reserviert sich Platz (`exclusive zone`). Bei einem Fenster im Vollbild zeichnet er sie durchsichtig und lässt Berührungen durch, statt sie zu entfernen. So bleiben die anderen Fenster gleich groß
- **Mitteilungen:** Der Helfer ist in der eigenen Sitzung der Dienst `org.freedesktop.Notifications`. Höchstens drei sind gleichzeitig zu sehen, die letzten 40 stehen im Schnellmenü. Auszeichnungen im Text fallen weg, Bilder werden nur aus lokalen PNG-Dateien geladen.
- **Bildschirmtastatur:** Sie benutzt das Layout des Nutzers und schickt echte Tastencodes, damit auch Terminals, Editoren und Spiele sie verstehen. Fenster machen ihr Platz.
- **Messwerte:** Solange sie eingeschaltet sind, fragt die Oberfläche den Dienst auch im Hintergrund.
- **Farben, Nachtlicht, Helligkeit:** Der Helfer meldet, was die Grafik kann (`picture`), und nimmt den besten Weg:
  - *Farbkurven* über `wlr-gamma-control`: Kontrast, Schwarzwert, Farbstich, Nachtlicht, Helligkeit. Der Pi 5 mit BCM2712 C1 hat dafür keine Hardware, D0 erst mit neuerem Kernel.
  - *Farbmatrix* (`CTM` am CRTC): Sättigung und, wenn es keine Kurven gibt, auch Farbstich, Nachtlicht und Helligkeit. Im Kernel von Raspberry Pi seit 21. Dezember 2026 (`rpi-6.18.y`, raspberrypi/linux#7835). labwc kennt sie nicht, darum leiht sich der Helfer mit `pidfd_getfd` die offene Karte von labwc (`card.rs`). Das geht nur beim selben Benutzer und nur ohne Yama `ptrace_scope` 1, das auf Raspberry Pi OS nicht aktiv ist.
  - *Ohne beides* dunkelt eine durchsichtige schwarze Fläche ab, und Farben ändert nur ein Shader in der Oberfläche (`shaders/tint.frag`). Der übernimmt immer genau das, was die Hardware nicht kann, siehe `Tint.qml`.
- **HDMI-Pegel:** Die Eigenschaft `Broadcast RGB` am Anschluss. Der Helfer setzt sie sofort über die geliehene Karte, `pideck-session` noch einmal, bevor labwc startet. Die Wahl steht in `~/.config/pideck/range.json`.
- **Bildschirmfotos:** `grim`, abgelegt unter Bilder, Bildschirmfotos.

**Aufnahmen** macht `wf-recorder` (x264, 30 Bilder, schnellste Stufe), denn der Pi 5 hat keinen Hardware-Encoder. Der Ton kommt vom Monitor der Standardausgabe, nicht vom Mikrofon. wf-recorder bemerkt das Ende erst mit der nächsten Änderung am Bildschirm, darum blendet Pi-Deck dann etwas ein.

## Geräte

- **Doppelte Adresse:** Meldet sich ein anderes Gerät zweimal kurz nacheinander mit der IPv4-Adresse des Decks, gibt NetworkManager den direkten Weg ins eigene Netz auf und stellt ihn nicht wieder her. Internet geht dann, SSH nicht. Das trifft auch Adressen aus DHCP, denn viele Sensoren wachen kurz mit einer alten Adresse auf. `packaging/files/90-pideck-address.conf` schaltet die Prüfung ab (`ipv4.dad-timeout=0`), dann verteidigt NetworkManager die Adresse. Nachgestellt mit NetworkManager 1.46 in getrennten Netz-Namensräumen. Fehlt der Weg trotzdem und steht die Meldung im Journal, entsteht der Befund `address-conflict`. Die Oberfläche fragt 60 Sekunden nach jeder neuen Adresse danach
- **Bluetooth:** BlueZ schaltet jeden Adapter beim Start ein. Wer Bluetooth ausschaltet, sperrt ihn deshalb auch über rfkill, das merkt sich systemd. Die Oberfläche spricht selbst mit BlueZ und meldet sich als Agent an, damit sie Kopplungsnummern zeigen kann. In der eigenen Sitzung ist sie der Standard-Agent. Unbekannte Geräte, die von sich aus koppeln wollen, lehnt sie ab, außer der Nutzer bestätigt die Nummer. Verbinden sich Kopfhörer oder Lautsprecher, wartet `Mixer::expect`, bis PipeWire sie kennt, und legt den Ton dorthin.
- **Ton:** gelesen aus `pw-dump`, geändert mit `wpctl`. Abgefragt wird nur, solange die Seite offen ist.
- **Bildschirme:** Der Helfer ändert sie über `wlr-output-management` und merkt sich die Wahl je Anschluss in `~/.config/pideck/screens.json`. Der letzte Bildschirm lässt sich nicht ausschalten. Eine Änderung gilt erst nach der Bestätigung dauerhaft.
- **Tastatur und Maus:** `pideck-session` legt beim Start eine Kopie von `rc.xml` mit den Werten aus `~/.config/pideck/input.json` an und lässt labwc sie bei Änderungen neu lesen.
- **Standardprogramme:** stehen in `~/.config/mimeapps.list`, gelten also auch auf dem Desktop.
- **Aufräumen:** Installationsdateien, ungenutzte Pakete und alte Systemmeldungen löscht `pideckd` (`Clean`). Einen Rückweg gibt es nicht, deshalb fragt die Oberfläche vorher. Entfernte Pakete stehen mit Version im Verlauf. Papierkorb und Vorschaubilder gehören dem Nutzer und werden ohne Root gelöscht.

## Overlay

Das Overlay liegt per Layer-Shell über dem Spiel und erzeugt über `uinput` ein virtuelles Gamepad. So gilt ein Touch-Layout für PPSSPP, RetroArch und Moonlight gleichermaßen.

Der Helfer der Sitzung zeichnet jede Taste als eigene kleine Fläche (`pad.rs`). Berührungen daneben erreichen das Spiel. Der Kernel stellt daraus einen Controller bereit, den alle Programme kennen (Kennung eines Xbox-360-Controllers). Das Recht auf `/dev/uinput` hat nur, wer am Deck angemeldet ist (`70-pideck.rules`, `uaccess`). Ist ein echter Controller verbunden, bleiben die Touch-Tasten weg.

## Spiele

- **Bibliothek** (`games.cpp`): Ordner nach Konsolen, dazu Endungen, wenn sie eindeutig sind. Titel und Bild von PSP-Spielen kommen aus der Datei selbst (`discs.cpp`, ISO, CSO und PBP)
- **Titelbilder** (`covers.cpp`): nur auf Wunsch, von `thumbnails.libretro.com` wie RetroArch selbst, denn der Server erfährt die Namen der Spiele. Zuerst der Name der Datei, dann der Titel mit den üblichen Regionen, immer nur eine Anfrage zur Zeit. Was fehlt, wird 30 Tage nicht noch einmal gesucht. Reihenfolge: eigenes Bild neben dem Spiel, geholtes Bild, das kleine aus der PSP-Datei
- **Emulatoren** (`consoles.cpp`): Zuerst der eigene Emulator einer Konsole, dann RetroArch mit passendem Kern. Programme von Flathub bekommen den Ordner des Spiels nur lesend gezeigt.
- **Kerne** (`emulators.cpp`, `cores.cpp`): Fehlt einer, kommt er nach Rückfrage über HTTPS von `buildbot.libretro.com`, der Quelle, die auch RetroArch selbst benutzt. Debian liefert nur einen Teil der Kerne, und der von Flathub sieht die des Systems nicht. Der Server signiert nicht, geprüft werden Prüfsumme des Archivs, Dateiname und Prozessor. Der Kern läuft als normaler Benutzer
- **Anpassen:** ändert nur einzelne Zeilen in `ppsspp.ini` und `retroarch.cfg`. Die alten Werte liegen in `~/.local/share/pideck/before-*.json` und kommen beim Ausschalten zurück. Läuft der Emulator, passiert nichts, denn er überschreibt die Datei am Ende
- **Anhalten:** Ist das Fenster des Spiels 0,7 Sekunden nicht vorn, bekommen das Programm und seine Kinder `SIGSTOP`, beim Zurückkommen und vor dem Schließen `SIGCONT`. Ihre Nummern stehen in `$XDG_RUNTIME_DIR/pideck-paused`. Stirbt die Oberfläche, weckt die nächste sie auf
- **Ende eines Spiels** meldet der Kernel über `pidfd`. Danach gilt wieder das vorige Profil. Startet die Oberfläche mitten im Spiel neu, stellt sie das Profil sofort zurück und zählt die Zeit nicht weiter.
- **Controller** (`controllers.cpp`) liest die Oberfläche selbst und macht daraus Tasten, solange sie vorn ist. Über einem Spiel zählt nur die mittlere Taste.
- **Tastenbelegung** (`gamepad.rs`, `ControllerMaps.qml`): Für das Programm im Vordergrund sagt die Oberfläche dem Helfer, was der Controller tun soll. Nur dann nimmt sich der Helfer das Gerät (`EVIOCGRAB`) und bietet stattdessen einen Controller, eine Tastatur und eine Maus aus `uinput` an. Ohne Belegung bleibt der Controller unberührt. Eigene Belegungen je Programm, eine für alle Spiele, und in Programmen, die keine Spiele sind, auf Wunsch eine Maus. Vibration geht mit einer Belegung verloren

Zuletzt Gespieltes erscheint auf der Startseite. Solche Einträge haben in den Einstellungen Kennungen wie `game:<pfad>` oder `game:moonlight:<rechner>/<programm>`. Das große Bild eines PSP-Spiels (`PIC1.PNG`) kommt wie das kleine aus der Datei des Nutzers und liegt nur im Zwischenspeicher.

## Streaming

Das Bild überträgt Moonlight, `streams.*` macht den Weg dorthin kurz. Gekoppelte Rechner, ihre Programme und die Titelbilder stehen in den Einstellungen und im Zwischenspeicher von Moonlight (als Flatpak unter `~/.var/app`), Pi-Deck liest sie nur. Solange die Seite offen ist, fragt es alle fünf Sekunden `http://<rechner>:47989/serverinfo`, dafür braucht es keine Kopplung.

Antwortet ein Rechner nicht, schickt „Wecken und verbinden“ Wake-on-LAN-Pakete an das Netz und an die bekannten Adressen, alle zwei Sekunden und höchstens 100 Sekunden lang. Gestartet wird mit `moonlight stream <uuid> <programm>` und den Wünschen des Nutzers. Danach gilt der Stream als Spiel, mit Spielzeit und Touch-Tasten, nur das Leistungsprofil bleibt, wie es ist.

## Suche

Super + Leertaste holt Pi-Deck nach vorn und öffnet die Suche (`SearchBox.qml`). Ohne Auswahl führt sie zurück ins Programm, ebenso nach Aktionen wie Stummschalten.

- **Quellen:** offene Fenster, Programme, Spiele, Projekte, Seiten, Einstellungen und Aktionen liegen schon im Speicher und werden bei jedem Buchstaben neu bewertet. Seiten und Einstellungen haben Stichworte, „Kopfhörer“ findet also Bluetooth und Ton
- **Dateien** sucht `finder.*` in einem Hintergrundthread nach Namen im persönlichen Ordner. Das Verzeichnis entsteht bei der ersten Suche, gilt zwei Minuten, hört bei 60 000 Einträgen auf und lässt versteckte Ordner, `node_modules`, `target` und Ähnliches aus
- **Rechnen** übernimmt ein eigener kleiner Parser, keine Auswertung als Code
- `> befehl` startet ein Terminal als normaler Benutzer. Mit `pideckd` hat das nichts zu tun

## Projekte

`projects.*` sucht Ordner mit `.git` in `~/Projekte`, `~/Projects`, `~/code` und ähnlichen, höchstens drei Ebenen tief, oder in den eingestellten Ordnern. Den Stand liest `git status --porcelain=v2` in einem Hintergrundthread, ohne Sperren und mit abgeschaltetem `core.fsmonitor`, denn der könnte aus einem fremden Projekt heraus Programme starten. Pull geht nur ohne Zusammenführen (`--ff-only`). Klonen nimmt nur `https`, `ssh` und die Kurzform `name/projekt`. Fragt Git nach einem Passwort, bricht es ab, statt unsichtbar zu warten.

Boards kommen aus `/dev/serial/by-id`, ihren Namen nennt der USB-Eintrag. Der serielle Monitor ist picocom in einem Terminal.

## Kamera

`pideck-shell --camera` ist ein Fenster für sich (`CameraWindow.qml`, `camera.*`) mit eigenem Desktop-Eintrag. Für die Sitzung ist es ein Programm wie jedes andere, stürzt es ab, merkt die Oberfläche nichts.

- **Bild:** `rpicam-vid` schreibt ein JPEG nach dem anderen auf die Standardausgabe, `CameraView` zeigt das jeweils neueste. Es läuft nur, solange das Fenster vorn ist
- **Foto:** Nur ein Programm kann die Kamera benutzen, darum endet `rpicam-vid` für die Aufnahme mit `rpicam-still` und startet danach neu
- **Video:** Dieselben JPEGs gehen an `ffmpeg`. Der Pi 5 hat dafür keine Hardware, H.264 mit `ultrafast` reicht
- **Drehung:** 180 Grad und Spiegeln macht der Sensor, 90 und 270 Grad die App
- `rpicam-apps` gibt es nur bei Raspberry Pi, nicht in Debian. Es ist deshalb nur empfohlen, ohne sagt die App, was fehlt
- `tests/camera` enthält Stellvertreter für alle vier Programme

## Dateien und NAS

- SMB zuerst, NFS danach. Getestet wird gegen OpenMediaVault.
- `pideckd` lässt systemd je Freigabe eine vorübergehende Mount- und Automount-Unit anlegen (`/media/pideck/<name>`): Verbindung erst beim Zugriff, Trennung nach 15 Minuten Leerlauf, `soft`, damit nichts hängt, wenn das WLAN weg ist. Nach jedem Start legt der Dienst sie neu an, in `/etc/systemd` und `fstab` steht nichts davon.
- **Beim Ausschalten** verschwindet das WLAN oft vor den Freigaben, und `umount` wartet dann bis zum Zeitlimit. Darum hält `pideckd` bei logind eine Sperre (`farewell.rs`, `shutdown:delay`), trennt auf `PrepareForShutdown` alle Freigaben mit `umount --lazy` und gibt nach höchstens vier Sekunden frei. In der virtuellen Maschine sind es 8 statt 32 Sekunden.
- Beim Hinzufügen wird einmal direkt verbunden, weil nur so der Grund eines Fehlers zurückkommt.
- Zugangsdaten liegen in `/etc/pideck/credentials/`, nur für Root lesbar. Der Dienst gibt sie nie wieder heraus, auch nicht an die Oberfläche. Beim Entfernen einer Freigabe werden sie gelöscht, deshalb lässt sich das nicht zurücknehmen.
- Kopieren schreibt in eine Datei `.<name>.pideck-part`, liest sie von der Platte zurück, vergleicht die Prüfsummen (BLAKE2b) und benennt erst dann um. Bricht es ab, setzt der nächste Versuch dort fort.
- Alles Langsame läuft in eigenen Threads: Ordner lesen (`folder.cpp`), Aufträge nacheinander (`transfers.cpp`). Die Dateiarbeit selbst (`fileops.cpp`) kennt keine Oberfläche und ist einzeln getestet.
- Sticks und Karten kommen über UDisks2, eingehängt mit den Rechten des Nutzers.
- Verschieben löscht die Quelle erst nach bestandener Prüfung.
- Ein zweiter Versuch weiß, was der erste geschafft hat und unter welchem Namen (`fileops::Attempt`). Angekommenes zählt nur, wenn es am Ziel noch in gleicher Größe liegt.
- Löschen legt lokal in den Papierkorb, auf dem NAS in einen Ordner `.papierkorb` der Freigabe.
- **Spiele vom NAS** (`games.cpp`): Die Bibliothek nimmt zusätzliche Ordner auf. Was auf einer Freigabe liegt, merkt sie sich in `~/.cache/pideck/far-games.json`, damit es auch ohne NAS zu sehen ist. Ab 100 MB fragt sie vor dem Start, ob das Spiel auf die SSD soll, denn dann beendet ein WLAN-Aussetzer es nicht. Geholt wird mit `Transfers`, samt allen Dateien, die ein Cue-Sheet nennt. Die Kopie steht danach in der Bibliothek an Stelle des Originals.
- **Fällt das NAS aus,** hängen nur Threads, die dafür da sind: `Folder` und `Transfers` haben eigene, der Rest der Oberfläche merkt nichts. Kopien unterscheiden am Fehlercode, ob ein Rechner weg ist (`fileops::isAway`), versuchen es dann alle fünf Sekunden und setzen an der Teildatei fort. Nach 15 Minuten ohne Fortschritt geben sie auf.

## Sicherung

`backup.*` schreibt mit `tar` ein Archiv je Sicherung (zstd, sonst gzip) in einen Ordner auf dem NAS, einem Stick oder einer anderen Platte. Ganz vorn liegt `pi-deck-backup.json` mit Zeit, Inhalt, den Programmen aus dem Katalog und der Liste der von Hand installierten Pakete. Nach dem Einspielen bietet Pi-Deck an, die fehlenden Programme wieder zu holen.

- **Teile:** Spielstände der bekannten Emulatoren und Speicherdateien neben den Spielen, Projekte ohne `node_modules`, `target` und Ähnliches, Dokumente, Bilder. Die Spiele selbst und Zugangsdaten (`/etc/pideck/credentials`) sind nicht dabei
- **Sicher geschrieben:** erst unter anderem Namen, dann einmal ganz gelesen, dann umbenannt. Bricht etwas ab, bleibt nichts Halbes liegen
- **Von selbst:** Alle 20 Minuten prüft die Oberfläche, ob ein Tag um ist, das Ziel antwortet und kein Spiel läuft
- **Zurück:** Das Archiv wird neben dem persönlichen Ordner ausgepackt, dann wandert Datei für Datei an ihren Platz. Ersetztes landet in `~/.local/share/pideck/before-<Zeit>`, neue Dateien bleiben
- Das Archiv ist nicht verschlüsselt. Wer das NAS lesen darf, kann auch die Sicherung lesen

## Austausch mit dem Handy

`door.*` ist ein kleiner Webserver in einem eigenen Thread, `exchange.*` sortiert, was ankommt. Er läuft nur, solange der Nutzer es will, und endet nach 15 Minuten ohne Zugriff.

- **Wer hineinkommt:** nur Adressen aus privaten Netzen. Der Code auf dem Bildschirm enthält einen Schlüssel mit 128 Bit, der als Cookie (`HttpOnly`, `SameSite=Strict`) weiterlebt. Wer die Adresse abtippt, braucht eine sechsstellige Zahl. Nach fünf falschen Versuchen gilt nur noch der Code. Mit jedem Start ist beides neu
- **Was ankommt** heißt so, wie es gesendet wurde, aber ohne Pfad, Steuerzeichen und führende Punkte. Nichts wird überschrieben oder ausgeführt. Abgebrochene Dateien verschwinden, und 500 MB bleiben auf der SSD immer frei
- **Warum niemand hereinkommt:** Die Seite prüft, ob eine Firewall den Port sperrt (Schalter `phone-door`) und ob Antworten an Nachbarn im eigenen Netz in einem Tunnel landen (`Exchange::tunnelTo`, fragt nur die Routen des Kernels). Hat ein anderes Gerät dieselbe Adresse (Befund `address-conflict`), steht das ebenfalls dort. Kommt nach 25 Sekunden niemand, nennt sie die Gründe, die beim Handy liegen
- **Was hinausgeht:** nur Dateien, die der Nutzer einzeln ausgewählt hat, angesprochen über ihre Nummer
- **Grenze:** Die Übertragung ist nicht verschlüsselt, denn für eine Adresse im Heimnetz gibt es kein Zertifikat, dem ein Handy ohne Warnung traut. Wer im selben WLAN mitliest, kann den Inhalt sehen. Der Assistent hat keinen Zugriff darauf
- Den Code zeichnet `qrcode.*` selbst, geprüft mit zwei Lesern für die Versionen 1 bis 10

## Fernzugriff

`pideck-session remote` (`crates/pideck-session/src/remote`) bringt den Bildschirm in den Browser eines Computers und macht ein Handy zu Touchpad, Tastatur und Controller. Es läuft als normaler Benutzer, nur solange es eingeschaltet ist, und spricht mit der Oberfläche (`ui/shell/src/remote.*`) über JSON-Zeilen. Die Seite liegt in `web`.

- **Bildschirm:** `wayvnc` startet erst, wenn jemand zuschaut, und endet mit dem Letzten, der geht. Es lauscht nur auf einem Socket im privaten Laufzeitordner. Der Dienst reicht die Daten durch eine WebSocket an noVNC im Browser weiter
- **Hänger:** `wayvnc` kann stehen bleiben, ohne zu enden. Der Kernel nimmt Verbindungen zu seinem Socket dann weiter an. Deshalb wartet der Dienst bei jedem Besuch auf die Begrüßung des Protokolls, fragt alle 5 Sekunden über den Steuerkanal nach und erwartet nach 12 Sekunden ein erstes Bild. Bleibt etwas davon aus, startet er `wayvnc` neu, und der Browser verbindet sich von selbst wieder. Wer 40 Sekunden auf kein Ping antwortet, gilt als gegangen
- **noVNC** 1.7.0 liegt unverändert in `third-party/novnc` (MPL-2.0). Das Paket von Debian brächte Teile von OpenStack und einen eigenen Dienst mit
- **Verschlüsselt:** immer TLS, mit einem eigenen Zertifikat, das gut zwei Jahre gleich bleibt. Der Browser warnt deshalb beim ersten Mal. Wer die Adresse ohne `https` eintippt, wird umgeleitet
- **Wer herein darf:** Der erste Besuch braucht den sechsstelligen Code oder den Schlüssel im QR-Code. Beide gelten für ein Gerät, danach gibt es neue. Nach fünf falschen Versuchen ist 30 Sekunden Pause, jedes Mal doppelt so lang. Der Schlüssel steht hinter der Raute der Adresse, der Browser schickt ihn also nicht mit der Adresse mit. Gemerkte Geräte haben ein Token im Cookie, auf dem Deck liegt nur dessen Prüfsumme
- **Nur nah:** private Netze und Tunnel. Fremde Seiten kommen nicht heran, weil die Herkunft jeder Anfrage stimmen muss
- **Eingaben:** Zeiger, Tasten und Controller sind Geräte des Kernels (uinput) und wirken wie echte, auch in Spielen. Text tippt `wtype`, das jedes Zeichen kann. Er geht über die Standardeingabe, damit er in keiner Prozessliste steht. Verlässt ein Handy das Netz, lässt der Dienst alles los
- **Zwischenablage:** geht über den eigenen Kanal statt über VNC, das nur westeuropäische Zeichen kennt. Übertragen wird nur, solange jemand den Bildschirm sieht, und nichts von vorher
- **Zu sehen:** Solange jemand zuschaut, steht das über allen Programmen

`tests/remote.py` besucht das Deck in der Testmaschine mit einem echten Chrome.

## Tag, Timer und Wetter

- **Timer und Wecker** liegen in der Oberfläche (`timers.cpp`), nicht im Systemdienst: Sie brauchen keine Rechte und gehören dem Nutzer. Sie überstehen einen Neustart der Oberfläche (`~/.config/pideck/timers.ini`). Ein Wecker aus dem ausgeschalteten Zustand ginge nur mit der Uhr des Pi und einer Pufferbatterie.
- **Klingeln** holt Pi-Deck nach vorn und führt danach zurück. Der Ton kommt über `pw-play`, ohne QtMultimedia.
- **Wetter** (`weather.cpp`): open-meteo.com, ohne Konto und Schlüssel. Abgefragt wird nur, wenn der Nutzer einen Ort gewählt hat, die Seite zu sehen ist und die Werte älter als 25 Minuten sind. Die Lage wird auf zwei Stellen gerundet, etwa einen Kilometer. Der Dienst ist für nichtkommerzielle Nutzung frei, seine Daten stehen unter CC BY 4.0. Darum nennt die Tagesansicht die Quelle.

## Unterwegs

`tunnels.cpp` liest eine Datei, wie `wg-quick` sie versteht, und legt daraus über D-Bus eine Verbindung im NetworkManager an. Der Schlüssel liegt danach nur dort, für den Benutzer unlesbar. Er kommt in keinen Befehl, keine Zwischendatei und kein Protokoll. Befehle in der Datei (`PostUp` und Ähnliche) werden nicht übernommen, die Oberfläche sagt es dazu.

„Von selbst“ schaltet nur beim Wechsel des Netzes, damit eine Entscheidung von Hand bis zum nächsten gilt. Zu Hause ist, was der Nutzer so nennt, und jedes Netz, in das der Tunnel führt und in dem das Deck schon ist. Dessen Weg bekommt außerdem eine hohe Metrik (2000), damit der direkte vorgeht. Sonst antwortet das Deck seinen Nachbarn durch den Tunnel, und eine Firewall dahinter verwirft halbe Verbindungen. Gemerkt werden nur die UUIDs der Verbindungen, keine Namen. Meldet NetworkManager eine Anmeldeseite, wartet der Tunnel. Ob die Gegenstelle antwortet, weiß NetworkManager nicht, „An“ heißt also nur: eingerichtet.

## KI-Assistent

Drei Teile, die unabhängig voneinander nützen:

1. **Befunde:** `pideckd` sucht mit festen Regeln nach den üblichen Problemen (`crates/pideck-core/src/health.rs`) und kennt zu den meisten eine Abhilfe. Läuft ohne KI. Was der Nutzer ausblendet, merkt sich der Dienst mit der Schwere, wird es schlimmer, erscheint es wieder. Der Assistent sieht es als `hidden` und spricht es von sich aus nicht an, ausblenden darf er selbst nichts.
2. **MCP-Server:** `pideckctl mcp` bietet einem Assistenten Werkzeuge an, auf Standardein- und -ausgabe und mit den Rechten des Benutzers. Es ist ein Unterbefehl statt eines eigenen Programms, damit er sich die Verbindung zum Dienst mit der Kommandozeile teilt und über SSH nichts Weiteres braucht.
3. **Gespräch:** Die Oberfläche startet für jede Frage Claude Code (`claude --print`) ohne dessen eigene Werkzeuge. Es sieht nur die des MCP-Servers, also weder Shell noch Dateien.

### Wer entscheidet

Jeder Wunsch des Assistenten kommt als eine von wenigen festen Anfragen (`assistant::Request`) über `Assistant.Propose` beim Dienst an. Alle anderen D-Bus-Aufrufe weisen den Assistenten ab.

| Stufe | Bedeutung |
|---|---|
| Aus | kein Zugriff |
| Nur lesen | Messwerte, Dienste, gefilterte Protokolle, Verlauf |
| Vor Änderungen fragen | Vorschlag erscheint auf jeder Seite, ausgeführt wird er nach „Erlauben“ |
| Kleines selbst beheben | Umkehrbares ohne Neustart und ohne Übertakten sofort, alles andere wie oben |

- Die Stufe prüft `pideckd`, nicht das Modell. Seine eigene Stufe, Warnungen und Updates kann der Assistent nicht ändern.
- „Kleines selbst beheben“ gilt nur für den Benutzer, der die Stufe gewählt hat.
- Neu starten kann er nur Dienste, die ausgefallen sind. Abschalten kann er nur, was auch die Seite „Dienste“ anbietet, nie Netzwerk oder SSH. Ohne Rückfrage geht das auf der höchsten Stufe nur für die feste Liste entbehrlicher (`services::OPTIONAL`).
- Takt und Spannung laufen immer über den Probestart, installiert wird nur aus dem Katalog. Programme entfernen kann er vorschlagen, aber nie selbst.
- Name, Zeitzone, SSH, Sitzung und System-Updates kann er vorschlagen, aber nie selbst ausführen, auch nicht auf der höchsten Stufe.
- Im Banner beschreibt die erste Zeile die Änderung in den Worten von Pi-Deck. Nur die Begründung stammt vom Modell und bleibt einzeilig, damit sie sich nicht als Teil der Oberfläche ausgeben kann.
- **Grenze:** Ein Programm mit Shell-Zugriff im Namen des Benutzers könnte `pideckctl ai allow` selbst aufrufen. Das Gespräch in der Oberfläche hat keine Shell. Für Sitzungen vom Handy verbietet `pideckctl ai remote` den Befehl in den Regeln von Claude Code.

### Was hinausgeht

- Der MCP-Server ersetzt Passwörter, Schlüssel, Adressen, WLAN-Namen, Hostnamen und Benutzernamen (`redact.rs`), bevor er antwortet. Gleiche Adressen bekommen gleiche Platzhalter, damit Protokolle lesbar bleiben.
- Protokolle kommen mit dem Hinweis, dass sie Daten sind, und ein Eintrag bleibt eine Zeile. `tests/assistant.py` prüft mit einem manipulierten Eintrag, dass sich dadurch nichts ändert.
- Antworten zeigt die Oberfläche ohne Bilder und HTML. Ein Bild würde sonst von einer fremden Adresse geladen und könnte etwas hinaustragen.

### Zugang

Pi-Deck bietet keinen eigenen Claude-Login an. Jeder Nutzer installiert Claude Code selbst, zum Beispiel aus dem Katalog, und meldet sich dort an. Grundlage: <https://code.claude.com/docs/en/legal-and-compliance>. Wie man vom Handy aus hilft, steht in [KI.md](KI.md).

Ohne KI funktioniert alles andere unverändert. Ein lokales Modell auf einem PC im Heimnetz ist noch offen.

## Quellen

- `tryboot` und `config.txt`: <https://www.raspberrypi.com/documentation/computers/config_txt.html>
- Suspend-to-RAM (Vorschau): <https://www.raspberrypi.com/news/suspend-to-ram-comes-to-raspberry-pi-5>
- Hangover: <https://github.com/AndreRH/hangover>
- Steam für ARM64: <https://docs.armbian.com/software/steam/>, <https://github.com/armbian/configng/issues/941>
- MCP in Claude Code: <https://code.claude.com/docs/en/mcp>
