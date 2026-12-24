# todo – Desktop-App

Tauri 2 + Svelte. Die Logik liegt in `crates/todo-core`; Bedienung und Konzept siehe SPEC.md, Abschnitt 12.

```bash
npm install
npm run tauri dev      # Entwicklung
npm run bundle         # Paket aus App und CLI bauen (macOS .dmg/.app, Windows .exe)
```

Zum Ausprobieren mit eigener Testdatei, ohne die echte todo.txt und Konfiguration:

```bash
TODO_FILE=/tmp/test/todo.txt XDG_CONFIG_HOME=/tmp/test/cfg npm run tauri dev
```
