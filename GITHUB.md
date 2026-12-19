# KeyCraft auf GitHub stellen

Du brauchst ein GitHub-Konto, [GitHub Desktop](https://desktop.github.com/download/) und
das Paket `KeyCraft-<Version>-source.zip` aus dem Ordner `dist`. Du kannst alles per Mausklick erledigen.

## Das Repository anlegen

1. **Anmelden.** Melde dich in GitHub Desktop an und prüfe unter **File → Options → Git** den Namen und
   die E-Mail-Adresse. Wenn du deine Adresse privat halten möchtest, wähle vor dem Anlegen
   die [GitHub-Adresse mit `noreply`](https://docs.github.com/de/desktop/configuring-and-customizing-github-desktop/configuring-git-for-github-desktop).
2. **Neuen Ordner anlegen.** Wähle **File → New repository** und gib `KeyCraft` ein.
   Wähle einen Speicherort außerhalb des bisherigen Arbeitsordners. Lass das Häkchen für
   die README frei und setze **Git ignore** und **License** auf **None**. Die Dateien
   samt [MIT-Lizenz](LICENSE) liegen schon im Paket. Klicke auf **Create repository**.
3. **Quellcode einfügen.** Entpacke die ZIP im Explorer mit **Alle extrahieren**.
   Kopiere den **Inhalt** in den neu angelegten Ordner `KeyCraft`. Direkt darin müssen
   `README.md`, `Cargo.toml`, `Cargo.lock`, `src`, `docs`, `.cargo`, `.github` und `.gitignore` liegen.
4. **Prüfen und speichern.** Sieh die Dateiliste unter [**Changes**](https://docs.github.com/de/desktop/making-changes-in-a-branch/committing-and-reviewing-changes-to-your-project-in-github-desktop)
   durch. Halte persönliche Textbausteine, Exporte, Zugangsdaten, fremde Installationsdateien
   sowie `target`, `dist` und `shots` aus dem Repository heraus. Gib unter **Summary**
   „KeyCraft hinzufügen“ ein und klicke auf **Commit to main**. Damit ist der Stand lokal gespeichert.
5. **Hochladen.** Klicke auf [**Publish repository**](https://docs.github.com/de/desktop/overview/creating-your-first-repository-using-github-desktop)
   und prüfe dein Konto. Lass **Keep this code private** aktiv, bis du den Quellcode bewusst
   öffentlich teilen möchtest. Bestätige mit **Publish repository** und prüfe über
   **Repository → View on GitHub**, ob die Startseite die README zeigt.

## Optional die Windows-Downloads anbieten

Öffne auf GitHub [**Releases → Draft a new release**](https://docs.github.com/de/repositories/releasing-projects-on-github/managing-releases-in-a-repository).
Erstelle unter **Choose a tag** eine Versionsmarke für `main`. Nimm für diese manuelle
Veröffentlichung die Versionsnummer aus dem Dateinamen ohne vorangestelltes `v`.
Ein `v` würde bei aktivierten GitHub Actions die [automatische Veröffentlichung](.github/workflows/build.yml) auslösen.

Gib Titel und Kurzbeschreibung ein. Ziehe aus `dist` die Dateien `KeyCraft-<Version>-Setup.exe`,
`KeyCraft-<Version>-Windows-x64.zip` und `KeyCraft-<Version>-SHA256.txt` derselben Version in das Feld für Anhänge. Prüfe die Dateinamen
und klicke auf **Publish release**. Bei einem privaten Repository bleiben auch die Downloads privat.
