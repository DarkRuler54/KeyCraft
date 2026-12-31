# Changelog

## 1.1.1

- When pasting long snippets, KeyCraft now rechecks the Windows clipboard after
  closing it. Newly copied content takes precedence. A change of focus or further
  typing cancels pending insertions. KeyCraft also skips Windows Forms text fields
  marked as password fields.
- Fixed the Insert key as a confirmation trigger, word boundary detection after
  expansion, and letter matching for characters with umlauts. Tab and Enter macros
  send keystrokes even in long snippets. Pressing Esc interrupts macro delays.
- Forms now select default values when you tab between fields. KeyCraft reports
  invalid references, invalid repeat counts, and size limit violations before
  inserting any text.
- The editor now inserts macros at the caret. Search, duplication, undo, shortcut
  assignment, and deletion prompts now apply to the correct entry. Actions in the
  clipboard view no longer affect a hidden selection in the snippet library.
- Import and export now validate folder assignments, IDs, nesting depth, and file
  paths. KeyCraft can open existing profiles with up to 64 folder levels. A failed
  export leaves an existing backup intact.
- The installer now respects existing startup settings and replaces the executable
  only after the new copy is complete. Optional profile cleanup preserves personal
  files and subfolders.
- The source archive now includes both READMEs. The checksum file now lists the
  source archive alongside the installer and portable ZIP.

## 1.1.0

- Templates can now prompt you to fill in text fields, drop-down lists, radio
  buttons, and checkboxes before inserting a snippet.
- Clipboard history is opt-in for each session and stays in memory. You can delete
  history files left over from version 1.0 after confirming the deletion.
- Usage statistics and automatic startup are off by default for new installations.
- Pausing KeyCraft suspends abbreviation detection, global keyboard shortcuts,
  and clipboard history collection. Snippet previews show a placeholder for
  clipboard contents.
- The **Type only** option prevents KeyCraft from automatically using the clipboard
  for long snippets. Restoring the previous clipboard contents now takes newly
  copied text into account.
- Imported folders are disabled by default. Saving selected text as a snippet
  requires confirmation.
- Added a GitHub guide and privacy information in German.

## 1.0.0

- The initial release included a snippet library with folders, automatic text
  expansion with configurable rules for preceding and following characters,
  keyboard shortcuts, a pop-up menu (Alt+Space), macros, clipboard history,
  usage statistics, autocorrect, import and export, a system tray icon, and
  automatic startup.
- The installer supports all users and requires administrator privileges. The
  default installation folder is `C:\Program Files\KeyCraft`. You can uninstall
  KeyCraft from **Apps** in Windows Settings. A portable ZIP is also available.
- The C runtime is linked statically, so no additional runtime libraries are required.
