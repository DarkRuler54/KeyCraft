# KeyCraft

[Deutsch](README.md) · **English** · [Downloads](https://github.com/DarkRuler54/KeyCraft/releases) · [Getting started](#getting-started) · [Privacy](#data-and-privacy) · [Changelog (German)](CHANGELOG.md)

**A free text expander for Windows 10 and 11 (64-bit) with a German interface.**

Type `mfg` and press **Space** to insert an email sign-off. Type `#termin` and press **Space** to fill in a name, date, and time for an appointment confirmation. You can reuse the same template for different recipients without editing it each time.

KeyCraft runs locally. All features are free for personal and commercial use. There are no purchase prompts, account requirements, or time limits.

![KeyCraft showing folders, sample snippets, and the editor for an email sign-off](docs/keycraft.png)

## Installation

Choose a Windows download from [Releases](https://github.com/DarkRuler54/KeyCraft/releases).

| Download | How to use it |
| --- | --- |
| `KeyCraft-<version>-Setup.exe` | Run the installer as an administrator to install KeyCraft for all users. You can choose whether to start it with Windows. |
| `KeyCraft-<version>-Windows-x64.zip` | Extract the ZIP and run `KeyCraft.exe`. The portable version requires no installation and still stores your data in your Windows user profile. |

The files are unsigned. Check the download source and verify the SHA-256 checksum before running them. You need a working OpenGL graphics driver. The prebuilt versions require no development tools.

### Updating to 1.1.1

Export your library first. Run the new installer to update the application in place.
Existing libraries keep their contents. New samples are only created for new libraries.
Check the startup option for all users in the installer. If it is disabled, you can
manage startup for your own account in KeyCraft.

If a form stays in the background, select KeyCraft on the taskbar before filling it in.
Continuing to type in the destination cancels the request. Macro insertion uses the
caret or the selected text. Missing or disabled references stop expansion. A template
can use up to 8 reference levels, 256 references, 256 fields and 4096 explicit key
presses or pauses. The template, combined referenced text and output are each
limited to 4 MiB of UTF-8. Imported libraries can be up to 62 folders deep.

## Getting started

The buttons and menus are in German. This guide uses the labels you will see on screen.

1. **Try a sample.** Start KeyCraft, then open Notepad. Type `mfg` and press **Space**. A new library includes a German sign-off beginning with “Mit freundlichen Grüßen”. KeyCraft leaves abbreviations alone inside its own editor.
2. **Create a snippet.** Click **Textbaustein** or press **Ctrl+N** in KeyCraft. Enter a description, the text to insert, and a short abbreviation. KeyCraft saves your changes automatically.
3. **Choose when it expands.** Under **Ausführen**, choose immediate expansion, expansion after a delimiter such as a space, or expansion after confirmation. Use **Davor** to prevent a match in the middle of a word.
4. **Pause or quit.** Click **Anhalten** to pause expansion. By default, closing the window leaves KeyCraft running in the system tray. To quit, right-click its icon next to the clock and select **Beenden**.

| Shortcut | Action |
| --- | --- |
| **Alt+Space** | Choose a snippet to insert into the current application. |
| **Ctrl+Alt+C** | Turn selected text into a snippet after confirmation. |
| **F3** | Search KeyCraft by description, abbreviation, or snippet text. |
| **Ctrl+Alt+G** | Insert the sample email sign-off. |

If another application uses a shortcut, change it under **Einstellungen → Tastenkürzel** (Settings → Keyboard shortcuts) or edit the shortcut on the snippet itself. Text insertion can fail in protected windows, applications running with higher privileges, or custom input fields.

## Templates and forms

Choose **Makro einfügen** (Insert macro) in the editor to add a field or command. Try this template for a personalized reply.

```text
{#formcombobox -text Greeting -items Hello|Hi} {#input -text Name -def Alex},

Thank you for your message dated {#date}.
{#cursor}

Best regards
```

When you trigger the snippet, KeyCraft shows all fields in one form. Click **Einfügen** (Insert) to use your answers or press **Esc** to cancel. Your answers leave the saved template unchanged. The preview shows the default values.

| Example | What it does |
| --- | --- |
| `{#date}`, `{#time}`, `{#datetime -w}` | Insert the date, time, or ISO week number. |
| `{#datetime -f dddd, d. mmmm yyyy}` | Write out the date in German. |
| `{#insert mfg}` | Insert another active snippet by abbreviation or description. |
| `{#insertclipboard}` | Insert text from the Windows clipboard. The preview shows a placeholder. |
| `{#cursor}`, `{#TAB 2}`, `{#ENTER}`, `{#sleep 500}` | Position the cursor, press Tab twice, press Enter, or wait 500 milliseconds. |
| `{#formmemo -text Message}` | Ask for a multiline message. |
| `{#formradiogroup -text Delivery -items Mail\|Email}` | Let the user choose a delivery method. |
| `{#formcheckbox -text Callback -items Yes\|No -def No}` | Insert “Yes” if checked or “No” if unchecked. |

You can organize snippets in subfolders, assign keyboard shortcuts to individual snippets, and right-click a folder to disable it. Optional autocorrect settings can capitalize the first letter of a sentence and fix two initial capital letters.

## Data and privacy

**Pause KeyCraft before typing passwords or other sensitive information.** KeyCraft processes keystrokes in other applications to recognize abbreviations. It cannot identify every password field. Click **Anhalten** to pause it.

- **Local storage.** KeyCraft stores your library **unencrypted** in `%APPDATA%\KeyCraft` under your Windows profile.
- **Backup and import.** Use **Exportieren** to save the library, including abbreviations and macros, as JSON. **Importieren** puts imported snippets in a disabled folder. Review the contents, then right-click the folder and select **Aktivieren** (Enable).
- **Clipboard and statistics.** KeyCraft disables its clipboard history at every launch. Usage statistics are off by default. To type even long snippets without automatically pasting them through the clipboard, select **Einstellungen → Allgemein → Nur tippen (auch bei langen Texten)**.
- **Upgrading from 1.0.** You can delete old clipboard history files under **Zwischenablage** (Clipboard). KeyCraft 1.1 does not load them.

GDPR compliance depends on how you use the software. The [privacy guide (German)](DATENSCHUTZ.md) explains what KeyCraft processes, how to delete data, and the limits of its safeguards.

## Supported features and formats

KeyCraft is a standalone Windows application for local plain-text snippets. It uses its own JSON format. This version does not support team servers, cloud synchronization, launching external programs through macros, advanced form controls, or proprietary file formats.

## Building from source

Install [Rust](https://rustup.rs) with the `stable-x86_64-pc-windows-msvc` toolchain and [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload and a Windows SDK. Open PowerShell in the project root and run the following commands.

```powershell
cargo test --locked
cargo build --release --locked
.\make-dist.ps1
```

The packaging script writes the installer, portable ZIP, source archive, and SHA-256 checksums to `dist`. When building the executable, it replaces local profile and project paths with generic paths. If your system only allows signed PowerShell scripts, you can build the packages using the included [GitHub Actions workflow](.github/workflows/build.yml).

| Command-line option | Purpose |
| --- | --- |
| `--minimized` | Start in the system tray. |
| `--install` | Open the installation wizard. |
| `--uninstall` | Start the uninstaller. |
| `--screenshot image.png` | Render sample data, save a PNG, and exit without monitoring global keystrokes or loading the user's profile. |

The automated tests cover abbreviation rules, macros, forms, and clipboard history settings. Test expansion in the Windows applications you plan to use as well.

## License

KeyCraft is available under the [MIT License](LICENSE). It uses [eframe/egui](https://github.com/emilk/egui) and [windows-rs](https://github.com/microsoft/windows-rs). Each dependency retains its own license.
