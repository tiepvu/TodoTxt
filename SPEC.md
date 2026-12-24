# todo – Spezifikation

Name: `todo`
Stand: 12.12.2026 · Version 0.3 (Entwurf)

Änderungen gegenüber 0.2: `/agenda` als Startansicht (6.2), relative Fälligkeit bei der Eingabe wie `due:fr` oder `due:3d` (6.3), Ausnahme für `/edit` bei relativer Fälligkeit, Einträge `start_view` und `agenda_days` in der Konfiguration (9), Aufteilung in Kern-Bibliothek und Oberflächen mit strukturierter Ausgabe (11), Desktop-App als zweite Oberfläche neben der REPL, komplett per Tastatur bedienbar (12), mit Einstellungen und erstem Start (12.8); gemeinsame `config.toml` mit eigener Tabelle `[app]`, die die CLI überspringt (9). Die REPL bleibt unverändert bis auf `/agenda` und die relative Fälligkeit; einen Kalender gibt es nur in der Desktop-App.

Änderungen gegenüber 0.1: Aufgabennummer = Zeilennummer (5.3), `/archive` in Version 1 als einziger Neunummerierungs-Schritt, `/del` hinterlässt Leerzeile, `done.txt` nur lesend bzw. anhängend, keine einmaligen Shell-Befehle mehr (nur REPL), keine wiederkehrenden Aufgaben, Filter `done` → `status:all`/`status:done` mit präzisen Datumsvergleichen, Erkennung externer Änderungen per Hash, `/edit` bearbeitet die ganze Zeile, `Prompter` für Rückfragen, Pfade und Vorrang in der Konfiguration.

---

## 1. Zweck

Ein Konsolen-Tool zum schnellen Erfassen und Verwalten von Aufgaben über mehrere Projekte hinweg, gespeichert in **einer** zentralen Textdatei im todo.txt-Format. Ab Version 4 ergänzt eine Desktop-App (Abschnitt 12) die REPL um Übersichten wie Agenda, Projekte und Kalender; sie arbeitet auf derselben Datei mit demselben Kern.

Die Bedienung orientiert sich an Claude Code: Man startet das Tool einmal, landet in einer interaktiven Eingabe (REPL) und arbeitet dort mit Freitext und `/befehlen`. Einmalige Aufrufe aus der Shell (`todo ls …`) sind bewusst nicht vorgesehen; dadurch gibt es keine Konflikte zwischen der Befehlssyntax und der Shell – weder mit Sonderzeichen (`<`, `>`, `*`, in PowerShell `@`) noch mit Argumenten, die mit `-` beginnen und als Optionen gelesen würden.

## 2. Ziele und Nicht-Ziele

### Ziele

- Erfassen einer Aufgabe in wenigen Sekunden, ohne Nachdenken über Ablage
- Überblick über alle Projekte in einer Datei, gefiltert per `+projekt`
- Volle Kompatibilität mit dem todo.txt-Format; die Datei bleibt mit jedem Texteditor und anderen todo.txt-Tools nutzbar
- Eine einzelne ausführbare Datei ohne Laufzeitumgebung
- Lauffähig unter Linux, macOS und Windows

### Nicht-Ziele

- Keine Plugins, keine Skript-Schnittstelle nach außen
- Keine einmaligen Shell-Befehle (`todo <befehl> [args]`); Bedienung nur über die REPL
- Keine Vollbild-Oberfläche (TUI) im Terminal; eine grafische Oberfläche gibt es nur als eigene Desktop-App ab Version 4 (Abschnitt 12)
- Keine Synchronisation, kein Server, keine Datenbank
- Keine Unteraufgaben, Abhängigkeiten oder Notizen an Aufgaben
- Keine wiederkehrenden Aufgaben vorerst; ein vorhandenes `rec:` bleibt als normales `key:value` unverändert erhalten
- Kein Wissensmanagement – das bleibt in Obsidian

> Leitlinie: Was nicht in dieser Spezifikation steht, gehört nicht in den Kern.

## 3. Plattformen

| Plattform | Terminal | Status |
|---|---|---|
| Linux | beliebig | Ziel |
| macOS | Terminal, iTerm2 u. a. | Ziel |
| Windows | Windows Terminal / VS Code (PowerShell, cmd, Git Bash) | Ziel |
| Windows | mintty, das Standardfenster von „Git Bash“ | Ziel, braucht ConPTY-Unterstützung. Früh testen |

Da es keine Shell-Befehle als Ausweichlösung gibt, muss die REPL in allen Ziel-Terminals funktionieren. Erkennt `todo` beim Start kein interaktives Terminal (z. B. mintty ohne ConPTY, Pipe, Umleitung), bricht es mit einer verständlichen Meldung ab – in mintty mit dem Hinweis auf `winpty todo` bzw. die ConPTY-Option von Git for Windows.

Erkennung: Eingabe und Ausgabe müssen Terminals sein **und** die Zeilenbearbeitung muss sich tatsächlich in den Eingabemodus (Raw Mode) schalten lassen. Eine reine Prüfung per `IsTerminal` reicht nicht, da sie unter Windows MSYS-Pseudoterminals (mintty) ebenfalls als Terminal melden kann.

## 4. Dateiformat

Grundlage ist die offizielle todo.txt-Spezifikation: https://github.com/todotxt/todo.txt

### 4.1 Aufbau einer Zeile

```
[x ] [(A) ] [Erledigt-Datum ] [Erstellt-Datum ] Beschreibung [+projekt] [@kontext] [key:value]
```

Beispiele:

```
(A) 2026-11-20 Login-Bug fixen +digra @rechner
2026-11-20 JSON-Schema-Export testen +batterypass due:2026-11-27
x 2026-11-21 2026-11-19 Keycloak-Version prüfen +keycloak
```

### 4.2 Unterstützte Elemente

| Element | Bedeutung |
|---|---|
| `x ` | erledigt (Zeilenanfang) |
| `(A)`–`(Z)` | Priorität (nur am Zeilenanfang offener Aufgaben) |
| `JJJJ-MM-TT` | Erstellungs- bzw. Erledigungsdatum |
| `+projekt` | Projekt, beliebig oft, an beliebiger Stelle |
| `@kontext` | Kontext, beliebig oft, an beliebiger Stelle |
| `due:JJJJ-MM-TT` | Fälligkeitsdatum |
| `pri:A` | Priorität erledigter Aufgaben (wird beim Abhaken gesetzt) |
| `key:value` | beliebige weitere Paare, werden unverändert erhalten |

### 4.3 Dateien

| Datei | Inhalt |
|---|---|
| `todo.txt` | offene und noch nicht archivierte erledigte Aufgaben, ggf. Leerzeilen gelöschter Aufgaben |
| `done.txt` | archivierte erledigte Aufgaben (gleiches Verzeichnis) |

`done.txt` wird vom Tool nur auf zwei Arten berührt: `/archive` hängt Zeilen ans Ende an, `/ls status:all` bzw. `/ls status:done` liest sie. Alle anderen Befehle wirken ausschließlich auf `todo.txt`. Fehlt `done.txt`, legt `/archive` sie an.

## 5. Bedienkonzept

### 5.1 Start

```
todo                    # REPL mit Standarddatei
todo -f pfad/todo.txt   # REPL mit bestimmter Datei
todo --plain            # REPL ohne Farben
todo --help | --version
```

Weitere Argumente werden nicht akzeptiert; `todo ls` o. Ä. führt zu einer Fehlermeldung mit Hinweis auf die REPL.

Exit-Codes des Programms: `0` normales Beenden, `1` Datei-/Systemfehler oder kein interaktives Terminal, `2` ungültige Startoptionen (Standard von `clap`). Benutzerfehler innerhalb der REPL (z. B. ungültige Nummer) werden nur gemeldet und beenden das Programm nicht.

Existiert die Datei beim Start nicht, startet die REPL mit leerer Liste und dem Hinweis `<Pfad> existiert noch nicht – wird beim ersten Speichern angelegt`. Angelegt wird sie beim ersten ändernden Befehl (UTF-8 ohne BOM, LF). Existiert das Verzeichnis nicht, bricht `todo` beim Start mit Exit-Code `1` ab.

Reihenfolge der Dateisuche:

1. Option `-f`
2. Umgebungsvariable `TODO_FILE`
3. Eintrag `file` in der Konfiguration
4. `~/todo.txt`

**Startansicht (ab Version 3):** Nach dem Laden zeigt die REPL eine Kopfzeile (`todo <Version> · <Pfad>`) und danach die Ausgabe von `/agenda` (6.2), damit sofort sichtbar ist, was heute und in den nächsten Tagen fällig ist. Mit `start_view` in der Konfiguration (9) lässt sich stattdessen `/ls` oder nichts anzeigen.

### 5.2 REPL

- Prompt: `todo>`; ab Version 2 mit aktivem Projekt `todo +digra>` (siehe `/use`)
- **Freitext ohne `/`** wird als neue Aufgabe hinzugefügt
- Befehle beginnen mit `/`; ein unbekannter Befehl ergibt `Unbekannter Befehl /foo – /help zeigt alle Befehle` und wird **nicht** als Aufgabe gespeichert. Eine Aufgabe, die mit `/` beginnen soll, wird mit `/add` erfasst (`/add /etc/hosts prüfen`)
- History über Sitzungen hinweg (Pfeiltasten, Strg+R)
- Tab-Vervollständigung für Befehle, `+projekte` und `@kontexte` (aus der aktuellen Datei)
- Ab Version 3: Steht vor dem Cursor eine relative Fälligkeit (6.3), zeigt ein grauer Hinweis hinter dem Cursor das aufgelöste Datum, z. B. `due:fr` → `Fr 18.12.`. Einen Kalender gibt es in der REPL bewusst nicht
- Strg+C bricht die aktuelle Eingabe ab, Strg+D oder `/quit` beendet

### 5.3 Referenzen auf Aufgaben

Wie bei todo.sh ist die **Nummer einer Aufgabe ihre Zeilennummer in `todo.txt`** (1-basiert, Leerzeilen mitgezählt).

- Die Nummer hängt nicht von Filter, Sortierung oder vorheriger Anzeige ab; ein vorheriges `/ls` ist nicht nötig, und die Nummern stimmen mit todo.sh überein
- Nach Sortierung oder Filterung sind die angezeigten Nummern daher nicht fortlaufend (z. B. `7, 2, 12`)
- Nummern bleiben stabil, weil keine Zeile verschoben wird:
  - `/add` hängt am Ende an
  - `/done`, `/edit` und ab Version 2 `/pri` ändern die Zeile an ihrer Stelle
  - `/del` ersetzt die Zeile durch eine Leerzeile
- Nummern ändern sich nur durch `/archive` (Abschnitt 6.2) oder durch externe Bearbeitung der Datei
- Mehrere Nummern: `3 5 7` oder Bereich `3-5`; ein Bereich umfasst nur vorhandene Aufgaben, Leerzeilen darin werden übersprungen
- Eine Nummer, die auf eine Leerzeile oder hinter das Dateiende zeigt, ergibt eine Fehlermeldung; der Befehl wird nicht ausgeführt
- **Externe Änderungen:** Die REPL merkt sich nach jedem Befehl den Stand der Datei (Hash des Inhalts). Das ist der Stand, zu dem die Nummern auf dem Bildschirm passen. Vor jedem Befehl wird verglichen:
  - unverändert: Befehl wird ausgeführt
  - geändert und der Befehl verwendet Nummern (`/done`, `/edit`, `/del`, `/pri`, `/undo`): Datei wird neu eingelesen, der Befehl abgelehnt mit `todo.txt wurde extern geändert – Nummern bitte mit /ls prüfen`
  - geändert und der Befehl verwendet keine Nummern (`/ls`, `/add`, `/archive` usw.): Datei wird neu eingelesen, der Befehl ausgeführt
  - Zusätzlich wird unmittelbar vor dem Schreiben erneut verglichen (Abschnitt 10)
- Aufgaben aus `done.txt` haben keine Nummer und können nicht per Befehl verändert werden

## 6. Befehle

### 6.1 Übersicht

#### Kern (Version 1)

| Befehl | Kurz | Argumente | Funktion |
|---|---|---|---|
| *Freitext* | – | Text | Aufgabe hinzufügen |
| `/add` | `/a` | Text | Aufgabe hinzufügen |
| `/ls` | `/l` | [Filter] | Aufgaben anzeigen und durchsuchen |
| `/done` | `/d` | Nr… | als erledigt markieren |
| `/edit` | `/e` | Nr | Aufgabe mit vorausgefülltem Text bearbeiten |
| `/del` | – | Nr… | Aufgabe löschen (mit Rückfrage) |
| `/undo` | `/u` | – | letzte Änderung rückgängig |
| `/archive` | – | – | erledigte Aufgaben nach `done.txt` verschieben, Leerzeilen entfernen, neu nummerieren |
| `/help` | `/h` | [Befehl] | Hilfe |
| `/quit` | `/q` | – | beenden |

#### Komfort (Version 2)

| Befehl | Kurz | Argumente | Funktion |
|---|---|---|---|
| `/use` | – | [+projekt] | aktives Projekt setzen bzw. aufheben |
| `/pri` | `/p` | Nr Prio | Priorität setzen; `-` entfernt sie |
| `/projects` | `/pj` | – | alle Projekte mit Anzahl offener Aufgaben |
| `/contexts` | `/cx` | – | alle Kontexte mit Anzahl offener Aufgaben |

#### Überblick (Version 3)

| Befehl | Kurz | Argumente | Funktion |
|---|---|---|---|
| `/agenda` | `/ag` | [Filter] | fällige Aufgaben nach Tagen: überfällig, heute, die nächsten Tage |

Dazu in Version 3: relative Fälligkeit bei der Eingabe (6.3).

### 6.2 Details je Befehl

#### Freitext / `/add`

- Hängt die Aufgabe als neue Zeile ans Ende von `todo.txt`
- Setzt automatisch das Erstellungsdatum (abschaltbar per Konfiguration)
- Steht am Anfang `(A)` o. Ä., wird die Priorität übernommen und vor das Datum gesetzt
- Steht am Anfang (ggf. nach der Priorität) bereits ein Datum `JJJJ-MM-TT`, gilt es als Erstellungsdatum; es wird kein weiteres ergänzt
- Beginnt der Text mit `x ` (kleines x und Leerzeichen), würde er als erledigte Aufgabe gespeichert. Dann Fehlermeldung `Text beginnt mit „x “ und würde als erledigt gelten – bitte umformulieren`, keine Änderung
- Ab Version 2: Ist ein Projekt per `/use` aktiv und enthält der Text **gar kein** `+projekt`, wird das aktive Projekt angehängt. Enthält er ein anderes Projekt, bleibt er unverändert
- Ab Version 3: Eine relative Fälligkeit wie `due:fr` wird vor dem Speichern in ein Datum umgewandelt (6.3)
- Leere Eingabe wird ignoriert
- Ausgabe: Nummer und gespeicherte Zeile; die Nummer ist sofort in Befehlen verwendbar

```
todo> Login-Bug fixen +digra
+ 17 2026-11-21 Login-Bug fixen +digra
```

#### `/ls [Filter]`

- Ohne Filter: alle offenen Aufgaben (ab Version 2 bei aktivem Projekt nur dessen Aufgaben)
- Sortierung: Priorität (A zuerst, ohne Priorität zuletzt), dann Fälligkeit, dann Erstellungsdatum
- Filtersyntax siehe Abschnitt 7
- Jede Zeile beginnt mit ihrer Nummer (Zeilennummer, Abschnitt 5.3)
- Am Ende eine Zeile `n von m Aufgaben`:
  - `n` = Anzahl angezeigter Aufgaben
  - `m` = Anzahl der Grundmenge ohne Filter: alle offenen Aufgaben in `todo.txt`; mit `status:all` alle Aufgaben aus `todo.txt` und `done.txt`, mit `status:done` alle erledigten
  - gibt es erledigte Aufgaben in `todo.txt`, folgt ein Hinweis: `· 14 erledigt – /archive räumt auf`

#### `/done Nr…`

- Setzt `x ` und das heutige Erledigungsdatum an den Zeilenanfang; ein vorhandenes Erstellungsdatum bleibt dahinter erhalten
- Vorhandene Priorität wird entfernt und als `pri:X` ans Zeilenende angehängt
- Der Rest der Zeile bleibt byte-genau erhalten (keine Neuformatierung)
- Ohne Erstellungsdatum entsteht `x 2026-11-21 Text` (wie bei todo.sh); das erste Datum nach `x` gilt beim Lesen immer als Erledigungsdatum
- Ist eine Aufgabe bereits erledigt: Hinweis `7 ist bereits erledigt`, keine Änderung; die übrigen Nummern werden trotzdem verarbeitet
- Ausgabe: die erledigten Zeilen mit Nummer

```
todo> /done 7
✓ 7 x 2026-11-21 2026-11-20 Login-Bug fixen +digra @rechner pri:A
```

#### `/edit Nr`

- Zeigt die **vollständige Zeile** genau so, wie sie in der Datei steht, als vorausgefüllte Eingabe an – inkl. `x`, Priorität und Datumsangaben. Damit lassen sich auch Status, Priorität und Daten ändern (z. B. `x …` entfernen, um eine Erledigung zurückzunehmen)
- Enter speichert, Strg+C bricht ab
- Unveränderter Text: keine Änderung, kein Undo-Schritt
- Leerer Text: Fehlermeldung `Leerer Text – zum Löschen /del verwenden`, keine Änderung
- Der neue Text ersetzt die Zeile 1:1; es werden keine Daten automatisch ergänzt oder entfernt. Einzige Ausnahme ab Version 3: eine relative Fälligkeit wird in ein Datum umgewandelt (6.3)
- Ausgabe: die gespeicherte Zeile mit Nummer

#### `/del Nr…`

- Zeigt die betroffenen Zeilen und fragt `Löschen? [j/N]`; Enter, `n` oder Strg+C bedeuten Nein (gilt für alle Rückfragen)
- Die Zeile wird durch eine **Leerzeile** ersetzt, damit alle anderen Nummern gleich bleiben; entfernt wird sie erst durch `/archive`

#### `/undo`

- Macht die letzte ändernde Aktion der aktuellen Sitzung rückgängig
- Mehrfach aufrufbar (Stapel, mindestens 20 Schritte)
- Gilt nur innerhalb einer REPL-Sitzung
- Jeder Schritt speichert den vollständigen Inhalt von `todo.txt` vor der Änderung und den Hash danach. `/undo` schreibt den gespeicherten Inhalt nur zurück, wenn die Datei noch genau dem Stand nach der Änderung entspricht
- Wurde die Datei inzwischen extern geändert: `/undo` wird abgelehnt (`todo.txt wurde extern geändert – Undo nicht möglich`) und der Stapel geleert, damit keine fremden Änderungen überschrieben werden
- Ausgabe: was rückgängig gemacht wurde, z. B. `Rückgängig: /done 7`
- `/archive` ist ausgenommen und leert den Stapel (siehe dort)

#### `/use [+projekt]`

- Setzt das aktive Projekt; Prompt zeigt es an
- Wirkung: neue Aufgaben bekommen es automatisch, `/ls` filtert darauf
- `/use` ohne Argument hebt es auf
- `/ls *` zeigt trotz aktivem Projekt alle Aufgaben
- Das `+` darf fehlen (`/use digra` = `/use +digra`); erlaubt ist genau ein Projekt. Ein Projekt ohne Aufgaben ist erlaubt (Hinweis `noch keine Aufgaben`)
- Groß-/Kleinschreibung zählt beim Filtern wie in Abschnitt 7 nicht
- Das aktive Projekt wirkt in `/ls` wie ein zusätzlicher `+projekt`-Filter: `m` in `n von m Aufgaben` bleibt die Grundmenge ohne Filter, zeigt also auch die Aufgaben anderer Projekte an
- Es gilt nur für die laufende Sitzung und wird nicht gespeichert

#### `/pri Nr Prio`

- `Prio` ist ein Buchstabe A–Z oder `-` zum Entfernen; Kleinbuchstaben werden großgeschrieben
- Genau eine Nummer, kein Bereich
- Ändert nur `(X) ` am Zeilenanfang; der Rest der Zeile bleibt byte-genau erhalten, die Zeile an ihrer Stelle
- Nur für offene Aufgaben; bei erledigten Fehlermeldung mit Hinweis auf `/edit` (deren `pri:X` bleibt unverändert)
- Gleiche Priorität bzw. Entfernen ohne Priorität: Hinweis, keine Änderung, kein Undo-Schritt
- Ausgabe: die gespeicherte Zeile mit Nummer, z. B. `~ 3 (A) 2026-11-20 Text`

#### `/projects`, `/contexts`

```
+digra        5
+keycloak     2
+batterypass  1
```

- Gezählt werden offene Aufgaben in `todo.txt`; eine Aufgabe zählt je Token einmal
- Groß-/Kleinschreibung zählt nicht; angezeigt wird die erste Schreibweise in der Datei
- Sortierung: Anzahl absteigend, dann Name
- Ohne Treffer: `Keine Projekte in offenen Aufgaben` bzw. `Keine Kontexte in offenen Aufgaben`

#### `/archive`

Einziger Befehl, der Aufgaben neu nummeriert. Er wird nie automatisch ausgeführt, damit sich Nummern nur dann ändern, wenn man es selbst auslöst.

- Verschiebt alle erledigten Zeilen ans Ende von `done.txt` (Reihenfolge wie in `todo.txt`)
- Entfernt Leerzeilen aus `todo.txt`; die verbleibenden Aufgaben behalten ihre Reihenfolge und werden dadurch neu nummeriert
- Zeigt vorher, was passiert, und fragt `14 erledigte Aufgaben archivieren, 3 Leerzeilen entfernen – Nummern ändern sich. Fortfahren? [j/N]`
- Gibt es nichts zu archivieren, Ausgabe `Nichts zu archivieren` und keine Änderung
- Reihenfolge beim Schreiben: erst an `done.txt` anhängen, dann `todo.txt` atomar neu schreiben. Bricht der Vorgang dazwischen ab, entstehen schlimmstenfalls doppelte Einträge in `done.txt`, aber kein Verlust
- Ist **nicht** per `/undo` rückgängig zu machen (betrifft zwei Dateien); die Rückfrage ersetzt das. `/archive` leert den Undo-Stapel, da sich ältere Schritte auf alte Nummern beziehen; ein folgendes `/undo` meldet `Nichts rückgängig zu machen (seit /archive)`
- Danach zeigt die REPL die neue Liste wie bei `/ls`

#### `/help [Befehl]`

- Ohne Argument: Kurzübersicht aller Befehle
- Mit Befehl: Beschreibung und Beispiele

#### `/agenda [Filter]` (Version 3)

Zeigt, was heute und in den nächsten Tagen zu tun ist. Wird beim Start automatisch ausgeführt (5.1).

- Berücksichtigt nur offene Aufgaben aus `todo.txt` mit `due:`; Aufgaben ohne Fälligkeit, erledigte Aufgaben und `done.txt` erscheinen nicht
- Gruppen in dieser Reihenfolge:
  1. **Überfällig** – Fälligkeit vor heute; die Gruppe entfällt, wenn sie leer ist
  2. **Heute**
  3. die folgenden Tage bis `agenda_days` (Standard `3` = heute, morgen, übermorgen); beschriftet mit „Morgen“, „Übermorgen“, ab dem dritten Tag nur mit Wochentag und Datum
- Kopfzeile je Gruppe mit Wochentag und Datum, z. B. `Heute · Sa 12.12.`; eine leere Tagesgruppe zeigt `– nichts fällig –`
- Sortierung innerhalb einer Gruppe: Priorität (A zuerst, ohne Priorität zuletzt), dann Fälligkeit (nur für „Überfällig“ von Bedeutung, älteste zuerst), dann Erstellungsdatum, dann Reihenfolge in der Datei
- Darstellung einer Zeile wie bei `/ls` (Abschnitt 8): Nummer, Priorität, Beschreibung mit allen Tokens
- Filter wie bei `/ls` (Abschnitt 7) schränken zusätzlich ein, z. B. `/agenda +digra`. `status:` ist nicht erlaubt (`status: geht nur mit /ls`)
- Ein per `/use` aktives Projekt wirkt wie bei `/ls`; `*` ignoriert es
- Abschlusszeile: `5 fällig bis Mo 14.12. · 12 offen · /ls zeigt alle`, bei erledigten Aufgaben in `todo.txt` gefolgt vom Hinweis wie bei `/ls`. Ist nichts fällig: `Nichts fällig bis Mo 14.12. · 12 offen · /ls zeigt alle`

```
todo> /agenda
Überfällig
 3 (A) Release v2.1 taggen +todo due:2026-12-08

Heute · Sa 12.12.
 7 (A) Login-Bug fixen +digra @rechner due:2026-12-12
 4     Rechnung an Kunden schicken @büro due:2026-12-12

Morgen · So 13.12.
       – nichts fällig –

Übermorgen · Mo 14.12.
 2 (B) JSON-Schema-Export testen +batterypass due:2026-12-14

5 fällig bis Mo 14.12. · 12 offen · /ls zeigt alle
```

### 6.3 Relative Fälligkeit bei der Eingabe (Version 3)

Beim Erfassen (Freitext, `/add`) und bei `/edit` darf der Wert von `due:` relativ angegeben werden. Vor dem Speichern wird er in ein Datum `JJJJ-MM-TT` umgewandelt; in der Datei steht immer das absolute Datum, damit sie mit anderen todo.txt-Tools kompatibel bleibt.

| Eingabe | Bedeutung |
|---|---|
| `heute`, `today` | heute |
| `morgen` | heute + 1 Tag |
| `übermorgen` (auch `uebermorgen`) | heute + 2 Tage |
| `mo`, `di`, `mi`, `do`, `fr`, `sa`, `so` bzw. `montag` … `sonntag` | der nächste dieser Wochentage **nach** heute; an einem Freitag ist `fr` also der Freitag der nächsten Woche |
| `Nd`, `Nw`, `Nm` (z. B. `3d`, `2w`, `1m`) | heute + N Tage, Wochen oder Monate; Monate kalendarisch wie in Abschnitt 7 |
| `1` … `31` | der nächste Tag mit dieser Nummer nach heute; gibt es ihn im Folgemonat nicht (z. B. `31`), der nächste Monat, der ihn hat |

- Groß-/Kleinschreibung zählt nicht; „heute“ ist das lokale Datum des Rechners
- Jedes `due:`-Token der Zeile wird umgewandelt; der Rest der Zeile bleibt byte-genau erhalten
- Ein gültiges Datum `JJJJ-MM-TT` bleibt unverändert
- Ist der Wert weder ein gültiges Datum noch eine relative Angabe (z. B. `due:bald`), gibt es die Fehlermeldung `Ungültige Fälligkeit „due:bald“ – erlaubt: JJJJ-MM-TT, heute, morgen, übermorgen, mo–so, 3d, 2w, 1m, 1–31` und keine Änderung. Das gilt auch bei `/edit` einer Zeile, die extern mit einem solchen Wert angelegt wurde
- Die Ausgabe zeigt die gespeicherte Zeile, also mit dem umgewandelten Datum
- Die Filtersyntax (Abschnitt 7) bleibt unverändert

```
todo> Steuer abgeben +privat due:fr
+ 23 2026-12-12 Steuer abgeben +privat due:2026-12-18
```

## 7. Filtersyntax

Filter sind durch Leerzeichen getrennt und werden UND-verknüpft. Groß-/Kleinschreibung wird ignoriert. Kein Regex, keine Maskierung nötig: Alles, was nicht die Form eines Filters aus der Tabelle hat, ist ein Suchwort.

| Filter | Bedeutung |
|---|---|
| `wort` | Zeile enthält „wort“ als Teilzeichenkette – gesucht wird im angezeigten Text inkl. `+projekt`, `@kontext` und `key:value`, nicht in Status, Priorität und Datumsangaben am Zeilenanfang |
| `-wort` | Zeile enthält „wort“ nicht |
| `+projekt` | hat genau dieses Projekt (ganzes Token, nicht Teilzeichenkette) |
| `-+projekt` | hat dieses Projekt nicht |
| `@kontext` | hat genau diesen Kontext |
| `-@kontext` | hat diesen Kontext nicht |
| `pri:A` | Priorität A; bei erledigten Aufgaben zählt der Wert von `pri:` |
| `pri:A-C` | Priorität A bis C |
| `pri:none` | ohne Priorität |
| `due<7d`, `due<=2026-12-01` usw. | Vergleich mit dem Fälligkeitsdatum, siehe unten |
| `due:none` | ohne Fälligkeit |
| `created>3d` usw. | Vergleich mit dem Erstellungsdatum, siehe unten; Aufgaben ohne Erstellungsdatum passen nie |
| `status:all` | auch erledigte Aufgaben, inkl. `done.txt` |
| `status:done` | nur erledigte Aufgaben, inkl. `done.txt` |
| `*` | aktives Projekt ignorieren (Version 2, siehe `/use`) |

Einträge aus `done.txt` erscheinen ohne Nummer und sind nur lesbar (Abschnitt 5.3).

**Datumsvergleiche**

- Operatoren: `<`, `<=`, `>`, `>=`, `=`; `<` und `>` schließen den Stichtag aus, `<=` und `>=` ein
- Stichtag ist entweder ein Datum `JJJJ-MM-TT`, `today` oder eine relative Angabe `N` + Einheit (`d` Tage, `w` Wochen, `m` Monate)
- Relative Angaben zählen in die natürliche Richtung des Feldes:
  - bei `due` **ab heute in die Zukunft**: `due<7d` = fällig vor heute + 7 Tage, also überfällig, heute und die nächsten 6 Tage
  - bei `created` **ab heute in die Vergangenheit**: `created>3d` = erstellt nach heute − 3 Tage, also in den letzten 2 Tagen und heute; `created>=3d` schließt den Tag vor 3 Tagen ein
- Monate werden kalendarisch gerechnet; gibt es den Tag im Zielmonat nicht, gilt der letzte Tag des Monats (31.01. + 1m = 28./29.02.)
- „Heute“ ist das lokale Datum des Rechners
- Aufgaben ohne Fälligkeit passen auf keinen `due`-Vergleich
- Ungültiger Stichtag (z. B. `due<morgen`) ergibt eine Fehlermeldung statt einer leeren Liste

Beispiele:

```
/ls +digra @rechner
/ls login -test
/ls pri:A due<7d
/ls created>=3d status:all
/ls due=today
```

## 8. Ausgabe

- Farben, wenn das Terminal sie unterstützt und `NO_COLOR` nicht gesetzt ist (ein leerer Wert gilt wie bei https://no-color.org als nicht gesetzt)
  - Priorität A rot, B gelb, C grün
  - `+projekt` blau, `@kontext` cyan
  - überfällige `due:` rot
  - erledigte Aufgaben grau
- Option `--plain` bzw. Konfiguration schaltet Farben ab

Beispiel `/ls`:

```
 7 (A) Login-Bug fixen +digra @rechner
 2     JSON-Schema-Export testen +batterypass due:2026-11-27
12     Theme-Update einspielen +website
3 von 3 Aufgaben · 4 erledigt – /archive räumt auf
```

Darstellung einer Zeile:

- Nummer, rechtsbündig auf die Breite der größten angezeigten Nummer
- Spalte für Status bzw. Priorität: `(A)`, `x` für erledigt oder leer
- Danach die Beschreibung mit allen Tokens (`+projekt`, `@kontext`, `due:`, sonstige `key:value`) in Originalreihenfolge
- Erstellungs- und Erledigungsdatum werden in Listen der REPL **nicht** angezeigt; sie sind in `/edit` sichtbar. Die Liste der Desktop-App zeigt das Erstelldatum als Spalte (12.3)
- Bei gleicher Sortierposition gilt die Reihenfolge in der Datei; Einträge aus `done.txt` stehen nach denen aus `todo.txt`

Beispiel `/ls login status:all` (Eintrag aus `done.txt` ohne Nummer):

```
 7 (A) Login-Bug fixen +digra @rechner
 9   x Login-Timeout erhöhen +digra
     x Login-Seite stylen +website
3 von 61 Aufgaben · 4 erledigt – /archive räumt auf
```

## 9. Konfiguration

| Datei | Linux / macOS | Windows |
|---|---|---|
| Konfiguration | `$XDG_CONFIG_HOME/todo/config.toml`, sonst `~/.config/todo/config.toml` | `%APPDATA%\todo\config.toml` |
| History der REPL | `$XDG_STATE_HOME/todo/history`, sonst `~/.local/state/todo/history` | `%LOCALAPPDATA%\todo\history` |

Auch unter macOS gilt `~/.config` (nicht `~/Library/Application Support`, das `dirs::config_dir()` liefern würde). Fehlende Verzeichnisse für die History werden angelegt.

```toml
file = "~/todo.txt"
date_on_add = true
color = true
default_sort = ["priority", "due", "created"]
start_view = "agenda"
agenda_days = 3

[app]
theme = "system"
font_size = 14
```

| Eintrag | Standard | Bedeutung |
|---|---|---|
| `file` | `~/todo.txt` | Pfad zu `todo.txt`; `~` am Anfang wird zum Home-Verzeichnis erweitert. Relative Pfade sind nicht erlaubt (Fehlermeldung beim Start) |
| `date_on_add` | `true` | Erstellungsdatum bei `/add` setzen |
| `color` | `true` | Farben verwenden |
| `default_sort` | `["priority", "due", "created"]` | Sortierschlüssel für `/ls` in dieser Reihenfolge; erlaubt sind `priority`, `due`, `created`. Als letzter Schlüssel gilt immer die Reihenfolge in der Datei |
| `start_view` | `"agenda"` | Version 3: was nach dem Start gezeigt wird – `"agenda"`, `"ls"` oder `"none"`; gilt für REPL und Desktop-App. `"none"` wirkt nur in der REPL, die App zeigt dann die Agenda |
| `agenda_days` | `3` | Version 3: Anzahl der Tage in `/agenda` ab heute (heute mitgezählt), erlaubt `1`–`14` |
| `[app] theme` | `"system"` | Version 4, nur Desktop-App: `"system"`, `"hell"` oder `"dunkel"` |
| `[app] font_size` | `14` | Version 4, nur Desktop-App: Schriftgröße in Pixeln, erlaubt `11`–`22` |

Alle Einträge optional; ohne Datei gelten die Standardwerte. Unbekannte Einträge oder ungültige Werte führen zu einer Warnung beim Start; es gilt dann der Standardwert.

**Gemeinsame Datei für CLI und Desktop-App (ab Version 4):**

- Beide lesen dieselbe `config.toml` am selben Ort; eine Änderung gilt für beide
- Die Tabelle `[app]` gehört der Desktop-App. Die CLI überspringt sie vollständig, ohne Warnung; die App prüft ihre Einträge und meldet ungültige Werte in der Statuszeile
- Die CLI schreibt die Datei nie. Die App schreibt sie über die Einstellungen (12.8); dabei bleiben Kommentare, Reihenfolge und unbekannte Einträge erhalten. Atomares Schreiben wie in Abschnitt 10
- Fehlt die Datei, legt die App sie beim ersten Speichern einer Einstellung an; fehlende Verzeichnisse werden angelegt

**Farben – Vorrang** (die erste zutreffende Regel gilt):

1. `--plain` → keine Farben
2. Umgebungsvariable `NO_COLOR` gesetzt und nicht leer → keine Farben
3. `color = false` → keine Farben
4. Terminal unterstützt keine Farben → keine Farben
5. sonst Farben

## 10. Datensicherheit

- **Verlustfreies Lesen/Schreiben:** Unbekannte Tokens, Reihenfolge und Schreibweise einer Zeile bleiben unverändert, solange die Zeile nicht bearbeitet wird
- **Atomares Schreiben:**
  1. Ist `todo.txt` ein Symlink, wird zuerst das Ziel aufgelöst; geschrieben wird immer die Zieldatei, der Link bleibt erhalten
  2. In eine temporäre Datei im **selben Verzeichnis wie die Zieldatei** schreiben und auf die Platte schreiben lassen (`sync`)
  3. Dateirechte der bisherigen Datei übernehmen (Unix)
  4. Temporäre Datei über die Zieldatei umbenennen
  - Schlägt das Umbenennen fehl (Windows: Datei von Editor, Sync-Client oder Virenscanner gesperrt), wird es bis zu dreimal im Abstand von 100 ms wiederholt. Danach Fehlermeldung, temporäre Datei löschen, `todo.txt` bleibt unverändert
- **Externe Änderungen:** Erkennung über einen Hash des Dateiinhalts (die Datei wird ohnehin vollständig gelesen; Änderungszeit und Größe allein sind zu ungenau). Ablauf in der REPL siehe Abschnitt 5.3. Unmittelbar vor dem Schreiben wird die Datei erneut gelesen und verglichen; weicht sie ab, wird nicht geschrieben
- **Zeilenenden:** vorhandene Zeilenenden (LF/CRLF) der Datei beibehalten; neue Dateien mit LF
- **Kodierung:** UTF-8; ein vorhandenes BOM bleibt erhalten
- Leerzeilen werden beim Anzeigen ignoriert, zählen aber für die Nummerierung mit und werden erst durch `/archive` entfernt
- **`done.txt`:** wird nur angehängt, nie neu geschrieben; daher keine Änderungserkennung nötig. Ein fehlender Zeilenumbruch am Dateiende wird vor dem Anhängen ergänzt

## 11. Architektur

Sprache: **Rust**, eine ausführbare Datei.

```
src/
├── main.rs          Einstieg: Startoptionen, Terminal-Prüfung, REPL
├── task.rs          Task-Modell
├── parser.rs        Zeile ↔ Task, verlustfrei
├── store.rs         Datei lesen/schreiben, atomar, Änderungserkennung
├── filter.rs        Filtersyntax parsen und anwenden
├── due.rs           Version 3: relative Fälligkeit auflösen (6.3), gemeinsame Datumsrechnung mit filter.rs
├── view.rs          Sortierung, Zuordnung Zeilennummer ↔ Aufgabe
├── render.rs        Ausgabe, Farben
├── repl.rs          Eingabe, History, Vervollständigung
├── config.rs        Konfiguration
├── undo.rs          Undo-Stapel
└── commands/
    ├── mod.rs       Command-Trait und Registry
    ├── add.rs
    ├── ls.rs
    ├── done.rs
    ├── edit.rs
    ├── del.rs
    ├── undo.rs
    ├── archive.rs
    ├── help.rs
    ├── use.rs       Version 2
    ├── pri.rs       Version 2
    ├── tags.rs      Version 2: /projects und /contexts
    └── agenda.rs    Version 3
```

### Command-Trait

```rust
pub trait Command {
    fn name(&self) -> &'static str;
    fn aliases(&self) -> &'static [&'static str] { &[] }
    /// Argumente für die Übersicht in /help, z. B. "Nr…"
    fn usage(&self) -> &'static str { "" }
    /// Einzeiler für /help
    fn summary(&self) -> &'static str;
    /// Ausführliche Hilfe für /help <befehl>
    fn help(&self) -> &'static str;
    /// Verwendet der Befehl Nummern? Dann wird er nach externer Änderung abgelehnt (5.3)
    fn uses_numbers(&self) -> bool { false }
    fn run(&self, args: &str, ctx: &mut Context) -> Result<Output>;
}
```

`/undo` meldet `uses_numbers` nicht, sondern prüft selbst gegen den Stand nach dem Undo-Schritt, damit es bei externer Änderung den Stapel leeren kann (6.2).

`Context` enthält Store, aktives Projekt (ab Version 2), Undo-Stapel, Konfiguration und einen `Prompter` für Interaktion. Eine „letzte Liste“ wird nicht benötigt, da Nummern Zeilennummern sind.

```rust
pub trait Prompter {
    /// Text vor einer Rückfrage anzeigen (z. B. die betroffenen Zeilen bei /del)
    fn show(&mut self, text: &str);
    /// Ja/Nein-Rückfrage; Enter, n und Strg+C ergeben false
    fn confirm(&mut self, question: &str) -> bool;
    /// Vorausgefüllte Eingabezeile; None bei Strg+C
    fn edit_line(&mut self, initial: &str) -> Option<String>;
}
```

In der REPL setzt `rustyline` den `Prompter` um, in Tests eine Attrappe mit vorgegebenen Antworten. Befehle greifen nie direkt auf das Terminal zu und bleiben dadurch ohne Terminal testbar. Ein neuer Befehl = eine neue Datei + ein Eintrag in der Registry.

### Kern und Oberflächen (Version 4)

Mit der Desktop-App (Abschnitt 12) wird das Projekt ein Cargo-Workspace mit einem gemeinsamen Kern:

```
crates/todo-core   Task, Parser, Store, Filter, Fälligkeit, View, Undo, Befehle, Zustand
crates/todo-cli    REPL, Terminal-Prüfung, Farben; erzeugt das Binary `todo`
apps/todo-ui       Desktop-App (Tauri 2): src-tauri hängt an todo-core, dazu das Frontend
```

Regeln:

- **Alle Logik liegt im Kern.** Filter, Sortierung, Agenda, Fälligkeit, Undo und Nummernprüfung gibt es nur einmal. CLI und App kümmern sich nur um Darstellung und Eingabe
- **Daten ändern sich nur über Befehle.** Auch Tastenkürzel der App führen intern einen Befehl aus (z. B. `x` auf Zeile 7 → `/done 7`); dadurch gelten Undo, Nummernprüfung und Erkennung externer Änderungen überall gleich
- **Keine Daten nur für eine Oberfläche.** Was die App speichert, kann die CLI lesen und ändern; die App legt keine eigenen Dateien neben `todo.txt` an

**Strukturierte Ausgabe:** `Output` liefert Daten statt fertigen Text. Die CLI erzeugt daraus die Textausgabe aus Abschnitt 8, die App ihre Anzeige (12.5):

```rust
pub enum Output {
    Nothing,
    Quit,
    /// Geänderte Zeilen, z. B. nach /add, /done, /pri, /edit, /del, /undo
    Changed { action: Action, lines: Vec<(usize, String)> },
    Listing(Listing),     // /ls
    Agenda(Agenda),       // /agenda
    Tags(Vec<TagCount>),  // /projects, /contexts
    Info(String),         // Hinweise wie „Keine Änderung“, „Nichts zu archivieren“
}
```

Fehler bleiben `Err` mit der Meldung aus dem Kern; beide Oberflächen zeigen denselben Text.

**Rückfragen in der App:** Der `Prompter` bleibt. Die App nutzt eine Umsetzung mit vorab gegebenen Antworten: Ein Befehl wird zuerst ohne Antwort ausgeführt; fragt er nach (`confirm`, `edit_line`), bricht er ohne Änderung ab und die App erhält Frage und Vorschau. Nach der Antwort im Dialog bzw. im Bearbeiten-Modus führt die App den Befehl erneut mit der Antwort aus. Hat sich die Datei dazwischen geändert, greift die normale Prüfung aus 5.3.

**Dateiüberwachung:** Die App beobachtet `todo.txt` (Crate `notify`) und lädt bei Änderungen neu, damit REPL, App und Texteditor parallel genutzt werden können. Die Regeln für Nummern nach externen Änderungen (5.3) gelten unverändert.

### Bibliotheken (Crates)

| Zweck | Crate |
|---|---|
| REPL, History, Vervollständigung | `rustyline` (Alternative: `reedline`) |
| Startoptionen (`-f`, `--plain`, `--help`, `--version`) | `clap` |
| Datum | `chrono` |
| Konfiguration | `toml` (direkt als Tabelle gelesen, um unbekannte Einträge melden zu können) |
| Pfade (Home) | `dirs` |
| Farben | `owo-colors` |
| Fehler | `anyhow` |
| Windows-Konsole (Terminal-Prüfung, ANSI-Farben) | `windows-sys` |
| Tests | `tempfile` |
| Desktop-App (Version 4) | `tauri` 2, `notify`; Frontend mit Svelte, TypeScript und Vite |
| Konfiguration schreiben (Version 4, nur App) | `toml_edit` – erhält Kommentare und Reihenfolge |

### Build

- `cargo build --release`
- Linux: zusätzlich `x86_64-unknown-linux-musl` für ein statisches Binary
- Releases für: macOS arm64/x86_64, Windows x86_64 – automatisch per GitHub Actions (`.github/workflows/release.yml`) beim Push eines Tags `vX.Y.Z`, der zur Version in `Cargo.toml` passen muss; vorher laufen Clippy und Tests auf macOS und Windows
- Linux-Releases vorerst nicht; selbst bauen mit `cargo build --release`
- Ab Version 4 enthält ein Release je Plattform **ein Paket** mit Desktop-App und CLI in derselben Version (macOS `.dmg`, Windows `.exe`-Installer); einzeln wird die CLI nicht ausgeliefert. Gebaut wird mit `npm run bundle` in `apps/todo-ui`
- Befehl `todo` im Terminal: Unter Windows trägt der Installer seinen Ordner in den `PATH` des Benutzers ein und entfernt ihn beim Deinstallieren. Unter macOS liegt die CLI in `todo.app` und wird in den Einstellungen der App eingerichtet (12.8)

## 12. Desktop-App (Version 4)

### 12.1 Zweck und Abgrenzung

- Die App ergänzt die REPL um Übersichten: Agenda, Liste, Projekte, Kalender. Die REPL bleibt vollwertig und unverändert; beide arbeiten auf derselben `todo.txt` über denselben Kern (11) und können gleichzeitig laufen
- Erfasst und geändert wird weiterhin über Befehle: Die App hat eine Befehlszeile mit genau der Syntax der REPL (Freitext, `/befehle`, Filter aus Abschnitt 7)
- Plattformen: macOS und Windows als Release, Linux selbst bauen (wie in 11, Build)
- Startoptionen gibt es nicht. Welche `todo.txt` geöffnet wird, regeln Konfiguration und erster Start (12.8)

### 12.2 Grundregel: komplett per Tastatur bedienbar

Jede Funktion der App ist ohne Maus erreichbar. Die Maus ist eine Ergänzung, nie Voraussetzung. Daraus folgt:

- Es gibt immer genau **einen Fokus**, und er ist deutlich sichtbar (blauer Rahmen)
- Eine **Tastenleiste** am unteren Rand zeigt die Kürzel, die im aktuellen Bereich gelten
- Keine Funktion nur per Tooltip, Rechtsklick oder Ziehen
- Unter macOS gilt ⌘ statt Strg

**Fokusbereiche:**

| Bereich | Hinein | Heraus |
|---|---|---|
| Befehlszeile (Fokus beim Start) | `n` für eine neue Aufgabe (leere Zeile), `/` für einen Befehl (die Zeile enthält danach `/`; ein vorhandener Entwurf bleibt unverändert), `:` springt nur hinein | `Esc` → Liste |
| Liste bzw. Inhalt der Ansicht | `Esc` aus der Befehlszeile | `/` → Befehlszeile |
| Filterfeld (Ansicht Liste) | `f` | `Enter` oder `Esc` → Liste |
| Dialog, Datumswähler | öffnen sich selbst | `Esc` → vorheriger Bereich |

**Maus:** Ein Klick bewirkt dasselbe wie die entsprechende Taste und setzt Auswahl und Fokus mit, damit eine Taste danach immer das angeklickte Element trifft.

| Element | Klick | Doppelklick |
|---|---|---|
| Aufgabe (Agenda, Liste, Kalender) | wählt sie aus wie `j` / `k` | bearbeitet sie wie `e` |
| Projektkarte, Projekt oder Kontext | öffnet die Liste mit den offenen Aufgaben, wie `Enter` auf der Karte | – |
| Tag im Kalender | wählt ihn aus wie die Pfeiltasten | öffnet ihn als Liste wie `Enter` |
| Navigation, Reiter der Liste | wie `Strg 1` … `Strg 4`, `Strg ,` bzw. `Tab` | – |
| Zeile in den Einstellungen | wählt sie aus; auf einem festen Wert wird er gesetzt, auf Text oder Zahl öffnet sich das Eingabefeld | – |

**Kürzel überall:**

| Taste | Wirkung |
|---|---|
| `Strg 1` … `Strg 4` | Agenda, Liste, Projekte, Kalender |
| `Strg K` | Befehlspalette (durchsuchbare Liste aller Befehle) |
| `Strg Z` | `/undo` (in der Befehlszeile nur, wenn sie leer ist; sonst Undo im Textfeld) |
| `Strg L` | Verlauf: Protokoll der letzten Befehle mit ihren Ergebnissen, wie die Ausgabe im Terminal |
| `Strg ,` | Einstellungen (12.8) |
| `?` | Hilfe, wie `/help` (außerhalb von Textfeldern) |

**Kürzel in der Liste und der Agenda** – jede Taste führt intern einen Befehl aus (11):

| Taste | Befehl |
|---|---|
| `j` / `k` oder `↓` / `↑` | Auswahl bewegen |
| `x` | `/done Nr` |
| `e` | `/edit Nr` (12.6) |
| `p` | `/pri Nr` mit Eingabe der Priorität |
| `t` | Fälligkeit ändern: öffnet den Datumswähler (12.4), Ergebnis wie `/edit` |
| `d` | `/del Nr` mit Rückfrage |
| `u` | `/undo` |
| `n` | neue Aufgabe: Fokus in eine leere Befehlszeile (ein angefangener Aufgabentext bleibt stehen, ein angefangener Befehl wird verworfen); in Projekten mit vorbelegtem `+projekt`, im Kalender mit `due:` des gewählten Tages |

### 12.3 Ansichten

Gemeinsamer Rahmen: links eine Navigation (Ansichten, Projekte und Kontexte mit Anzahl offener Aufgaben), unten Befehlszeile und Tastenleiste. Nummern sind überall die Zeilennummern (5.3) und immer sichtbar.

| Ansicht | Inhalt |
|---|---|
| **Agenda** (Startansicht, `start_view`) | wie `/agenda` (6.2): Überfällig, Heute, Morgen, Übermorgen; daneben die nächsten 7 Tage mit Anzahl fälliger Aufgaben |
| **Liste** | wie `/ls`: Spalten Nr, Priorität, Aufgabe, Erstelldatum (`TT.MM.JJJJ`, ohne Datum „–“), Fälligkeit; Reiter „Offen“ (= `/ls`), „Bald fällig“ (= `due<7d`), „Erledigt“ (= `status:done`); ein Filterfeld mit der Syntax aus Abschnitt 7, das beim Tippen filtert. Reiter und Filter lassen sich kombinieren |
| **Projekte** | je Projekt: offene und erledigte Aufgaben (inkl. `done.txt`), Anzahl bald fälliger bzw. überfälliger Aufgaben, nächste Aufgabe. `Enter` öffnet die Liste mit diesem Projekt als Filter, `a` setzt es wie `/use` aktiv |
| **Kalender** | Monatsraster mit Anzahl fälliger Aufgaben je Tag, heute hervorgehoben, Überfälliges rot; rechts die Aufgaben des gewählten Tages. `← →` Tag, `↑ ↓` Woche, `Bild↑ Bild↓` Monat, `h` heute, `n` neue Aufgabe mit diesem `due:`, `m` markierte Aufgabe auf diesen Tag verschieben |

Aufgaben werden in allen Ansichten **vollständig** angezeigt, nie gekürzt: Lange Texte brechen um, die Zeile wird so hoch wie nötig, auch lange Wörter wie URLs brechen um. `+projekt`- und `@kontext`-Tokens stehen am Ende des Textes. Die markierte Zeile bleibt beim Bewegen im sichtbaren Bereich.

### 12.4 Befehlszeile

- Prompt `todo>`, mit aktivem Projekt `todo +digra>`; Syntax, Vervollständigung (`Tab`) und Verlauf (`↑`) wie in der REPL (5.2)
- `+projekt`, `@kontext`, Priorität und `due:` werden beim Tippen in ihren Farben dargestellt
- **Vorschau beim Tippen, gleich beim Erfassen und Bearbeiten:** Über der Befehlszeile steht, wie die Zeile gespeichert würde – Priorität, Erstellungsdatum, Fälligkeit (relative Angabe aufgelöst, z. B. „fällig Fr 18.12. (aus due:fr)“), Projekte und Kontexte. Beim Erfassen erscheinen auch das automatisch ergänzte Datum und ein per `/use` angehängtes Projekt („+digra (aktives Projekt)“). Bei Befehlen (`/…`) gibt es keine Vorschau
- **Beim Tippen nichts Rotes:** Ein unvollständiges oder ungültiges `due:` zeigt neutral „fällig –“, die übrigen Felder bleiben sichtbar; andere Probleme (z. B. `x ` am Anfang beim Erfassen) stehen als grauer Hinweis daneben. Als Fehler erscheinen sie erst bei Enter, mit der Meldung aus dem Kern
- **Datumswähler:** Steht der Cursor in einem `due:`-Wort (beim Erfassen und Bearbeiten), erscheint ein Monatskalender über der Befehlszeile, ohne den Fokus zu nehmen: Man tippt weiter, und der Kalender markiert den Tag, den der getippte Wert ergibt (`due:fr` → Freitag); solange der Wert noch kein Datum ergibt, zeigt er den aktuellen Monat ohne Markierung. Er verschwindet, sobald der Cursor das Wort verlässt (z. B. mit Leerzeichen); `Esc` blendet ihn aus, ohne die Befehlszeile zu verlassen. `Tab` gibt ihm den Fokus zum Wählen per Tastatur; steht schon ein Datum da, öffnet er auf diesem Tag. Tasten: `← →` Tag, `↑ ↓` Woche, `Bild↑ Bild↓` Monat, `h` heute, Ziffern springen zum Tag, `Enter` setzt `due:JJJJ-MM-TT` ein, `Esc` schließt ihn und lässt `due:` stehen. Tage mit fälligen Aufgaben sind markiert. In der REPL gibt es den Datumswähler nicht
- **Lange Eingaben:** Das Feld bricht um und wächst nach oben bis 4 Zeilen, danach scrollt es. Gespeichert wird immer genau eine Zeile: `Enter` speichert, `Umschalt+Enter` fügt keinen Zeilenumbruch ein, eingefügte Zeilenumbrüche werden zu Leerzeichen (mit Hinweis). `↑` holt in der ersten Zeile die letzte Eingabe, sonst bewegt es den Cursor. Nach dem Speichern ist das Feld wieder einzeilig

### 12.5 Ergebnisse von Befehlen

Die App gibt keinen Text aus wie das Terminal, sondern zeigt jedes Ergebnis dort, wo es hingehört. Eine Statuszeile direkt über der Befehlszeile zeigt Meldungen; sie verdeckt keinen Inhalt.

| Befehlsart | Anzeige |
|---|---|
| Ändernd: Freitext, `/add`, `/done`, `/pri`, `/edit`, `/del`, `/undo` | Die Ansicht aktualisiert sich sofort, die betroffene Zeile wird kurz hervorgehoben und in den sichtbaren Bereich gebracht. Die Statuszeile zeigt Nummer und gespeicherte Zeile wie die REPL (z. B. `+ 25 2026-12-12 … due:2026-12-19`, bei relativer Eingabe – auch beim Bearbeiten – mit Hinweis „aus due:sa“) und `Strg Z` rückgängig. Die Befehlszeile wird geleert und behält den Fokus |
| Abfragen: `/ls`, `/agenda`, `/projects`, `/contexts` | wechseln in die passende Ansicht. `/ls` übernimmt den Filter ins Filterfeld; die Statuszeile zeigt `n von m Aufgaben` wie in 6.2; der Fokus springt auf die erste Zeile. `/ls` ohne Filter leert das Filterfeld. Der Filter bleibt beim Wechsel der Ansicht erhalten, wird aber nicht gespeichert |
| Fehler | rote Meldung in der Statuszeile mit dem Text aus dem Kern; die Eingabe bleibt stehen und kann korrigiert werden; die Ansicht ändert sich nicht |
| Rückfragen: `/del`, `/archive` | Dialog mit den betroffenen Zeilen und der Frage. `j` bestätigt; `n`, `Enter` und `Esc` bedeuten Nein – wie `[j/N]` in der REPL |
| `/edit` | Bearbeiten-Modus (12.6) |
| `/help` | Bereich über dem Inhalt mit Befehlen und Beispielen, `Esc` schließt ihn |
| Hinweise, z. B. „Keine Änderung“, „Nichts zu archivieren“ | neutrale Meldung in der Statuszeile |
| `/quit` | beendet die App |

### 12.6 Bearbeiten (`/edit`, `e`)

- Die Befehlszeile wechselt in den Bearbeiten-Modus: Prompt `bearbeiten 19>`, vorausgefüllt mit der vollständigen Zeile wie in der Datei (wie 6.2); die Zeile bleibt in der Ansicht sichtbar und markiert
- Darüber steht die Vorschau wie beim Erfassen (12.4), zusätzlich mit dem bisherigen Fälligkeitsdatum, wenn es sich ändert. Ein vorangestelltes `x ` zeigt „wird als erledigt gespeichert“. Fehler erscheinen erst bei Enter
- `Enter` speichert (Regeln aus 6.2 und 6.3), `Esc` bricht ab; danach geht der Fokus zurück zur Zeile
- Hat sich die Datei während des Bearbeitens geändert, wird nicht gespeichert (5.3, 10); der bearbeitete Text bleibt stehen, damit nichts verloren geht

### 12.7 Farben und Zustände

Die Farben der Tokens folgen Abschnitt 8. Zusätzlich bedeuten in der ganzen App:

| Farbe | Bedeutung |
|---|---|
| Blau | Fokus, aktiver Filter |
| Grün | Erfolg, heute, neu angelegte Zeile |
| Rot | Fehler, überfällig, Löschen |
| Gelb | Bearbeiten-Modus |

Farben unterscheiden sich auch in der Helligkeit und werden immer von Text oder Symbol begleitet, damit nichts nur über die Farbe erkennbar ist.

### 12.8 Einstellungen und erster Start

**Welche `todo.txt` die App öffnet** – die erste zutreffende Regel gilt:

1. Umgebungsvariable `TODO_FILE`
2. Eintrag `file` in der Konfiguration
3. `~/todo.txt`, wenn sie existiert
4. sonst erster Start (unten)

Wird die App aus Dock, Finder oder Startmenü gestartet, sieht sie keine Umgebungsvariablen aus der Shell-Konfiguration (`.zshrc` o. Ä.). Für die App ist deshalb `file` in `config.toml` der übliche Weg; die Einstellungen zeigen immer, woher der Pfad stammt.

**Einstellungen (`Strg ,`, unter macOS `⌘ ,`):**

- Eigene Ansicht mit allen Einträgen aus Abschnitt 9, gruppiert nach „Datei“, „Allgemein – CLI und App“ und „App“. Jede Zeile zeigt Bezeichnung, Schlüssel in der Datei, aktuellen Wert und Herkunft: „aus config.toml“, „aus TODO_FILE“, „Standard“ oder „nur CLI“
- Komplett per Tastatur: `j k` wählen, `← →` wechselt zwischen festen Werten (z. B. Startansicht, Design, Ja/Nein), `Enter` ändert Text- und Zahlenwerte, `Entf` setzt auf den Standard zurück (Eintrag wird aus der Datei entfernt), `o` öffnet `config.toml` im Standard-Editor des Systems, `Esc` zurück zur vorherigen Ansicht
- Jede Änderung wird sofort gespeichert (Abschnitt 9) und in der Statuszeile bestätigt, z. B. `Gespeichert: start_view = "agenda" in config.toml`; `Strg Z` nimmt Einstellungen nicht zurück und wird dort nicht angeboten
- Es gelten dieselben Regeln wie beim Lesen: relative Pfade sind nicht erlaubt, ungültige Werte werden mit Fehlermeldung abgelehnt und der bisherige Wert bleibt. Ein neuer Pfad für `file` wird nur gespeichert, wenn sein Verzeichnis existiert und sich die Datei lesen lässt
- Ein Wert aus `TODO_FILE` lässt sich nicht in der App ändern; die Zeile weist darauf hin
- Die App beobachtet `config.toml`; Änderungen im Editor werden sofort übernommen, auch `file` und auch auf der geöffneten Einstellungsseite. Das gilt ebenso, wenn die Datei oder ihr Verzeichnis erst später entsteht
- Ist `config.toml` nach dem Bearbeiten fehlerhaft oder lässt sich die neue Datei nicht öffnen, arbeitet die App mit den bisherigen Einstellungen bzw. der bisherigen Datei weiter und zeigt eine Warnung
- Darstellung (`theme`, `font_size`) wirkt sofort; `theme = "system"` folgt dem System auch im laufenden Betrieb. `start_view` wirkt beim nächsten Start; `agenda_days` und `default_sort` beim nächsten Anzeigen der Ansicht

**Befehl `todo` im Terminal (nur macOS):** Eine Zeile in der Gruppe „App“ legt die Verknüpfung `/usr/local/bin/todo` auf die CLI in `todo.app` an oder entfernt sie; sie steht nicht in `config.toml`.

- Gehört der Ordner dem System, fragt macOS nach dem Kennwort; Abbrechen ändert nichts
- Liegt dort schon etwas, das nicht zur App gehört, bleibt es unberührt und die App meldet einen Fehler. Eine Verknüpfung auf eine verschobene `todo.app` wird ersetzt
- Startet die App vom Installationsabbild oder aus einer vorübergehenden Kopie, muss sie zuerst in den Ordner „Programme“
- Ist die CLI zusätzlich einzeln installiert (z. B. in `~/.local/bin`), weist die App darauf hin, dass jene Version Vorrang haben kann

**Datei wechseln:** Ändert sich `file`, lädt die App die neue Datei. Der Undo-Stapel wird geleert, weil sich seine Schritte auf die alte Datei beziehen (wie nach `/archive`), und ein aktives Projekt (`/use`) wird aufgehoben. Eine angefangene Bearbeitung oder Rückfrage wird abgebrochen, weil sich ihre Nummer auf die alte Datei bezieht.

**Erster Start:** Greift keine der Regeln 1–3, zeigt die App statt der Agenda einen Einrichtungsdialog:

1. Eingabefeld für den Pfad zur `todo.txt`, vorbelegt mit `~/todo.txt`; `Tab` vervollständigt Verzeichnisse und Dateien. `Strg O` öffnet zusätzlich den Dateiauswahl-Dialog des Systems
2. Existiert die Datei nicht, Hinweis wie in 5.1: sie wird beim ersten Speichern angelegt. Existiert das Verzeichnis nicht, Fehlermeldung, der Dialog bleibt offen
3. `Enter` schreibt `file` in `config.toml` und öffnet die Startansicht; `Esc` beendet die App ohne Änderung

## 13. Tests

- **Parser:** Roundtrip-Tests – jede Zeile aus einem Testkorpus muss nach Lesen und Schreiben byte-identisch sein
- **Befehle:** Unit-Tests gegen eine Datei im temporären Verzeichnis, Rückfragen über einen Test-`Prompter`
- **Store:** atomares Schreiben (kein Teilinhalt nach Abbruch), Symlink bleibt Symlink, Dateirechte bleiben erhalten, Erkennung externer Änderungen, `/undo` nach externer Änderung wird abgelehnt, CRLF- und LF-Dateien, BOM, fehlender Zeilenumbruch am Dateiende, nicht vorhandene Datei
- **Datum:** Tests mit fest vorgegebenem „heute“ (z. B. Monatsende, Schaltjahr für `m`)
- **Filter:** Tabellengetriebene Tests je Filterart
- **Nummern:** `/add`, `/done`, `/edit`, `/del` verändern keine fremde Zeilennummer; `/archive` erhält die Reihenfolge, und ein Abbruch zwischen beiden Schreibschritten verliert keine Aufgabe
- **Plattform:** manueller Test der REPL in Windows Terminal und Git Bash (mintty) vor Version 1.0
- **Agenda (Version 3):** Gruppen und Sortierung mit fest vorgegebenem „heute“, leere Gruppen, `agenda_days`, Filter und `/use`, Ablehnung von `status:`
- **Relative Fälligkeit (Version 3):** tabellengetriebene Tests je Eingabeform mit fest vorgegebenem „heute“ (Wochentag gleich heute, `31` in kurzen Monaten, Jahreswechsel, `1m` am Monatsende); ungültige Werte; mehrere `due:` in einer Zeile; Rest der Zeile byte-genau; Umwandlung bei `/edit`
- **Kern und Oberflächen (Version 4):** Befehle liefern die erwartete strukturierte Ausgabe; die Textausgabe der CLI bleibt gegenüber Version 3 unverändert; Rückfragen in zwei Schritten mit externer Änderung dazwischen
- **Konfiguration (Version 4):** die CLI überspringt `[app]` ohne Warnung; Schreiben aus der App erhält Kommentare, Reihenfolge und unbekannte Einträge; ungültige Werte werden abgelehnt; `Entf` entfernt den Eintrag; Reihenfolge der Dateisuche aus 12.8
- **Desktop-App (Version 4):** manueller Test aller Abläufe nur mit Tastatur, ohne Maus, unter macOS und Windows; App und REPL gleichzeitig auf derselben Datei; Start aus Dock bzw. Startmenü ohne `TODO_FILE`; erster Start ohne `config.toml`

## 14. Offene Fragen

- **Mehrere Zeilen einfügen:** später optional „3 Aufgaben anlegen?“ statt Zusammenfügen zu einer Zeile (12.4)
- **Info-Bereich:** optionaler Detailbereich zur markierten Aufgabe (z. B. Taste `i`); für die Bedienung nicht nötig
- **Tastenbelegung:** `t`, `m`, `a`, `n` und `Strg L` sind Vorschläge und werden mit dem ersten lauffähigen Stand der App überprüft

### Entschieden in 0.3

- **Ein Paket für App und CLI:** beide arbeiten auf denselben Dateien und sollen dieselbe Version haben; die CLI wird nicht mehr einzeln ausgeliefert
- **CLI bleibt schlank:** kein Kalender und keine Vollbild-Oberfläche im Terminal; `/agenda` und relative Fälligkeit kommen aber auch in die REPL, weil sie im gemeinsamen Kern liegen
- **Desktop-App statt TUI:** Übersichten gehören in eine eigene App mit Tauri; ein TUI-Entwurf wurde verworfen
- **Erfassen per Befehl:** auch in der App über die Befehlszeile; Tastenkürzel sind nur Abkürzungen für Befehle
- **Gespeichert wird absolut:** relative Fälligkeit wird beim Speichern umgewandelt, die Datei bleibt todo.txt-kompatibel
- **Frontend der App:** Svelte mit TypeScript – klein, wenig Boilerplate, passt zu wenigen Ansichten mit viel Tastatur-Logik
- **Kein eigener Planungs-Marker:** Aufgaben für heute ohne feste Frist bekommen `due:heute`; kein zusätzliches Token außerhalb des todo.txt-Standards

### Entschieden in 0.2

- **Wiederkehrende Aufgaben (`rec:`):** vorerst weggelassen (siehe Nicht-Ziele); kann später ergänzt werden, da `rec:` schon jetzt verlustfrei erhalten bleibt
- **Keine Shell-Befehle:** Bedienung nur über die REPL; damit entfallen Konflikte der Filtersyntax mit Shell-Sonderzeichen
- **Name:** `todo`. Hinweis: Ein vorhandener Shell-Alias `todo` (z. B. für todo.sh) überdeckt das Binary und muss ggf. entfernt werden
- **Nummern:** Zeilennummer in `todo.txt` wie bei todo.sh, keine Kurz-Hashes (5.3)
- **Archivieren:** nicht automatisch bei `/done`, sondern nur per `/archive`, da sonst jede Erledigung die Nummern verschiebt
