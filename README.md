# KeyCraft

[English](README.en.md) · [Downloads](https://github.com/DarkRuler54/KeyCraft/releases)

**Textbausteine und Kürzel für Windows 10 und 11 · Deutsch · Kostenlose Vollversion · MIT**

Tippe `mfg` und drücke die Leertaste. KeyCraft setzt deine Grußformel ein. Mit `#termin`
öffnest du ein kleines Formular für Name, Datum und Uhrzeit. So kannst du denselben Text
für verschiedene Empfänger verwenden, ohne die Vorlage jedes Mal zu ändern.

KeyCraft läuft lokal auf Windows (64 Bit). Alle enthaltenen Funktionen sind kostenlos,
auch bei beruflicher Nutzung. Es gibt keine Kaufaufforderung, kein Konto und kein Ablaufdatum.

[Erste Schritte](#erste-schritte) · [Datenschutz](DATENSCHUTZ.md) · [Änderungen](CHANGELOG.md)

![KeyCraft mit Beispielbibliothek, Ordnern und dem Editor für die Grußformel](docs/keycraft.png)

## Installation

Wähle unter **Releases** eine der beiden Windows-Dateien, sobald eine Version veröffentlicht ist.

| Download | Verwendung |
| --- | --- |
| `KeyCraft-<Version>-Setup.exe` | Installiert für alle Benutzer mit Administratorrechten. Autostart ist optional. |
| `KeyCraft-<Version>-Windows-x64.zip` | Entpacken und `KeyCraft.exe` starten. Keine Installation erforderlich. Auch diese Variante speichert Daten im Windows-Profil. |

Die Dateien sind nicht digital signiert. Prüfe Quelle und Prüfsumme vor dem Start.
Du brauchst einen funktionierenden OpenGL-Grafiktreiber. Für die fertige App brauchst du keine Entwicklungswerkzeuge.

### Update auf 1.1.1

Sichere deine Bibliothek über **Exportieren** und starte das neue Setup. Die vorhandene
Bibliothek bleibt erhalten. Bei einem Update werden keine Beispiele in die eigenen
Bausteine hineinkopiert. Im Setup kannst du den Autostart für alle Benutzer überprüfen.
Der persönliche Autostart lässt sich in KeyCraft ändern, wenn kein gemeinsamer aktiv ist.

## Erste Schritte

1. Starte KeyCraft. Eine neue Bibliothek enthält Beispiele. Öffne den Windows-Editor
   und probiere `mfg` gefolgt von einem Leerzeichen. Im eigenen Bearbeitungsfenster ersetzt KeyCraft keine Kürzel.
2. Klicke in KeyCraft auf **Textbaustein** oder drücke **Strg+N**.
   Trage eine Beschreibung, deinen Text und ein kurzes Kürzel ein. Änderungen werden automatisch gespeichert.
3. Wähle bei **Ausführen**, ob der Text sofort, nach einem Trennzeichen oder nach einer Bestätigung erscheint.
   Über **Davor** kannst du verhindern, dass ein Kürzel mitten in einem Wort ausgelöst wird.
4. Zum Unterbrechen klicke auf **Anhalten**. Das Schließen des Fensters lässt die App standardmäßig
   im Infobereich neben der Uhr weiterlaufen. Rechtsklick auf das Symbol und **Beenden** beendet sie vollständig.

| Taste | Funktion |
| --- | --- |
| **Alt+Leertaste** | Textbausteine im aktuellen Programm auswählen |
| **Strg+Alt+C** | Markierten Text nach Bestätigung als Baustein übernehmen |
| **F3** | In KeyCraft nach Beschreibung, Kürzel oder Inhalt suchen |
| **Strg+Alt+G** | Grußformel der Beispielbibliothek einfügen |

Bereits belegte Kombinationen können unter **Einstellungen → Tastenkürzel** bzw. direkt am Baustein geändert werden.
Einfügen kann in geschützten Fenstern, bei höheren Berechtigungen oder in speziellen Eingabefeldern fehlschlagen.

## Vorlagen und Formulare

Wähle im Editor **Makro einfügen**. Ein Beispiel für eine persönliche Antwort ist

```text
{#formcombobox -text Anrede -items Hallo|Guten Tag} {#input -text Name -def Alex},

vielen Dank für deine Nachricht vom {#date}.
{#cursor}

Viele Grüße
```

Beim Auslösen fragt KeyCraft die Felder gemeinsam ab. **Einfügen** übernimmt die Antworten.
**Esc** bricht ab. Die Antworten ändern die Vorlage nicht. Die Vorschau zeigt Standardwerte.
Bleibt das Zielprogramm im Vordergrund, klicke zuerst auf KeyCraft in der Taskleiste.
Weitere Eingaben im Zielprogramm brechen die wartende Formularanfrage ab.

**Makro einfügen** setzt das Makro an der Schreibmarke ein oder ersetzt die markierte
Passage. Ein fehlender oder deaktivierter Verweis unterbricht die Ausgabe. Pro Ausführung
sind bis zu 8 Verweisebenen, 256 Verweise, 256 Felder und insgesamt 4096 explizite
Tastendrücke und Pausen möglich. Vorlage, Summe der verknüpften Texte und Ausgabe
dürfen jeweils höchstens 4 MiB UTF-8 belegen. Eine Taste kann 1 bis 100 Mal wiederholt
werden, eine Pause kann bis zu 60 Sekunden dauern.

| Beispiel | Ergebnis |
| --- | --- |
| `{#date}`, `{#time}`, `{#datetime -w}` | Datum, Uhrzeit oder Kalenderwoche |
| `{#datetime -f dddd, d. mmmm yyyy}` | Ausgeschriebenes deutsches Datum |
| `{#insert mfg}` | Inhalt eines aktiven Bausteins über Kürzel oder Beschreibung |
| `{#insertclipboard}` | Aktueller Text aus der Windows-Zwischenablage. In der Vorschau steht ein Platzhalter. |
| `{#cursor}`, `{#TAB 2}`, `{#ENTER}`, `{#sleep 500}` | Schreibmarke positionieren, Tabulatoren, Eingabetaste oder Pause in Millisekunden |
| `{#formmemo -text Nachricht}` | Mehrzeilige Eingabe |
| `{#formradiogroup -text Versand -items Post\|E-Mail}` | Eine Versandart wählen |
| `{#formcheckbox -text Rückruf -items Ja\|Nein -def Nein}` | Antwort je nach Häkchen |

Du kannst Bausteine in Unterordnern organisieren, einzelnen Bausteinen Tastenkürzel geben und
Ordner per Rechtsklick deaktivieren. Die Autokorrektur für Satzanfänge und doppelte Großbuchstaben ist optional.

## Daten und Datenschutz

- Die Bibliothek liegt **unverschlüsselt** im Windows-Profil unter `%APPDATA%\KeyCraft`.
  **Exportieren** sichert die Bibliothek als JSON inklusive Kürzeln und Makros. **Importieren** fügt sie in
  einem deaktivierten Ordner hinzu. Prüfe den Inhalt und wähle per Rechtsklick **Aktivieren**.
  Der Import ist auf 62 Ordnerebenen begrenzt, damit der zusätzliche Importordner Platz hat.
  Eigene Sicherungen bitte außerhalb des Profilordners aufbewahren.
- Die Kürzelerkennung verarbeitet Tastatureingaben in anderen Programmen. Vor der Eingabe von
  Passwörtern oder anderen vertraulichen Daten **Anhalten** wählen. Nicht jedes Passwortfeld ist erkennbar.
- Der eigene Zwischenablage-Verlauf ist bei jedem Start aus. Die freiwillige Statistik ist standardmäßig aus.
  Unter **Einstellungen → Allgemein → Nur tippen** kannst du auch lange Texte ohne automatisches Einfügen über die Zwischenablage ausgeben.
- **Beim Update von 1.0** kannst du unter **Zwischenablage** alte Verlaufsdateien gezielt löschen.
  Die neue Version liest sie nicht ein.

Ob eine konkrete Nutzung die DSGVO erfüllt, hängt vom Einsatz ab.
Die [Datenschutzhinweise](DATENSCHUTZ.md) erklären die Datenflüsse, Löschmöglichkeiten und Grenzen.

## Umfang

KeyCraft ist eine eigenständige Windows-Anwendung für lokale Klartextbausteine.
Sie unterstützt das eigene JSON-Format. Teamserver, Cloud-Synchronisierung, externe Programmstarts per Makro,
komplexe Formularsteuerelemente und proprietäre Dateiformate gehören nicht zu dieser Ausgabe.

## Aus dem Quellcode bauen

Installiere [Rust](https://rustup.rs) für `stable-x86_64-pc-windows-msvc` und die
[Visual Studio Build Tools](https://visualstudio.microsoft.com/de/visual-cpp-build-tools/) mit
**Desktopentwicklung mit C++** und Windows SDK. Öffne PowerShell im Projektordner.

```powershell
cargo test --locked
cargo build --release --locked
.\make-dist.ps1
```

Das Skript erzeugt in `dist` die Setup-Datei, ein portables ZIP, das Quellpaket und die SHA-256-Prüfsummen.
Es ersetzt beim Erstellen der EXE lokale Profil- und Projektpfade durch neutrale Angaben.
Falls nur signierte PowerShell-Skripte zugelassen sind, nutze für die Pakete den mitgelieferten GitHub-Workflow.

| Startoption | Zweck |
| --- | --- |
| `--minimized` | Im Infobereich starten |
| `--install` | Installationsassistent öffnen |
| `--uninstall` | Deinstallation starten |
| `--screenshot bild.png` | Beispieldaten zeichnen, PNG speichern und beenden. Ohne globale Tastenüberwachung und ohne Laden des Benutzerprofils. |

Die automatisierten Tests prüfen unter anderem Kürzelregeln, Makros, Formulare und die Einstellungen für den Verlauf.
Sie ersetzen keinen Test mit den jeweiligen Windows-Zielprogrammen.

## Lizenz

[MIT](LICENSE) für KeyCraft. Entwickelt mit [eframe/egui](https://github.com/emilk/egui)
und [windows-rs](https://github.com/microsoft/windows-rs). Für die verwendeten Bibliotheken gelten ihre jeweiligen Lizenzen.
