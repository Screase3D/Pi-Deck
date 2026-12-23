# Änderungen

Der Abschnitt der jeweiligen Version erscheint als Text im GitHub-Release und im Update-Werkzeug.

## 0.4.1

- Behoben: Claude Code ließ sich nicht aus dem Katalog installieren, weil die Prüfung des Schlüssels abbrach
- Takt: Neben der Zahl steht jetzt, was nach dem Probestart gilt. Die Zahl selbst kommt direkt vom Kernel

## 0.4.0

Ein Assistent, der das Deck kennt, und viel mehr Einstellungen.

- Befunde: findet Unterspannung, Hitze, SSD-Fehler, ausgefallene Dienste und einen langsamen Start, meist mit „Beheben“ daneben. Ganz ohne KI
- Gespräch mit Claude: sieht Messwerte und Protokolle, erklärt und schlägt vor. Du entscheidest über jede Änderung und kannst sie zurücknehmen
- Hilfe vom Handy aus über eine Sitzung von Claude Code auf dem Deck
- Warnungen bei Hitze und Unterspannung, auch über einem Spiel
- Einstellungen in Gruppen, neu: Sprache, Wert neben der Uhr, erste Seite, Bildschirm abdunkeln, Mauszeiger ausblenden, Hitzewarnung, Suche nach Updates
- Claude Code im Katalog
- Behoben: Knöpfe unter einem Dialog oder dem Schnellmenü reagierten auf Berührungen

## 0.3.0

Flüssiger, schneller zu erreichen und mit Übertakten.

- Übergänge zwischen den Seiten, ein Auswahlrahmen, der mitgleitet, und ein Schnellmenü, das am Finger hängt
- Schnellmenü mit Lautstärke, Helligkeit, WLAN und Bluetooth
- Takt: CPU, GPU und Spannung einstellen. Neue Werte gelten erst nur für einen Start, danach entscheidest du
- Auto-Tuner sucht das höchste stabile Limit und macht nach einem Absturz von selbst weiter
- Belastungstest, der auch Rechenfehler findet
- Entdecken: Emulatoren, Browser, Medien, Werkzeuge und Desktops installieren und wieder entfernen
- Prozesse ansehen und beenden
- Einstellungen: weniger Bewegung, Bildrate anzeigen, Start mit dem System
- `install.sh` installiert, aktualisiert und entfernt Pi-Deck

## 0.2.0

Die Oberfläche ist da.

- Start mit deinen installierten Programmen, Zustand und Profil
- Lüfterkurve zum Ziehen, auch mit den Pfeiltasten
- Strom: Verbrauch, Spannung und Laufzeit an der Powerbank
- Monitor für Kerne, GPU, RAM und SSD
- Verlauf und Updates zum Antippen
- Schnellmenü mit Profil, Kühl halten, Desktop, Neustart und Ausschalten
- Alles geht mit Touch und mit der Tastatur, auf Deutsch und Englisch

## 0.1.0

Erste Version zum Ausprobieren: der Systemdienst und die Kommandozeile `pideckctl`.

- Lüfterkurve mit Hysterese, drei Vorlagen und eigener Kurve
- Profile Leise, Balance und Turbo ohne Neustart
- Takt, Temperatur, Lüfter, Spannung, Leistung, Drosselung, RAM und SSD
- Verlauf: jede Änderung lässt sich zurücknehmen, auch nach einem Stromausfall
- Updates direkt von GitHub
- `pideckctl doctor` sammelt die Angaben für die Hardware-Tabelle
