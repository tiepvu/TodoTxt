//! Desktop-App (SPEC 12): dünne Hülle um `todo_core::session::Session`.
//!
//! Jede Änderung läuft als Befehl über `Session::run` – auch Tastenkürzel im
//! Frontend (SPEC 11). Die App beobachtet todo.txt und config.toml und meldet
//! Änderungen per Event `todo-changed` bzw. `config-changed`.

#[cfg(target_os = "macos")]
mod cli_link;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::NaiveDate;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State as TauriState};
use todo_core::app::State;
use todo_core::commands::TagKind;
use todo_core::config::{self, AppConfig, Config, ConfigValue, FileSource, StartView};
use todo_core::due;
use todo_core::session::{Answers, HelpEntry, LinePreview, Reply, Session};
use todo_core::store::Store;
use todo_core::view::{Agenda, Listing};

type Res<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    source: Option<FileSource>,
    start_view: StartView,
    app: AppConfig,
}

#[derive(Default)]
struct AppState {
    inner: Mutex<Inner>,
    /// Eigener Mutex: Der Rückruf der Überwachung sperrt `inner`. Würde sie unter dieser
    /// Sperre ersetzt, könnten beide aufeinander warten.
    watch: Mutex<Option<Watch>>,
}

/// Laufende Überwachung und wofür sie eingerichtet wurde.
struct Watch {
    _watcher: RecommendedWatcher,
    todo: Option<PathBuf>,
    /// Beobachtetes Verzeichnis für config.toml: das eigene oder, solange es fehlt,
    /// das nächste vorhandene darüber
    config_base: Option<PathBuf>,
}

/// Was das Frontend beim Start und nach Änderungen der Konfiguration braucht.
#[derive(Serialize)]
struct Info {
    /// Keine todo.txt gefunden → Einrichtungsdialog (SPEC 12.8)
    needs_setup: bool,
    file: Option<String>,
    file_exists: bool,
    source: Option<FileSource>,
    config_path: Option<String>,
    start_view: StartView,
    app: AppConfig,
    today: NaiveDate,
    active_project: Option<String>,
    version: &'static str,
    warnings: Vec<String>,
}

struct ConfigFile {
    cfg: Config,
    app: AppConfig,
    warnings: Vec<String>,
    /// `false` bei ungültigem TOML oder relativem `file`
    usable: bool,
}

fn read_config() -> ConfigFile {
    let text = config::config_path().and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
    let (app, mut warnings) = config::parse_app(&text);
    let usable = config::is_usable(&text);
    let cfg = match config::parse(&text) {
        Ok((cfg, w)) => {
            warnings.extend(w);
            cfg
        }
        Err(e) => {
            warnings.push(e);
            Config::default()
        }
    };
    ConfigFile { cfg, app, warnings, usable }
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Öffnet die Datei nach der Dateisuche der App; `None` = erster Start.
/// Ändert nichts am laufenden Zustand, damit ein Fehler die bisherige Datei offen lässt.
fn open_session(cfg: &Config) -> Res<Option<(Session, FileSource)>> {
    let Some((path, source)) = config::app_todo_file(cfg) else { return Ok(None) };
    let store = Store::new(path.clone());
    if !store.target().parent().is_some_and(Path::is_dir) {
        return Err(format!("Verzeichnis für {} existiert nicht", path.display()));
    }
    Ok(Some((Session::new(State::open(store, cfg.clone()).map_err(err)?), source)))
}

impl Inner {
    /// Neue Datei übernehmen: Undo-Stapel und /use gehören zur alten (SPEC 12.8).
    fn install(&mut self, opened: Option<(Session, FileSource)>) {
        (self.session, self.source) = match opened {
            Some((session, source)) => (Some(session), Some(source)),
            None => (None, None),
        };
    }

    /// Konfiguration nach einer Änderung übernehmen, bei neuem `file` auch die Datei.
    fn apply(&mut self, file: ConfigFile) -> Info {
        let ConfigFile { cfg, app, mut warnings, usable } = file;
        if !usable {
            // z. B. mitten im Bearbeiten gespeichert: nicht auf Standardwerte zurückfallen
            for w in &mut warnings {
                *w = w.replace(", es gelten die Standardwerte", ""); // gilt nur beim Start
            }
            warnings.push("config.toml ist fehlerhaft – die bisherigen Einstellungen gelten weiter".into());
            return info(self, warnings);
        }
        self.start_view = cfg.start_view;
        self.app = app;
        let found = config::app_todo_file(&cfg);
        let target = found.as_ref().map(|(p, _)| Store::new(p.clone()).target());
        let current = self.session.as_ref().map(|s| s.state.store.target());
        if target == current {
            self.source = found.map(|(_, source)| source);
        } else {
            match open_session(&cfg) {
                Ok(opened) => self.install(opened),
                Err(e) => warnings.push(match &current {
                    Some(old) => format!("{e} – weiter mit {}", old.display()),
                    None => e,
                }),
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.state.config = cfg;
        }
        info(self, warnings)
    }
}

fn info(inner: &Inner, warnings: Vec<String>) -> Info {
    let s = inner.session.as_ref();
    Info {
        needs_setup: s.is_none(),
        file: s.map(|s| s.state.store.target().display().to_string()),
        file_exists: s.is_some_and(|s| s.state.file_exists()),
        source: inner.source,
        config_path: config::config_path().map(|p| p.display().to_string()),
        start_view: inner.start_view,
        app: inner.app,
        today: s.map_or_else(today, |s| s.state.today()),
        active_project: s.and_then(|s| s.state.active_project.clone()),
        version: env!("CARGO_PKG_VERSION"),
        warnings,
    }
}

/// Nächstes vorhandenes Verzeichnis über `path`.
fn nearest_dir(path: &Path) -> Option<PathBuf> {
    path.ancestors().skip(1).find(|d| d.is_dir()).map(Path::to_path_buf)
}

/// Schreibweisen, unter denen Ereignisse zu `path` ankommen können: Das System meldet
/// aufgelöste Verzeichnisse, auch wenn z. B. `~/.config` ein Symlink ist.
fn event_paths(path: Option<&Path>) -> Vec<PathBuf> {
    let Some(path) = path else { return vec![] };
    let mut out = vec![path.to_path_buf()];
    if let (Some(dir), Some(name)) = (path.parent().and_then(|d| d.canonicalize().ok()), path.file_name()) {
        out.push(dir.join(name));
    }
    out
}

/// Richtet die Überwachung von todo.txt und config.toml ein, falls sich seit dem letzten
/// Mal die Datei geändert hat oder das Verzeichnis der Konfiguration neu entstanden ist.
/// Nur ohne Sperre auf `inner` aufrufen.
fn ensure_watch(handle: &AppHandle, state: &AppState) {
    let todo = state.inner.lock().ok().and_then(|i| i.session.as_ref().map(|s| s.state.store.target()));
    let config_path = config::config_path();
    let config_base = config_path.as_deref().and_then(nearest_dir);
    let Ok(mut slot) = state.watch.lock() else { return };
    if slot.as_ref().is_some_and(|w| w.todo == todo && w.config_base == config_base) {
        return;
    }
    *slot = watch(handle, todo, config_path, config_base);
}

fn watch(
    handle: &AppHandle,
    todo: Option<PathBuf>,
    config_path: Option<PathBuf>,
    config_base: Option<PathBuf>,
) -> Option<Watch> {
    let todo_paths = event_paths(todo.as_deref());
    let config_paths = event_paths(config_path.as_deref());
    let base = config_base.clone();
    let handle = handle.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        let touches = |paths: &[PathBuf]| event.paths.iter().any(|e| paths.contains(e));
        // Verzeichnis der Konfiguration neu angelegt: `reload_config` hängt die Überwachung um
        let moved = config_path.as_deref().and_then(nearest_dir) != base;
        if touches(&config_paths) || moved {
            let _ = handle.emit("config-changed", ());
        }
        if touches(&todo_paths) {
            let state = handle.state::<AppState>();
            let changed = match state.inner.lock() {
                Ok(mut inner) => inner.session.as_mut().is_some_and(|s| s.refresh().unwrap_or(true)),
                Err(_) => false,
            };
            if changed {
                let _ = handle.emit("todo-changed", ());
            }
        }
    })
    .ok()?;
    let todo_dir = todo.as_deref().and_then(Path::parent).filter(|d| d.is_dir());
    for dir in [todo_dir, config_base.as_deref()].into_iter().flatten() {
        let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
    }
    Some(Watch { _watcher: watcher, todo, config_base })
}

fn with_session<T>(state: &TauriState<AppState>, f: impl FnOnce(&mut Session) -> Res<T>) -> Res<T> {
    let mut inner = state.inner.lock().map_err(err)?;
    match inner.session.as_mut() {
        Some(s) => f(s),
        None => Err("Noch keine todo.txt gewählt".into()),
    }
}

// ---------- Befehle ----------

#[tauri::command]
fn init(handle: AppHandle, state: TauriState<AppState>) -> Res<Info> {
    let ConfigFile { cfg, app, warnings, .. } = read_config();
    let result = (|| {
        let mut inner = state.inner.lock().map_err(err)?;
        inner.start_view = cfg.start_view;
        inner.app = app;
        let opened = open_session(&cfg)?;
        inner.install(opened);
        Ok(info(&inner, warnings))
    })();
    // Auch nach einem Fehler: Eine Korrektur in config.toml soll ohne Neustart greifen
    ensure_watch(&handle, &state);
    result
}

/// Erster Start: Pfad prüfen, als `file` speichern, öffnen (SPEC 12.8).
#[tauri::command]
fn setup_file(handle: AppHandle, state: TauriState<AppState>, path: String) -> Res<Info> {
    let p = config::expand_tilde(path.trim());
    if !p.is_absolute() {
        return Err("Pfad muss absolut sein oder mit ~ beginnen".into());
    }
    if !p.parent().is_some_and(Path::is_dir) {
        return Err(format!("Verzeichnis {} existiert nicht", p.parent().unwrap_or(&p).display()));
    }
    open_session(&Config { file: Some(p), ..Config::default() })?;
    let cfg_path = config::config_path().ok_or("Kein Ort für config.toml gefunden")?;
    config::set_entry(&cfg_path, "file", ConfigValue::Str(path.trim().to_string())).map_err(err)?;
    reload(&handle, &state)
}

/// Konfiguration lesen, übernehmen und die Überwachung anpassen.
fn reload(handle: &AppHandle, state: &AppState) -> Res<Info> {
    let info = state.inner.lock().map_err(err)?.apply(read_config());
    ensure_watch(handle, state);
    Ok(info)
}

/// Pfad-Vervollständigung für den Einrichtungsdialog.
#[tauri::command]
fn complete_path(prefix: String) -> Vec<String> {
    let expanded = config::expand_tilde(&prefix);
    let (dir, start) = if prefix.ends_with('/') || prefix.ends_with('\\') {
        (expanded.clone(), String::new())
    } else {
        let start = expanded.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        (expanded.parent().map(Path::to_path_buf).unwrap_or_default(), start)
    };
    let Ok(entries) = fs::read_dir(&dir) else { return vec![] };
    let base = &prefix[..prefix.len() - start.len()];
    let mut out: Vec<String> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') || !name.starts_with(&start) {
                return None;
            }
            let slash = if e.path().is_dir() { "/" } else { "" };
            Some(format!("{base}{name}{slash}"))
        })
        .collect();
    out.sort();
    out.truncate(20);
    out
}

#[tauri::command]
fn run(state: TauriState<AppState>, line: String, answers: Option<Answers>) -> Res<Reply> {
    with_session(&state, |s| s.run(&line, &answers.unwrap_or_default()).map_err(err))
}

#[tauri::command]
fn agenda(state: TauriState<AppState>, filter: String) -> Res<Agenda> {
    with_session(&state, |s| s.agenda(&filter).map_err(err))
}

#[tauri::command]
fn list(state: TauriState<AppState>, filter: String) -> Res<Listing> {
    with_session(&state, |s| s.list(&filter).map_err(err))
}

#[tauri::command]
fn tags(state: TauriState<AppState>, kind: TagKind) -> Res<Vec<(String, usize)>> {
    with_session(&state, |s| Ok(s.tags(kind)))
}

#[tauri::command]
fn month(state: TauriState<AppState>, year: i32, month: u32) -> Res<Vec<(NaiveDate, usize)>> {
    with_session(&state, |s| Ok(s.month(year, month)))
}

#[tauri::command]
fn preview(state: TauriState<AppState>, raw: String) -> Res<LinePreview> {
    with_session(&state, |s| Ok(s.preview(&raw)))
}

#[tauri::command]
fn preview_add(state: TauriState<AppState>, text: String) -> Res<LinePreview> {
    with_session(&state, |s| Ok(s.preview_add(&text)))
}

#[tauri::command]
fn help(state: TauriState<AppState>) -> Res<Vec<HelpEntry>> {
    with_session(&state, |s| Ok(s.help()))
}

/// Rohzeile einer Aufgabe (für `t` und `m`: Fälligkeit setzen).
#[tauri::command]
fn line(state: TauriState<AppState>, num: usize) -> Res<String> {
    with_session(&state, |s| s.state.doc.line(num).map(|l| l.text.clone()).ok_or_else(|| format!("Nr. {num} gibt es nicht")))
}

/// Aufgelöstes Datum zu einem relativen `due:`-Wert, z. B. `fr` → 2026-12-18.
#[tauri::command]
fn resolve_due(value: String) -> Option<NaiveDate> {
    due::resolve(&value, today())
}

#[derive(Serialize)]
struct SessionInfo {
    today: NaiveDate,
    active_project: Option<String>,
    file: String,
}

#[tauri::command]
fn session_info(state: TauriState<AppState>) -> Res<SessionInfo> {
    with_session(&state, |s| {
        Ok(SessionInfo {
            today: s.state.today(),
            active_project: s.state.active_project.clone(),
            file: s.state.store.target().display().to_string(),
        })
    })
}

// ---------- Einstellungen (SPEC 12.8) ----------

#[derive(Serialize)]
struct SettingRow {
    key: &'static str,
    /// Wert in der Datei bzw. Standard, als JSON
    value: serde_json::Value,
    /// „aus config.toml“, „aus TODO_FILE“, „Standard“
    source: &'static str,
}

#[tauri::command]
fn settings(state: TauriState<AppState>) -> Res<Vec<SettingRow>> {
    let ConfigFile { mut cfg, mut app, usable, .. } = read_config();
    if !usable {
        // Zeigen, was wirklich gilt (siehe `Inner::apply`)
        let inner = state.inner.lock().map_err(err)?;
        app = inner.app;
        if let Some(s) = &inner.session {
            cfg = s.state.config.clone();
        }
    }
    let path = config::config_path();
    let env_file = std::env::var("TODO_FILE").ok().filter(|s| !s.is_empty());
    let row = |key: &'static str, current: serde_json::Value| {
        let source = if key == "file" && env_file.is_some() {
            "aus TODO_FILE"
        } else if !usable {
            "config.toml fehlerhaft"
        } else if path.as_deref().is_some_and(|p| config::has_entry(p, key)) {
            "aus config.toml"
        } else {
            "Standard"
        };
        SettingRow { key, value: current, source }
    };
    let sort: Vec<&str> = cfg
        .default_sort
        .iter()
        .map(|k| match k {
            config::SortKey::Priority => "priority",
            config::SortKey::Due => "due",
            config::SortKey::Created => "created",
        })
        .collect();
    let file = env_file.clone().or_else(|| cfg.file.as_ref().map(|p| p.display().to_string())).or_else(|| {
        dirs::home_dir().map(|h| h.join("todo.txt").display().to_string())
    });
    #[allow(unused_mut)]
    let mut rows = vec![
        row("file", serde_json::json!(file)),
        row("start_view", serde_json::to_value(cfg.start_view).map_err(err)?),
        row("agenda_days", serde_json::json!(cfg.agenda_days)),
        row("date_on_add", serde_json::json!(cfg.date_on_add)),
        row("default_sort", serde_json::json!(sort)),
        row("color", serde_json::json!(cfg.color)),
        row("app.theme", serde_json::to_value(app.theme).map_err(err)?),
        row("app.font_size", serde_json::json!(app.font_size)),
    ];
    #[cfg(target_os = "macos")]
    if let Some(cli) = cli_link::bundled_cli() {
        let link = cli_link::status(Path::new(cli_link::LINK), &cli);
        rows.push(SettingRow {
            key: "cli",
            value: serde_json::json!(link == cli_link::Link::Ours),
            source: match link {
                cli_link::Link::Ours => "eingerichtet",
                cli_link::Link::Missing => "nicht eingerichtet",
                cli_link::Link::Moved => "zeigt auf alten Ort",
                cli_link::Link::Foreign => "anderes Programm",
            },
        });
    }
    Ok(rows)
}

/// Befehl `todo` im Terminal einrichten oder entfernen (nur macOS). Liefert einen Hinweis,
/// falls eine zweite CLI installiert ist. Eigener Thread, weil macOS nach dem Kennwort fragen kann.
#[tauri::command(async)]
fn set_cli(on: bool) -> Res<Option<String>> {
    #[cfg(target_os = "macos")]
    {
        let cli = cli_link::bundled_cli().ok_or("Die App läuft nicht aus einem Paket mit CLI")?;
        cli_link::set(Path::new(cli_link::LINK), &cli, on)?;
        let other = dirs::home_dir().and_then(|h| cli_link::other_install(&h));
        Ok(other.filter(|_| on).map(|p| p.display().to_string()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = on;
        Err("Nur unter macOS nötig".into())
    }
}

fn to_config_value(v: serde_json::Value) -> Res<ConfigValue> {
    Ok(match v {
        serde_json::Value::String(s) => ConfigValue::Str(s),
        serde_json::Value::Bool(b) => ConfigValue::Bool(b),
        serde_json::Value::Number(n) => ConfigValue::Int(n.as_i64().ok_or("Ganze Zahl erwartet")?),
        serde_json::Value::Array(a) => {
            ConfigValue::List(a.into_iter().map(|x| x.as_str().map(String::from).ok_or("Text erwartet")).collect::<Result<_, _>>()?)
        }
        _ => return Err("Wert nicht unterstützt".into()),
    })
}

/// Setzt einen Eintrag (`None` = zurück auf Standard) und lädt bei `file` die neue Datei.
#[tauri::command]
fn set_setting(handle: AppHandle, state: TauriState<AppState>, key: String, value: Option<serde_json::Value>) -> Res<Info> {
    let path = config::config_path().ok_or("Kein Ort für config.toml gefunden")?;
    let value = value.map(to_config_value).transpose()?;
    if key == "file" {
        if std::env::var("TODO_FILE").is_ok_and(|s| !s.is_empty()) {
            return Err("Die Datei kommt aus TODO_FILE und lässt sich hier nicht ändern".into());
        }
        // Erst prüfen, ob sich die Datei öffnen lässt, dann speichern (SPEC 12.8)
        if let Some(ConfigValue::Str(s)) = &value {
            let file = config::expand_tilde(s);
            if file.is_absolute() {
                open_session(&Config { file: Some(file), ..Config::default() })?;
            }
        }
    }
    match value {
        Some(v) => config::set_entry(&path, &key, v).map_err(err)?,
        None => config::remove_entry(&path, &key).map_err(err)?,
    }
    reload(&handle, &state)
}

/// Konfiguration neu lesen, z. B. nach Bearbeiten im Editor.
#[tauri::command]
fn reload_config(handle: AppHandle, state: TauriState<AppState>) -> Res<Info> {
    reload(&handle, &state)
}

/// Legt config.toml bei Bedarf an und liefert den Pfad zum Öffnen im Editor.
#[tauri::command]
fn config_file() -> Res<String> {
    let path = config::config_path().ok_or("Kein Ort für config.toml gefunden")?;
    if !path.exists() {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        fs::write(&path, "# todo – Konfiguration (SPEC 9)\n").map_err(err)?;
    }
    Ok(path.display().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run_app() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            init,
            setup_file,
            complete_path,
            run,
            agenda,
            list,
            tags,
            month,
            preview,
            preview_add,
            help,
            line,
            resolve_due,
            session_info,
            settings,
            set_setting,
            set_cli,
            reload_config,
            config_file
        ])
        .run(tauri::generate_context!())
        .expect("todo konnte nicht gestartet werden");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(cfg: Config, usable: bool) -> ConfigFile {
        ConfigFile { cfg, app: AppConfig::default(), warnings: vec![], usable }
    }

    fn with_file(p: &Path) -> Config {
        Config { file: Some(p.to_path_buf()), ..Config::default() }
    }

    fn current(inner: &Inner) -> PathBuf {
        inner.session.as_ref().unwrap().state.store.target()
    }

    #[test]
    fn config_change_switches_file_only_if_it_opens() {
        if std::env::var("TODO_FILE").is_ok_and(|s| !s.is_empty()) {
            return; // hätte Vorrang vor `file`
        }
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let (one, two) = (root.join("eins.txt"), root.join("zwei.txt"));
        fs::write(&one, "Eins\n").unwrap();
        fs::write(&two, "Zwei\n").unwrap();
        let mut inner = Inner::default();
        inner.apply(file(with_file(&one), true));
        assert_eq!(current(&inner), one);

        // Gleiche Datei, andere Werte: Sitzung (Undo, /use) bleibt erhalten
        inner.session.as_mut().unwrap().state.active_project = Some("+x".into());
        inner.apply(file(Config { agenda_days: 7, ..with_file(&one) }, true));
        let state = &inner.session.as_ref().unwrap().state;
        assert_eq!((state.config.agenda_days, state.active_project.as_deref()), (7, Some("+x")));

        // Fehlerhafte config.toml oder unbekanntes Verzeichnis: alte Datei bleibt offen
        let i = inner.apply(file(Config::default(), false));
        assert_eq!((current(&inner), i.warnings.len()), (one.clone(), 1));
        let i = inner.apply(file(with_file(&root.join("fehlt").join("todo.txt")), true));
        assert_eq!((current(&inner), i.warnings.len()), (one, 1));

        inner.apply(file(with_file(&two), true));
        assert_eq!(current(&inner), two);
        assert_eq!(inner.session.as_ref().unwrap().state.active_project, None);
    }

    #[test]
    fn nearest_dir_skips_missing_levels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a").join("b").join("config.toml");
        assert_eq!(nearest_dir(&path).as_deref(), Some(dir.path()));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!(nearest_dir(&path).as_deref(), path.parent());
    }
}
