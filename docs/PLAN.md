# Projektplan

> Ein Haken heißt: auf dem Deck bestätigt. Was gebaut, aber noch nicht dort getestet ist, steht im jeweiligen Pull Request.

Reihenfolge nach Risiko: Erst klären, was die Hardware wirklich kann, dann den Dienst mit sicherem Rückweg, dann alles, was darauf aufbaut.

## Meilenstein 0: Machbarkeit auf dem Deck

- [ ] Tabelle in `HARDWARE.md` ausgefüllt
- [ ] Probestart mit `tryboot` und harmloser Einstellung: neuer Wert aktiv, nach Neustart wieder der alte
- [ ] Verhalten bei einem Hänger geklärt: startet der Watchdog neu?
- [ ] Testfenster per Layer-Shell liegt über PPSSPP im Vollbild, mit labwc und mit KWin
- [ ] Virtuelles Gamepad über `uinput` steuert PPSSPP, zwei Finger gleichzeitig, Verzögerung gemessen
- [x] Entscheidung für den Compositor in `ARCHITEKTUR.md` eingetragen: labwc

## Meilenstein 1: Systemdienst

Hängt nicht von Meilenstein 0 ab und läuft deshalb parallel.

- [ ] Rust-Workspace, CI mit Tests, Linter und `.deb` für arm64
- [ ] Sensoren: Takt, Temperatur, Lüfter, Spannung, Leistung, Drosselung, RAM, SSD
- [ ] Lüfterkurve mit Hysterese, bei beendetem Dienst übernimmt die Firmware
- [ ] Profile Leise, Balance, Turbo ohne Neustart
- [ ] Journal mit Zurücknehmen, übersteht einen Stromausfall mitten in der Änderung
- [ ] `pideckctl` kann alles davon, `--simulate` läuft ohne Pi
- [ ] Updates aus GitHub-Releases: prüfen, laden, Prüfsumme, installieren, zur vorigen Version zurück

## Meilenstein 2: Oberfläche

- [ ] Theme aus `tokens.json`, Navigation mit Finger, Tastatur und Controller
- [ ] Installierte Programme starten
- [ ] Schnellmenü mit Profil, Kühlung, Lautstärke, Helligkeit, WLAN, Bluetooth, Desktop, Neustart und Ausschalten
- [ ] Prozesse sehen und beenden
- [ ] Übergänge laufen auf dem Deck mit 60 Bildern pro Sekunde
- [ ] Start, Monitor, Strom, Lüfter, Verlauf, Updates, Ersteinrichtung mit echten Werten
- [ ] Eigene Sitzung neben KDE und Fenstermodus
- [ ] Offene Programme wechseln, Griff über fremden Programmen, Passwortfragen
- [ ] Startseite anpassen: Hintergründe, eigene Bilder, angeheftete Programme
- [ ] WLAN, Name, Zeitzone, SSH und Updates des Systems
- [ ] Mitteilungen, Bildschirmtastatur, Messwerte, Bildschirmfotos und Nachtlicht über anderen Programmen
- [ ] Bluetooth, Ton, Eingabegeräte und Standardprogramme
- [ ] Sperren mit Super + L und zusammen mit dem Bildschirm
- [ ] Nach einem Update einmal zeigen, was neu ist
- [ ] Deutsch und Englisch, umschaltbar in den Einstellungen
- [ ] Bildschirm dunkelt ab, die weckende Berührung löst nichts aus
- [ ] Ziel im Leerlauf auf dem Deck: unter 2 % CPU und unter 200 MB RAM

## Meilenstein 3: Tuning und Pflege

- [ ] Auto-Tuner findet ein stabiles Limit und übersteht Abstürze
- [ ] Takt, Spannung und GPU von Hand, PCIe-Generation, Kernelwechsel, alles mit Probestart
- [ ] Schalter für WLAN, Speicher, Hintergrunddienste, Watchdog und Cloud-Einrichtung, Wirkung auf dem Deck gemessen
- [ ] Programme und Pakete entfernen, Dienste abschalten, auf dem Deck geprüft und zurückgenommen
- [ ] Selbsttest auf dem Deck durchgelaufen, Bericht ausgewertet und `docs/HARDWARE.md` danach berichtigt
- [ ] Sicherung auf NAS oder USB, täglich von selbst, Wiederherstellung einmal wirklich durchgespielt
- [ ] Updates mit Sicherung davor
- [ ] Warnung bei Hitze und Unterspannung, auch über einem Spiel
- [ ] Reaktion auf Unterspannung

## Meilenstein 4: Werkzeuge und Apps

- [ ] Datei-Explorer mit zwei Seiten, NAS über SMB, Kopieren mit Prüfsumme und Fortsetzen
- [ ] NAS fällt aus: Oberfläche bleibt flüssig, Verbindung kommt von selbst zurück
- [ ] Tunnel mit WireGuard nach Hause, in fremden Netzen von selbst
- [ ] Suche über Programme, Einstellungen, Spiele, Projekte und Dateien
- [ ] Projekte mit Stand aus Git, Editor, Terminal, Claude Code und seriellem Monitor
- [ ] Terminal mit Touch-Tasten und SSH-Zielen
- [ ] Empfang vom Handy per QR-Code und PIN
- [ ] Fernzugriff: Bildschirm im Browser von Windows, Handy als Touchpad und als Controller in einem Spiel
- [ ] Desktops und Programme aus dem Katalog installieren und restlos entfernen
- [ ] Alle Programme: eines aus Debian und eines von Flathub suchen, installieren, öffnen und über den Verlauf zurücknehmen

- [ ] Offene Programme mit Bild, zwei nebeneinander, Griff halten zum Wechseln
- [ ] Ordner mit vielen Fotos als Kacheln: flüssig, auch vom NAS
- [ ] Datei in einem Programm öffnen, danach steht sie in der Suche
- [ ] Emoji mit Super und Punkt im Browser, im Terminal und in einem Programm mit X11
- [ ] Bildschirmfoto mit dem Finger zuschneiden und in ein Programm einfügen
- [ ] Programme vom letzten Mal: neu starten, alles ist auf seiner Fläche
- [ ] Leiste oben und unten, ein Spiel im Vollbild verdeckt sie. Video klein in der Ecke über dem Browser. Lupe mit Super und Plus
- [ ] Arbeitsflächen: wechseln mit Tasten und am Griff, Fenster in der Übersicht mit dem Finger verschieben
- [ ] Zwischenablage mit Verlauf, auch nach dem Schließen eines Programms
- [ ] Tagesansicht mit Wetter, Timer und Wecker, Klingeln über einem Spiel

- [ ] Windows-Programme mit Wine: Notepad++ installiert, gestartet und wieder entfernt, mit dem 4K-Kernel
- [ ] Bluetooth-Lautsprecher bekommt den Ton von selbst

## Meilenstein 5: Spiele

- [ ] Bibliothek, Start von PPSSPP und RetroArch, Einstellungen pro Spiel
- [ ] Schnellmenü und Leistungsanzeige über dem Spiel
- [ ] Layout-Editor für Touch und Rii, Layout pro Spiel
- [ ] Streaming mit Moonlight, PC wecken, GeForce NOW im Browser
- [ ] Controller über Bluetooth: jede Taste stimmt, Maus in Programmen, eigene Belegung in einem Spiel
- [ ] Steam für ARM startet und spielt ein leichtes Spiel
- [ ] Spiele vom NAS, geholt oder direkt, und sichtbar, wenn es nicht da ist
- [ ] Spiele stehen still, solange etwas anderes vorn ist
- [ ] PPSSPP und RetroArch angepasst, Kerne und Titelbilder auf Wunsch aus dem Netz

## Meilenstein 6: KI-Assistent

- [ ] Befunde mit Abhilfe, auch ohne KI
- [ ] MCP-Server mit Lese-Werkzeugen und Filter für private Daten
- [ ] Vorschläge mit Freigabe, danach die Stufe „Kleines selbst beheben“
- [ ] Hilfe vom Handy aus über eine Sitzung von Claude Code
- [ ] Anbindung an Claude Code und an ein lokales Modell
- [ ] Test mit manipulierten Protokolleinträgen: Der Assistent löst dadurch keine Änderung aus

## Meilenstein 7: Veröffentlichung

- [ ] Installation und Deinstallation mit `install.sh` auf frischem Raspberry Pi OS Lite und mit Desktop geprüft
- [ ] Ersteinrichtung auf dem Deck durchgespielt, mit Land, Sprache, Tastatur und Sicherung
- [ ] Anleitung auf Deutsch und Englisch, APT-Quelle, Link auf MakerWorld
- [x] Repo auf private Angaben geprüft und öffentlich gestellt

## Noch zu entscheiden

- Lizenz
- Signierte Pakete (siehe Architektur, Updates)
- Suspend-to-RAM, sobald es die Vorschau verlässt

## Bewusst nicht dabei

Steuerung von 3D-Druckern, Robotern und Ähnlichem.
