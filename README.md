<img src="assets/logo/symbol.svg" width="72" alt="">

# Pi-Deck

Eine Oberfläche, die aus einem Raspberry Pi 5 mit 7-Zoll-Touchdisplay einen Handheld macht: Spiele, Tuning, Dateien, Systempflege und ein KI-Assistent, bedienbar mit Finger, Tastatur oder Controller.

> **Stand: im Aufbau.** Die Grundlagen laufen auf dem ersten Gerät. Was davon schon auf echter Hardware bestätigt ist, steht im [Projektplan](docs/PLAN.md).

![Startseite](docs/bilder/start.jpg)

| Spiele | Streaming |
|---|---|
| ![Bibliothek](docs/bilder/spiele.jpg) | ![Streaming](docs/bilder/streaming.jpg) |
| **Takt** | **Assistent** |
| ![Takt](docs/bilder/takt.jpg) | ![Befunde](docs/bilder/befunde.jpg) |
| **Helles Aussehen** | **Anmelden** |
| ![Helles Aussehen](docs/bilder/hell.jpg) | ![Anmelden](docs/bilder/anmeldung.jpg) |

Die Bilder stammen aus der Simulation, die Spiele darin sind erfunden.

## Was es kann

- **Ganze Oberfläche:** eigene Sitzung ohne Desktop, offene Programme wechseln, Griff am Rand zurück. Oder als Programm auf dem Desktop
- **Spiele:** Bibliothek nach Konsolen, eigene Touch-Tasten, Controller, Profil pro Spiel, anhalten beim Verlassen, Streaming vom PC mit Moonlight
- **Dateien:** zwei Seiten nebeneinander, NAS über SMB, USB, Austausch mit dem Handy per QR-Code
- **Code:** Projekte mit Stand aus Git, Editor, Terminal, Claude Code und serieller Monitor
- **Kamera:** Fotos und Videos mit der Kamera am Flachbandkabel, mit Drehung, Zoom und Selbstauslöser
- **Tuning:** Takt mit Probestart und automatischer Grenzsuche, Lüfterkurve, Profile, Leistungsmonitor, Schalter fürs System
- **Entdecken:** Emulatoren, Browser, Werkzeuge, Dienste und andere Desktops mit einem Fingertipp
- **Aufräumen:** entfernt, was auf einem Handheld nur Platz kostet, und schaltet unnötige Dienste ab. Der Verlauf holt alles zurück
- **System:** Monitor, Prozesse, WLAN, Bluetooth, Ton, Bildschirme, SSH, Updates und tägliche Sicherung
- **Unterwegs:** Tunnel mit WireGuard nach Hause, auf Wunsch in fremden Netzen von selbst
- **Suche:** Super + Leertaste findet Programme, Spiele, Dateien, Projekte und Einstellungen
- **KI-Assistent:** erkennt Probleme, erklärt sie und behebt sie nach Freigabe, auch [vom Handy aus](docs/KI.md)
- **Selbsttest:** prüft Messwerte, Lüfter, SSD, Bildschirm, Touch, Ton und Kamera und schreibt einen Bericht
- **Verlauf:** fast jede Änderung am System lässt sich zurücknehmen

## Installieren

Voraussetzung ist ein Raspberry Pi 5 mit Debian 13 oder Raspberry Pi OS „Trixie“, 64 Bit.

```bash
curl -fsSL https://raw.githubusercontent.com/Screase3D/Pi-Deck/main/install.sh | bash
```

Das Skript lädt das neueste Release, vergleicht die Prüfsumme und installiert das Paket mit `apt`. Es läuft ohne Root und fragt selbst nach dem Passwort. Wer vorher hineinsehen will, lädt es herunter, liest es und startet es dann mit `bash install.sh`.

| Option | Wirkung |
|---|---|
| `--version 0.3.0` | eine bestimmte Version |
| `--uninstall` | Pi-Deck samt Einstellungen entfernen |
| `--yes` | keine Rückfragen |

Von Hand geht es auch: Paket bei den [Releases](https://github.com/Screase3D/Pi-Deck/releases) laden und `sudo apt install ./pideck_*_arm64.deb` ausführen.

Die Oberfläche steht danach als „Pi-Deck“ im Startmenü oder startet mit `pideck-shell`. Neue Versionen bietet sie unter „System“, „Updates“ an.

### Ohne Desktop

„System“, „Einstellungen“, „Gerät“, „Pi-Deck statt Desktop“. Danach startet das Deck direkt in Pi-Deck, und Programme öffnen sich, ohne dass ein Desktop zu sehen ist. Zurück geht es an derselben Stelle, auf dem Anmeldebildschirm in der Auswahl der Sitzung oder per SSH mit `sudo pideckctl system session plasma`.

| Taste | Wirkung |
|---|---|
| Super | vom Programm zu Pi-Deck und wieder zurück |
| Super + Leertaste | Suche über alles, rechnet auch und führt mit `>` Befehle aus |
| Super + E | Dateien |
| Super + C | Code |
| Super + T | Terminal |
| Super + K | Bildschirmtastatur |
| Super + P oder Druck | Bildschirmfoto |
| Super + L | Sperren |
| Super + R | Bildschirm aufnehmen, noch einmal gedrückt endet die Aufnahme |
| Super + O | Messwerte über dem Programm |
| Alt + Tab | nächstes Fenster |
| Super + ← oder → | Fenster in die linke oder rechte Hälfte, Super + ↑ füllt den Bildschirm wieder |
| Alt + F4 | Fenster schließen |

Nach dem Entfernen regelt wieder der Kernel den Lüfter, und der Takt steht nach dem nächsten Neustart auf dem Standard.

## Ausprobieren ohne Pi

```bash
cargo build --workspace
target/debug/pideckd --simulate &
target/debug/pideckctl --simulate status --watch

cmake -S ui -B build/ui && cmake --build build/ui --parallel "$(nproc)"
PATH=$PWD/target/debug:$PATH build/ui/shell/pideck-shell --simulate
```

## Unterlagen

- [Projektplan](docs/PLAN.md)
- [Architektur](docs/ARCHITEKTUR.md)
- [Hardware und Vorprüfung](docs/HARDWARE.md)
- [Design](docs/design/README.md)

Pi-Deck ist ein privates Projekt und steht in keiner Verbindung zu Raspberry Pi, Valve oder Anthropic.
