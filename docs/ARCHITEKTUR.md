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
| `ui/shell` | Oberfläche, als eigene Sitzung oder als Fenster | Benutzer |
| `ui/overlay` | Schnellmenü, Leistungsanzeige und Touch-Tasten über dem Spiel | Benutzer, Zugriff auf `uinput` |
| `packaging/` | `.deb`, systemd-Units, polkit-Regeln, Sitzungsdateien | |

## Systemdienst

D-Bus-Name `io.github.screase3d.PiDeck1`, alles unter einem Objektpfad:

| Interface | Methoden | Signale |
|---|---|---|
| `Sensors` | `Snapshot`, `History`, `Machine` | |
| `Settings` | `Get`, `Set` | `Changed` |
| `Journal` | `List`, `Undo` | |
| `Boot` | `Status`, `TryOut`, `Keep`, `Cancel`, `Search`, `Test` | |
| `Updates` | `Status`, `Check`, `Install` | `StatusChanged` |

Strukturierte Daten gehen als JSON über den Bus. So benutzen Oberfläche, Kommandozeile und MCP-Server dasselbe Format, und die Kodierung ist in `pideck-core` mit Tests festgehalten. Weitere Bereiche (Pakete, NAS) kommen mit ihren Meilensteinen dazu.

Jede Änderung ist „diese Einstellung bekommt diesen Wert“ (`Setting`). Damit hat jede einen Rückweg: den vorigen Wert.

Lesen darf jeder angemeldete Benutzer. Ändern braucht eine polkit-Aktion, die am Gerät ohne Passwort erlaubt ist, über SSH ein Administrator-Passwort oder `sudo`. Eingriffe mit Risiko (Boot, Pakete entfernen) fragen immer nach.

### Journal

Jede Änderung wird vor der Ausführung gespeichert: Zeit, Auslöser (Oberfläche, CLI, KI), Operation, alter Wert, neuer Wert, Neustart nötig, Rückweg. Ablage in SQLite unter `/var/lib/pideck/`, geänderte Dateien zusätzlich als Kopie. „Zurücknehmen“ ist selbst eine Änderung und steht ebenfalls im Journal.

Startet der Dienst und findet einen Eintrag, der nie fertig wurde, war der Strom weg oder der Dienst ist abgestürzt. Dann stellt er den alten Wert wieder her.

### Bootconfig und Auto-Tuner

- Pi-Deck schreibt nur in einen markierten Block am Ende der `config.txt` und lässt den Rest in Ruhe. Die erste Fassung bleibt als `config.txt.before-pideck` liegen. Eigene Zeilen des Nutzers, die dasselbe einstellen, zeigt die Oberfläche an.
- **Ein Block statt `include`:** Für den Probestart entsteht `tryboot.txt` als vollständige Kopie der `config.txt` mit dem neuen Block. Übernommen wird danach derselbe Text. So gilt genau das, was ausprobiert wurde.
- `SetRebootParameter("0 tryboot")` über logind lädt `tryboot.txt` genau einmal. Nach jedem weiteren Neustart gilt wieder die normale `config.txt`.
- Direkt in die `config.txt` kommen nur die Werte eines laufenden Probestarts und die Standardwerte. Alles andere lehnt der Dienst ab, auch beim Zurücknehmen aus dem Verlauf.
- Ein Probestart steht nicht im Verlauf, weil er nichts dauerhaft ändert. Der Verlauf beginnt mit dem Übernehmen.
- Der Stand steht vor jedem Neustart in `boot.json`. Kommt das Deck mit den alten Werten zurück, gilt der Probestart als abgestürzt.
- **Stresstest:** Ein eigener Prozess lastet alle Kerne aus (Fließkomma, Speicher, SHA-256) und vergleicht jedes Ergebnis mit dem bekannten richtigen. Rechenfehler zeigen einen zu hohen Takt lange vor dem Absturz. Unterspannung, Drosselung und 84,5 °C beenden ihn ebenfalls. Der eigene Prozess schützt den Dienst und damit den Lüfter.
- **Auto-Tuner:** Zustandsautomat in `tuner.rs`. Er prüft zuerst den Standardtakt, geht dann in 100-MHz-Schritten hoch, gibt bei Rechenfehlern in Schritten von 15 mV mehr Spannung und testet das Ergebnis 10 Minuten lang. Nach höchstens 30 Neustarts ist Schluss. Das Ergebnis läuft als Probestart, bis der Nutzer es behält.
- Während eines Probestarts schaltet der Dienst den Hardware-Watchdog über systemd ein, falls er aus ist. Hängt das Deck schon vor dem Start von Linux, hilft nur Aus- und Einschalten.
- Spannung nur über `over_voltage_delta`, damit die dynamische Regelung aktiv bleibt. Kein `force_turbo`.
- Der gefundene Takt ist die Obergrenze. Profile begrenzen darunter über `scaling_max_freq` und brauchen deshalb keinen Neustart.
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
- Der Dienst sieht einmal am Tag nach, installiert aber nie von selbst.
- **Privates Repo:** Solange es privat ist, braucht der Dienst einen Token mit Lesezugriff in `/etc/pideck/credentials/github-token`. Öffentlich geht es ohne.
- **Offen:** Die Prüfsumme schützt vor Übertragungsfehlern, aber nicht vor einem übernommenen GitHub-Konto. Vor der Veröffentlichung kommt eine Signatur mit eigenem Schlüssel dazu.

### Programme

Der Katalog ist eine feste Liste im Dienst (`crates/pideck-core/src/catalog.rs`). Über D-Bus kommt nur die Kennung eines Eintrags, nie ein Paketname, eine Adresse oder ein Befehl.

| Quelle | Wofür | Warum |
|---|---|---|
| Debian Trixie | alles, was dort liegt | Regel, Updates kommen mit dem System |
| Flathub | PPSSPP, RetroArch, Moonlight | PPSSPP und Moonlight fehlen in Trixie, RetroArch ist dort älter |
| Hersteller | Google Chrome für ARM64, Claude Code | gibt es nur dort. Chrome richtet seine Updatequelle selbst ein, die von Claude Code legt der Dienst an, wenn der Schlüssel den bekannten Fingerabdruck hat |

- **Vorher fragen:** `apt-get --simulate` und `--print-uris` liefern Zahl und Größe der Pakete. Würde eine Installation etwas entfernen, lehnt der Dienst sie ab.
- **Ausführen:** eigene Einheit `pideck-packages` über `systemd-run`, weil `pideckd` selbst nicht ins System schreiben darf. Immer nur ein Auftrag, mit festen Argumentlisten und ohne Shell.
- **Zurücknehmen:** Das Journal merkt sich, welche Pakete mit einem Programm neu kamen. Beim Entfernen gehen genau diese mit, sofern sie nach Auskunft von apt niemand sonst braucht. Bei Flatpak bleiben Spielstände und die Laufzeitumgebung.
- **Abbruch:** Nach einem Stromausfall steht der Eintrag als unterbrochen im Verlauf. Repariert wird nichts von selbst, die Liste zeigt immer, was wirklich installiert ist.
- **Herkunft prüfen:** apt und Flatpak prüfen Signaturen. Chrome kommt über HTTPS direkt von Google, und das Paket muss den erwarteten Namen tragen.

Pi-Apps wird nicht eingebunden: Dessen Skripte laufen mit vollen Rechten und haben keinen Rückweg, den der Dienst garantieren könnte.

### Warnungen

Der Dienst warnt, wenn die Temperatur fünf Sekunden über der eingestellten Grenze liegt, wenn die Spannung einbricht und wenn die Firmware drosselt. Kurze Einbrüche zwischen zwei Messungen erkennt er am Gedächtnis der Firmware (`get_throttled`). Das D-Bus-Signal `Sensors.Alert` kommt auch, während ein anderes Programm vorn ist, dann als Benachrichtigung des Desktops. Die letzten 50 Warnungen bleiben in `alerts.json`. Während eines Belastungstests schweigt er.

### Strom

`vcgencmd pmic_read_adc` liefert die Eingangsspannung und die Werte der einzelnen Schienen, `get_throttled` die Ereignisse. Display, USB und Wandlerverluste misst der Pi nicht. Dieser Anteil wird über einen einstellbaren Grundwert geschätzt und in der Oberfläche so benannt. Das PD-Modul meldet keinen Akkustand, die Restlaufzeit ergibt sich aus Kapazität und Verbrauch.

## Oberfläche

`pideck-shell` ist ein normales Programm ohne besondere Rechte. Alles am System läuft über `pideckd`.

- Der C++-Teil unter `ui/shell/src` ist klein: Verbindung zum Dienst (`Daemon`), installierte Programme (`Programs`, `launcher`), Einstellungen der Oberfläche (`Prefs`), Abmelden und Ausschalten über logind (`Session`), Fokus mit den Pfeiltasten (`Navigator`), Abdunkeln und Mauszeiger (`Idle`) und zwei gezeichnete Elemente (`LineShape`, `Meter`). Alles Sichtbare ist QML.
- `Theme.qml` enthält als einzige Datei Farben und Maße, `Fmt.qml` macht aus Werten Text.
- Alle Aufrufe an den Dienst sind asynchron. Dateien liest und schreibt ein eigener Thread. Einzige Ausnahme sind die Einstellungen der Oberfläche, die einmal vor dem ersten Bild geladen werden.
- Gezeichnet wird für 1024 × 600, größere Bildschirme vergrößern das Ganze.
- Liegt ein anderes Programm davor, fragt die Oberfläche keine Messwerte ab.
- Antwortet der Dienst nicht, verschwinden die Messwerte. Alte Zahlen sehen nie aus wie aktuelle.
- Nach einem Update läuft das Fenster noch mit der alten Version und bietet den Neustart an.
- `tests/interface.sh` öffnet jede Seite mit simuliertem Pi, speichert Bilder und schlägt bei jeder QML-Warnung fehl.

## Sitzung und Overlay

Im Handheld-Modus startet eine eigene Wayland-Sitzung mit der Shell im Vollbild. KDE bleibt daneben installiert. Das Overlay liegt per Layer-Shell über dem Spiel und erzeugt über `uinput` ein virtuelles Gamepad. So gilt ein Touch-Layout für PPSSPP, RetroArch und Moonlight gleichermaßen.

**Offen:** labwc oder KWin als Compositor. Entscheidung in Meilenstein 0 nach Latenz, Vollbildverhalten und Speicherbedarf.

## Dateien und NAS

- SMB zuerst, NFS danach. Getestet wird gegen OpenMediaVault.
- `pideckd` legt je Freigabe eine Mount- und eine Automount-Unit an: Verbindung erst beim Zugriff, Trennung bei Leerlauf, `soft`, damit nichts hängt, wenn das WLAN weg ist.
- Zugangsdaten liegen in `/etc/pideck/credentials/`, nur für Root lesbar.
- Kopieren schreibt in eine temporäre Datei, vergleicht die Prüfsumme und benennt erst dann um. Abgebrochene Übertragungen lassen sich fortsetzen.
- Verschieben löscht die Quelle erst nach bestandener Prüfung.
- Löschen legt lokal in den Papierkorb, auf dem NAS in einen Ordner `.papierkorb` der Freigabe.
- Spiele lassen sich vom NAS in die Bibliothek aufnehmen. Vor dem Start werden sie auf die SSD kopiert, damit ein WLAN-Aussetzer das Spiel nicht beendet.

## KI-Assistent

Drei Teile, die unabhängig voneinander nützen:

1. **Befunde:** `pideckd` sucht mit festen Regeln nach den üblichen Problemen (`crates/pideck-core/src/health.rs`) und kennt zu den meisten eine Abhilfe. Läuft ohne KI.
2. **MCP-Server:** `pideckctl mcp` bietet einem Assistenten Werkzeuge an, auf Standardein- und -ausgabe und mit den Rechten des Benutzers. Es ist ein Unterbefehl statt eines eigenen Programms, damit er sich die Verbindung zum Dienst mit der Kommandozeile teilt und über SSH nichts Weiteres braucht.
3. **Gespräch:** Die Oberfläche startet für jede Frage Claude Code (`claude --print`) ohne dessen eigene Werkzeuge. Es sieht nur die des MCP-Servers, also weder Shell noch Dateien.

### Wer entscheidet

Jeder Wunsch des Assistenten kommt als eine von sieben festen Anfragen (`assistant::Request`) über `Assistant.Propose` beim Dienst an. Alle anderen D-Bus-Aufrufe weisen den Assistenten ab.

| Stufe | Bedeutung |
|---|---|
| Aus | kein Zugriff |
| Nur lesen | Messwerte, Dienste, gefilterte Protokolle, Verlauf |
| Vor Änderungen fragen | Vorschlag erscheint auf jeder Seite, ausgeführt wird er nach „Erlauben“ |
| Kleines selbst beheben | Umkehrbares ohne Neustart und ohne Übertakten sofort, alles andere wie oben |

- Die Stufe prüft `pideckd`, nicht das Modell. Seine eigene Stufe, Warnungen und Updates kann der Assistent nicht ändern.
- „Kleines selbst beheben“ gilt nur für den Benutzer, der die Stufe gewählt hat.
- Neu starten kann er nur Dienste, die ausgefallen sind. Abschalten kann er nur Dienste aus einer festen Liste entbehrlicher (`services::OPTIONAL`), nie Netzwerk oder SSH.
- Takt und Spannung laufen immer über den Probestart, Programme nur aus dem Katalog.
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
- MCP in Claude Code: <https://code.claude.com/docs/en/mcp>
