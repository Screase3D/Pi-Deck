# Hardware und Vorprüfung

## Bezugsgerät: Pi-Deck V3

| Teil | Ausführung |
|---|---|
| Rechner | Raspberry Pi 5, 8 GB, CPU-Kühler mit Lüfter |
| Speicher | NVMe-SSD 256 GB am M.2-HAT |
| Display | 7 Zoll IPS mit Touch, HDMI und USB, angenommen 1024 × 600 |
| Eingabe | Rii mini X1 (Funk, mit Touchpad) |
| Strom | Geekworm PD Power Module, USB-C, kein Akku im Gerät |
| Weitere | IO-Adapterplatine, Gehäuselüfter 4010, Power-Taster an J2, Kamera v1.3 (optional) |
| System | Trixie mit KDE Plasma (Wayland) |

Andere Pi-5-Geräte sollen ebenfalls laufen. Fehlende Teile blendet die Ersteinrichtung aus.

## Zuerst auf dem Deck prüfen

Diese Befehle lesen nur. Ergebnisse hier eintragen.

| Frage | Befehl | Ergebnis |
|---|---|---|
| Raspberry Pi OS oder reines Debian? | `cat /etc/os-release; ls /etc/rpi-issue` | offen |
| Kernel und Seitengröße | `uname -r; getconf PAGESIZE` | offen |
| Bootloader | `vcgencmd bootloader_version` | offen |
| Auflösung und Skalierung | `kscreen-doctor -o` | offen |
| Erkennt der Pi 5 A? | `vcgencmd get_config usb_max_current_enable` | offen |
| Eingangsspannung | `vcgencmd pmic_read_adc EXT5V_V` | offen |
| Drosselung bisher | `vcgencmd get_throttled` | offen |
| Lüfter im Kernel | `grep . /sys/class/hwmon/hwmon*/name` | offen |
| Welcher Lüfter hängt am FAN-Anschluss? | nachsehen; laut Bauanleitung V3 der hintere 4010. Nur dieser Anschluss ist regelbar. | offen |
| Touch-Gerät | `libinput list-devices` (als Root) | offen |
| SSD und PCIe | `lspci -vv` (als Root), `LnkSta` | offen |

## Bekannte Stolperstellen

- **5 A:** Ohne erkannte 5-A-Quelle sind die USB-Ports zusammen auf 600 mA begrenzt. Bei Versorgung über Adapterplatine oder GPIO geht die Aushandlung verloren. Dann hilft `PSU_MAX_CURRENT=5000` im Bootloader, aber nur, wenn Modul und Netzteil 5 A wirklich liefern.
- **Suspend-to-RAM** ist eine Vorschau (Dezember 2026). Nötig sind Raspberry Pi OS 64 Bit, der Vorab-Kernel und ein komplett neu geschriebener Bootloader. Wecken geht über Power-Taster und Uhr, nicht über USB, also nicht über die Rii.
- **Seitengröße:** Manche Emulatoren brauchen den 4K-Kernel (`kernel8.img`), Suspend setzt den Standardkernel voraus. Beides zusammen ist vorerst nicht eingeplant.
- **Kein Akku:** Zieht man das Kabel, ist das Gerät sofort aus. Spielstände und Journal deshalb laufend und ausfallsicher schreiben.
- **Takt:** Wie weit ein Pi 5 geht, hängt vom einzelnen Board ab. Keine festen Werte voraussetzen.
- **Video:** Nur HEVC wird in Hardware dekodiert. Moonlight darauf einstellen.
