# Der Assistent

## Auf dem Deck

1. „Programme“, „Entdecken“, „Werkzeuge“: Claude Code installieren. Ein Konto bei Claude mit Pro, Max oder einem anderen bezahlten Tarif ist nötig.
2. „Assistent“, „Gespräch“, „Anmelden“: Es öffnet sich ein Terminal mit der Anmeldung von Claude Code.
3. Frage stellen. Will der Assistent etwas ändern, erscheint unten ein Vorschlag mit „Ablehnen“ und „Erlauben“.

Unter „Befunde“ läuft die Prüfung auch ohne KI, und dort steht, was der Assistent darf.

## Vom Handy aus

So hilft Claude live auf dem Deck, während du woanders sitzt, zum Beispiel wenn die Oberfläche selbst nicht mehr startet.

1. Auf dem Deck „System“, „Einstellungen“, „Assistent“, „Sitzung starten“. Über SSH geht dasselbe mit `pideckctl ai remote`.
2. Beim ersten Mal fragt Claude Code, ob es dem Ordner vertrauen und die Fernsteuerung einschalten soll. Beides mit `y` bestätigen.
3. In der Claude-App den Code-Bereich öffnen, dort steht die Sitzung. Alternativ den QR-Code scannen, den die Leertaste im Terminal zeigt.

Diese Sitzung ist ein vollständiges Claude Code auf dem Deck. Die Werkzeuge des Decks darf es ohne Rückfrage benutzen, denn die lesen nur und machen Vorschläge. Befehle in der Shell und Änderungen an Dateien musst du in der App einzeln erlauben. Sie endet mit dem Terminal.

Braucht ein Befehl Root-Rechte, benutzt Claude `pkexec`. Dann fragt das Deck selbst nach dem Passwort, sowohl auf dem Desktop als auch in der eigenen Sitzung. So läuft nichts als Root, was du nicht freigegeben hast.

Vorschläge gibst du am Deck frei. Über SSH geht es mit `pideckctl ai` und `sudo pideckctl ai allow NUMMER`.

## Mit einem anderen Programm

Jedes Programm, das MCP über Standardein- und -ausgabe spricht, kann die Werkzeuge nutzen:

```json
{ "mcpServers": { "pideck": { "command": "pideckctl", "args": ["mcp"] } } }
```

Von einem anderen Rechner aus über SSH mit Schlüssel:

```json
{ "mcpServers": { "pideck": { "command": "ssh", "args": ["benutzer@deck", "pideckctl", "mcp"] } } }
```

## Werkzeuge

| Lesen | Vorschlagen |
|---|---|
| `overview`, `check_health`, `read_logs`, `list_services`, `top_processes`, `storage`, `network`, `read_boot_config`, `list_changes`, `list_programs`, `system_settings`, `list_updates`, `list_installed`, `preview_uninstall`, `list_autostart`, `list_suggestions`, `wait_for_decision` | `set_profile`, `set_fan`, `try_clock`, `run_stress_test`, `restart_failed_service`, `set_service_autostart`, `install_program`, `remove_program`, `uninstall_programs`, `set_system`, `update_system`, `undo_change` |

Protokolle des Systems sieht nur, wer zur Gruppe `adm` oder `systemd-journal` gehört. Beim ersten Benutzer von Raspberry Pi OS ist das der Fall.
