# Datenschutz bei KeyCraft 1.1.1

**Kann ich KeyCraft DSGVO-konform einsetzen?** Das ist je nach Nutzung möglich. Eine pauschale
Bestätigung gibt es für diese Version nicht. Hier steht, welche Daten die App verarbeitet und
welche Punkte du vor dem Einsatz prüfen solltest. Es gab keine unabhängige Datenschutzprüfung.

## Was passiert mit meinen Daten?

Die geprüfte Windows-Version hat keine eigene Cloud-Anbindung, Benutzerkonten, Telemetrie oder
eingebaute Übermittlung an den Entwickler. Diese Einschätzung beruht auf dem Quellcode.
Es gab keine Messung des Netzwerkverkehrs. Windows, andere Programme und gegebenenfalls
die IT-Verwaltung können Daten unabhängig von KeyCraft verarbeiten.

| Funktion | Verarbeitete Daten | Dauer und Kontrolle |
| --- | --- | --- |
| Kürzelerkennung und Autokorrektur | KeyCraft verarbeitet im aktiven Zustand Tastendrücke systemweit. Für die Erkennung bleiben bis zu 32 Zeichen plus ein vorheriges Zeichen im Arbeitsspeicher. | Keine Protokolldatei der getippten Zeichen. **Anhalten** stoppt die Erkennung, meldet die globalen Tastenkürzel ab und löscht den Eingabepuffer. |
| Textbausteine | Inhalte, Beschreibungen, Makros, Ordner, Kürzel und zugehörige Regeln in `phrases.json` | Automatisch gespeichert, bis du sie änderst oder löschst. **Strg+Alt+C** kopiert die Auswahl über Windows. Erst nach Bestätigung wird sie als Baustein übernommen. |
| Einstellungen | Optionen, Tastenkürzel und programmspezifische Regeln in `settings.json` | Bleiben über Neustarts erhalten. Autostart ist optional und verwendet die Windows-Registrierung. |
| Formulare | Feldwerte werden zum Einfügen in das Zielprogramm verarbeitet. | Die Antworten werden nicht in die Vorlage geschrieben. Vorgaben, die du direkt in die Vorlage einträgst, sind Teil der Bibliothek. |
| Statistik | Nach Aktivierung Zähler, Baustein-IDs, erster Nutzungstag und letzter Zähltag in `stats.json` | Anfangs aus. Ausschalten beendet die Zählung. **Statistik → Statistik zurücksetzen** setzt auch frühere Zähler zurück. |
| KeyCraft-Verlauf | Bei Aktivierung kopierte Texte aus anderen Programmen, im Standard bis zu 20 Einträge. | Bei jedem Start aus. Nur im Arbeitsspeicher. **Anhalten** pausiert den Verlauf. **Verlauf leeren**, Abschalten der Aufzeichnung oder **Beenden** verwirft die Einträge. |
| Export | Gesamte Bibliothek einschließlich inaktiver Ordner und Makros | Unverschlüsselte JSON-Datei am gewählten Ort. Exportdateien und Backups separat löschen. |

## So schützt du vertrauliche Eingaben

1. **Vor sensiblen Eingaben auf Anhalten klicken.** KeyCraft überspringt erkannte klassische Windows-Passwortfelder und entsprechend gekennzeichnete Windows-Forms-Textfelder.
   Browser, eigene Bedienelemente und entfernte Desktops können solche Felder anders darstellen.
   Verlasse dich deshalb nicht auf die automatische Erkennung. Die Erkennung nutzt den
   [Windows-Stil für Passwortfelder](https://learn.microsoft.com/en-us/windows/win32/controls/edit-control-styles).
2. **Nur notwendige Daten speichern.** Vermeide Passwörter, Zugangsschlüssel und vertrauliche Falldaten in Vorlagen.
   Verwende Eingabefelder für wechselnde Namen. Prüfe das aktive Fenster vor dem Einfügen.
   Ein Fensterwechsel kann eine Ausgabe abbrechen. Ein Wechsel innerhalb desselben Fensters ist schwieriger zu erkennen.
3. **Zwischenablage bewusst nutzen.** Auch bei ausgeschaltetem Verlauf kann KeyCraft längere Texte über die
   Windows-Zwischenablage einfügen. Standardmäßig liegt die Schwelle bei mehr als 100 Zeichen.
   Bei **Einstellungen → Allgemein → Nur tippen** entfällt dieser automatische Weg.
   Das Makro `{#insertclipboard}`, die Übernahme einer Auswahl und manuelles Kopieren verwenden sie weiterhin.
4. **Windows separat prüfen.** Für temporäre Texte beim automatischen Einfügen setzt KeyCraft das
   [Windows-Kennzeichen gegen Verlauf und Synchronisierung](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats).
   Andere Programme können währenddessen weiterhin auf die Zwischenablage zugreifen.
   KeyCraft überspringt beim Sammeln entsprechend gekennzeichnete Inhalte. Viele vertrauliche Texte haben kein solches Kennzeichen.
   Manuelle Kopien und die Auswahlübernahme können im Windows-Verlauf oder bei anderen Zwischenablage-Tools landen.
5. **Sicherungen und Geräte absichern.** Die App verschlüsselt ihre Dateien nicht selbst.
   Nutze getrennte Windows-Konten, beschränkte Zugriffsrechte, Geräteschutz und bei Bedarf verschlüsselte Datenträger.
   Prüfe auch die Sicherung oder Synchronisierung des Windows-Profils.

Bei eingeschalteter Wiederherstellung versucht KeyCraft nach dem automatischen Einfügen den vorherigen einfachen
Text wiederherzustellen. Bei Bildern oder formatierten Inhalten wechselt es nach Möglichkeit zum Tippen.
Eine neuere Kopie hat Vorrang. Beim Kopieren einer Auswahl, einem Abbruch oder einer gesperrten Zwischenablage
ist die Wiederherstellung nicht garantiert. Das Leeren in KeyCraft löscht weder die Windows-Zwischenablage
noch Kopien im Zielprogramm.

## Daten ansehen, korrigieren oder löschen

- Bausteine im Editor ändern oder über **Löschen** entfernen. Bei Bedarf vorher die Bibliothek exportieren.
- Nach dem Wechsel von Version 1.0 unter **Zwischenablage → Alte Verlaufsdateien löschen** die früheren
  Dateien `clipboard.json` und `clipboard.json.tmp` nach Bestätigung entfernen. Sie werden nicht automatisch eingelesen.
- Für einen vollständigen lokalen Neustart KeyCraft über das Symbol neben der Uhr **beenden**.
  Öffne mit **Win+R** den Ordner `%APPDATA%\KeyCraft`. Prüfe vor dem Löschen, ob du noch eine Sicherung brauchst.
  Dort können neben den JSON-Dateien auch temporäre Dateien liegen. Das gilt auch für die portable Version.
- Der Deinstallationsassistent fragt nach dem Entfernen der Daten. Bei Zustimmung entfernt er die vier bekannten JSON-Profildateien und ihre temporären Kopien. Andere Dateien und Unterordner bleiben erhalten. Prüfe den angezeigten Profilordner,
  insbesondere bei einem abweichenden Administratorkonto. Andere Benutzerprofile, Exporte, Backups,
  Windows-Verlauf und bereits versendete Texte musst du getrennt berücksichtigen.
  Normales Löschen ist keine Garantie für eine forensisch sichere Löschung.

## Was gilt bei privater oder geschäftlicher Nutzung?

Für ausschließlich persönliche oder familiäre Tätigkeiten einer natürlichen Person kann die Ausnahme
nach [Art. 2 Abs. 2 Buchst. c DSGVO](https://eur-lex.europa.eu/legal-content/DE/ALL/?uri=CELEX%3A32016R0679#art_2)
greifen. Berufliche oder geschäftliche Nutzung fällt nicht unter diese Ausnahme.

Verarbeitet eine Organisation personenbezogene Daten mit KeyCraft, sollte sie insbesondere folgende Punkte prüfen und dokumentieren.

- **Zweck und Rechtsgrundlage** für die jeweiligen Daten bestimmen. Besonders geschützte Daten benötigen eine gesonderte Prüfung.
  Siehe [Art. 5, 6 und 9 DSGVO](https://eur-lex.europa.eu/legal-content/DE/ALL/?uri=CELEX%3A32016R0679#art_5) und
  die [Hinweise des Europäischen Datenschutzausschusses zur Rechtsgrundlage](https://www.edpb.europa.eu/sme/be-compliant/process-personal-data-lawfully_de).
- **Transparenz, Betroffenenrechte und Löschfristen** regeln, auch für Exporte und Sicherungen.
  Prüfen, wie sich Auskunft, Berichtigung und Löschung umsetzen lassen.
  Siehe [Art. 12 bis 22 DSGVO](https://eur-lex.europa.eu/legal-content/DE/ALL/?uri=CELEX%3A32016R0679#art_12).
- **Datenminimierung und Schutzmaßnahmen** festlegen. Tastaturverarbeitung, Kommunikation mit Zielprogrammen,
  Klartextdateien, optionale Statistiken und Zwischenablage dabei ausdrücklich berücksichtigen.
  Bei voraussichtlich hohem Risiko ist eine Datenschutz-Folgenabschätzung erforderlich.
  Siehe [Art. 25, 32 und 35 DSGVO](https://eur-lex.europa.eu/legal-content/DE/ALL/?uri=CELEX%3A32016R0679#art_25)
  und die [Sicherheitshinweise des Europäischen Datenschutzausschusses](https://www.edpb.europa.eu/sme/be-compliant/secure-personal-data_de).

Vor einem betrieblichen Einsatz sollten die zuständige IT und gegebenenfalls die Datenschutzbeauftragten die konkrete
Konfiguration und die eingesetzten Zielprogramme prüfen. Dieser Überblick ist keine Rechtsberatung und ersetzt
keine eigenen Informationen für betroffene Personen.

## GitHub und Support

Veröffentliche nur den geprüften Quellcode und Beispieldaten. Halte reale Bausteine, Einstellungsdateien,
Verläufe, Screenshots mit Echtdaten und personenbezogene Fehlerberichte aus öffentlichen Repositories und Issues heraus.
Für die Verarbeitung bei GitHub, in Supportkanälen oder durch eigene Online-Angebote ist eine separate Betrachtung nötig.
