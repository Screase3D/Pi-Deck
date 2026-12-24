# Design

Entwurf der Oberfläche für 7 Zoll, 1024 × 600. Mischung aus dem Aufbau von SteamOS (großes Titelbild, Spieleleiste, Schnellmenü) und einem warmen Terminal-Look in Orange auf Schwarz.

- `bildschirme/` zeigt jeden Bildschirm als Bild.
- `quelle/` enthält den Prototyp. Das Markup zeigt Maße und Texte, der Skriptteil am Ende jeder Datei das Verhalten (Zustände, Vorlagen, Grenzen). Die Dateien laufen nur im Design-Werkzeug, nicht direkt im Browser.
- `tokens.json` ist die Quelle für Farben, Schriften und Abstände. In QML daraus **eine** Theme-Datei machen, keine festen Farbwerte in den Ansichten.
- Das helle Aussehen (`farben-hell`) hat eigene, tiefere Akzente. Fließtext hat auf jeder Fläche mindestens 4,5 : 1. Kacheln, Einblendungen über Programmen, Sperre und Startbild bleiben dunkel.

## Regeln

- **Zahlen und Spiele sind Beispiele.** Texte, Aufbau und Bedienung gelten.
- Motiv sind die beiden Striche aus dem Logo. Sie tauchen in jeder Anzeige auf, die einen Füllstand zeigt (um 20° geneigte Balken).
- Touch-Flächen mindestens 48 px hoch. Alles muss auch nur mit Tastatur bedienbar sein. Der Fokus ist sichtbar, sobald eine Taste gedrückt wurde, und verschwindet beim Tippen auf den Bildschirm.
- Die Fußzeile zeigt die Tasten, die auf dem Bildschirm wirklich funktionieren.
- Farbe trägt nie allein eine Bedeutung, es steht immer Text oder Form dabei.
- Kein Logo und keine Bildelemente von Valve, Raspberry Pi oder Anthropic verwenden.
- JetBrains Mono und Inter stehen unter der OFL. Schriftdateien samt Lizenztext mitliefern.

## Stand der Umsetzung

Alle Bereiche sind gebaut. Die Reiter heißen anders als im Entwurf: Aus „Werkzeuge“ wurden „Dateien“ und „Code“, aus „Apps“ wurde „Programme“, Streaming gehört zu den Spielen. Suche, Assistent und Einstellungen stehen als Symbole rechts oben, weil mehr Reiter auf 1024 Pixeln keinen Platz haben. Updates haben eine eigene Seite.

## Bereiche

| Reiter | Bildschirme |
|---|---|
| Start | Start |
| Spiele | Bibliothek, Streaming, Touch-Tasten |
| Programme | Installiert, Entdecken |
| Dateien | Dateien, Handy |
| Code | Projekte |
| Tuning | Takt, Lüfter, Strom, Optimieren |
| System | Monitor, Prozesse, Netzwerk, VPN, Speicher, Verlauf, Updates |
| Symbole | Suche, Assistent (Befunde, Gespräch), Einstellungen |

Die Ersteinrichtung läuft vor dem ersten Start ohne Reiter.
