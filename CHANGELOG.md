# Changelog

Version = tag (number scheme 0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.1.0

### English

- First version: installing and removing an rpm through `dnf` and `pkexec`, and asking the system for the installed version and the owner of a file, moved from fs-packages behind `OsBackend`.
- Install, update, way back (`package.restore`) and uninstall are commands. Install and update take the verified bytes and their proof from the `Stage` and measure them before anything is written.
- The way back is bound to what the object itself replaced: it removes only what was installed where nothing was, never downgrades, and no longer reports success when the system is not as before.
- Removing reaches `dnf` only for a package that is installed under exactly that name.
- One command installs one file.
- Written with the help of Claude (Anthropic).

### Deutsch

- Erste Fassung: ein rpm über `dnf` und `pkexec` installieren und entfernen sowie das System nach der installierten Fassung und dem Besitzer einer Datei fragen, aus fs-packages hinter `OsBackend` verschoben.
- Installieren, Aktualisieren, Rückweg (`package.restore`) und Entfernen sind Befehle. Installieren und Aktualisieren nehmen die geprüften Bytes und ihren Nachweis aus der `Stage` und messen sie, bevor etwas geschrieben wird.
- Der Rückweg ist an das gebunden, was das Objekt selbst ersetzt hat: er entfernt nur, was dort installiert wurde, wo nichts war, stuft nie zurück und meldet keinen Erfolg mehr, wenn das System nicht wie vorher ist.
- Das Entfernen erreicht `dnf` nur für ein Paket, das unter genau diesem Namen installiert ist.
- Ein Befehl installiert eine Datei.
