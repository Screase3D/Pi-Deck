<img src="assets/logo/symbol.svg" width="72" alt="">

# Pi-Deck

Eine Oberfläche, die aus einem Raspberry Pi 5 mit 7-Zoll-Touchdisplay einen Handheld macht: Spiele, Tuning, Dateien, Systempflege und ein KI-Assistent, bedienbar mit Finger, Tastatur oder Controller.

> **Stand: im Aufbau.** Systemdienst und Oberfläche mit Lüfterkurve, Übertakten, Strommonitor, Programmkatalog, Verlauf und Updates sind gebaut, aber noch nicht auf dem Gerät getestet. Die Bilder unten zeigen den Entwurf.

![Startseite](docs/design/bildschirme/01-start.png)

| Tuning | Leistungsmonitor |
|---|---|
| ![Auto-Tuner](docs/design/bildschirme/10-auto-tuner.png) | ![Leistungsmonitor](docs/design/bildschirme/12-strom.png) |
| **Dateien und NAS** | **KI-Assistent** |
| ![Dateien](docs/design/bildschirme/07-dateien.png) | ![KI-Assistent](docs/design/bildschirme/14-assistent.png) |

## Was es können soll

- **Tuning:** Takt mit automatischer Grenzsuche, Lüfterkurve, Profile, Leistungsmonitor
- **Spiele:** Bibliothek, Emulatoren, PC-Streaming, Schnellmenü, eigene Touch-Layouts
- **Werkzeuge:** Datei-Explorer mit NAS, Terminal, Empfang vom Handy
- **System:** Monitor, Sicherung, Updates, andere Desktops installieren
- **KI-Assistent:** erkennt Probleme, erklärt sie und behebt sie nach Freigabe, auch [vom Handy aus](docs/KI.md)
- **Entdecken:** Emulatoren, Browser, Werkzeuge und andere Desktops mit einem Fingertipp
- **Verlauf:** jede Änderung am System lässt sich zurücknehmen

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

Solange das Repo privat ist, funktioniert der Befehl oben nicht. Dann `install.sh` von Hand auf das Deck kopieren und vorher `gh auth login` ausführen.

Die Oberfläche steht danach als „Pi-Deck“ im Startmenü oder startet mit `pideck-shell`.

Danach holt `pideckctl update install` neue Versionen. Solange das Repo privat ist, braucht der Dienst dafür einen Token mit Lesezugriff:

```bash
gh auth token | sudo install -m 600 /dev/stdin /etc/pideck/credentials/github-token
```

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
