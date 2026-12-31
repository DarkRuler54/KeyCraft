# Änderungen

## 1.1.1

- Bei langen Texten prüft KeyCraft die Windows-Zwischenablage nach dem Schließen erneut.
  Eine neuere Kopie behält Vorrang. Ein zusätzlicher Fokuswechsel oder eine weitere
  Eingabe bricht wartende Einfügevorgänge ab. Eingabefelder mit dem Windows-Forms-
  Passwortmerkmal werden berücksichtigt.
- Einfg als Bestätigung, Wortgrenzen nach Ersetzungen und die Regeln für Buchstaben
  mit Umlauten sind korrigiert. Tab und Enter in Vorlagen werden auch bei langen
  Texten als Tastendrücke verarbeitet. Esc unterbricht Makropausen.
- Formulare markieren Vorgabewerte beim Wechsel per Tab. Fehler in Verweisen,
  Wiederholungen und Größenüberschreitungen werden vor der Ausgabe gemeldet.
- Im Editor werden Makros an der Schreibmarke eingefügt. Suche, Duplikate, Rückgängig,
  Tastenzuweisung und Löschbestätigungen beziehen sich auf den jeweiligen Eintrag.
  Die Zwischenablage-Ansicht verändert keine verdeckte Auswahl.
- Import und Export prüfen Ordnerzuordnungen, Nummern, Tiefe und Dateipfade.
  Alte Profile mit 64 Ebenen sind lesbar. Ein fehlgeschlagener Export schont
  eine vorhandene Sicherung.
- Das Setup berücksichtigt vorhandene Autostart-Einstellungen und schreibt die
  neue Programmdatei erst nach vollständiger Kopie. Die optionale Profilbereinigung
  lässt eigene Dateien und Unterordner stehen.
- Das Quellpaket enthält beide READMEs und ist in der Prüfsummendatei enthalten.

## 1.1.0

- Vorlagen können vor dem Einfügen Eingaben, Auswahllisten, Optionsfelder und Kontrollkästchen anzeigen.
- Der Zwischenablage-Verlauf ist pro Sitzung freiwillig und bleibt im Arbeitsspeicher.
  Vorhandene Verlaufsdateien aus 1.0 lassen sich nach Bestätigung entfernen.
- Statistik und Autostart sind bei neuen Installationen standardmäßig aus.
- Anhalten unterbricht Kürzelerkennung, globale Tastenkürzel und das Sammeln kopierter Texte.
  Die Vorschau zeigt einen Platzhalter für die Zwischenablage.
- „Nur tippen“ umgeht die automatische Zwischenablage bei langen Texten.
  Neue Kopien werden bei der Wiederherstellung berücksichtigt.
- Importordner starten deaktiviert. Die Übernahme einer Auswahl erfordert eine Bestätigung.
- Deutsche GitHub-Anleitung und Datenschutzhinweise ergänzt.

## 1.0.0

- Erste Veröffentlichung: Textbaustein-Bibliothek mit Ordnern, Autotext mit einstellbaren
  Regeln davor/danach, Tastenkürzel, Popup-Menü (Alt+Leertaste), Makros, Zwischenablage-Verlauf,
  Statistik, Autokorrektur, Import/Export, Infobereich und Autostart.
- Setup für alle Benutzer (C:\Programme\KeyCraft, mit Administratorrechten) und Deinstallation
  über „Apps“; portable Version als ZIP.
- Keine zusätzlichen Laufzeitbibliotheken nötig (C-Laufzeit fest eingebunden).
