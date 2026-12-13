//! Desktop-App (SPEC 12): dünne Hülle um `todo_core::session::Session`.
//!
//! Jede Änderung läuft als Befehl über `Session::run` – auch Tastenkürzel im
//! Frontend (SPEC 11). Die App beobachtet todo.txt und config.toml und meldet
//! Änderungen per Event `todo-changed` bzw. `config-changed`.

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
    watcher: Option<RecommendedWatcher>,
}

struct AppState(Mutex<Inner>);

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

fn read_config() -> (Config, AppConfig, Vec<String>) {
    let Some(path) = config::config_path() else {
        return (Config::default(), AppConfig::default(), vec![]);
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return (Config::default(), AppConfig::default(), vec![]);
    };
    let (app, mut warnings) = config::parse_app(&text);
    match config::parse(&text) {
        Ok((cfg, w)) => {
            warnings.extend(w);
            (cfg, app, warnings)
        }
        Err(e) => {
            warnings.push(e);
            (Config::default(), app, warnings)
        }
    }
}

fn today() -> NaiveDate {
    chrono::Local::now().date_naive()
}

/// Öffnet die Datei nach der Dateisuche der App und startet die Überwachung.
fn open(handle: &AppHandle, inner: &mut Inner) -> Res<Info> {
    let (cfg, app, warnings) = read_config();
    let start_view = cfg.start_view;
    let found = config::app_todo_file(&cfg);
    let (session, source) = match found {
        Some((path, source)) => {
            let store = Store::new(path.clone());
            match store.target().parent() {
                Some(dir) if dir.is_dir() => {}
                _ => return Err(format!("Verzeichnis für {} existiert nicht", path.display())),
            }
            (Some(Session::new(State::open(store, cfg).map_err(err)?)), Some(source))
        }
        None => (None, None),
    };
    inner.session = session;
    inner.source = source;
    inner.watcher = watch(handle, inner.session.as_ref().map(|s| s.state.store.target()));
    Ok(info(inner, start_view, app, warnings))
}

fn info(inner: &Inner, start_view: StartView, app: AppConfig, warnings: Vec<String>) -> Info {
    let s = inner.session.as_ref();
    Info {
        needs_setup: s.is_none(),
        file: s.map(|s| s.state.store.target().display().to_string()),
        file_exists: s.is_some_and(|s| s.state.file_exists()),
        source: inner.source,
        config_path: config::config_path().map(|p| p.display().to_string()),
        start_view,
        app,
        today: s.map_or_else(today, |s| s.state.today()),
        active_project: s.and_then(|s| s.state.active_project.clone()),
        version: env!("CARGO_PKG_VERSION"),
        warnings,
    }
}

/// Beobachtet das Verzeichnis von todo.txt und das der Konfiguration.
fn watch(handle: &AppHandle, todo: Option<PathBuf>) -> Option<RecommendedWatcher> {
    let cfg_path = config::config_path();
    let todo_c = todo.clone();
    let cfg_c = cfg_path.clone();
    let handle = handle.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        let touches = |p: &Option<PathBuf>| p.as_ref().is_some_and(|p| event.paths.iter().any(|e| e == p));
        if touches(&cfg_c) {
            let _ = handle.emit("config-changed", ());
        }
        if touches(&todo_c) {
            let state = handle.state::<AppState>();
            let changed = match state.0.lock() {
                Ok(mut inner) => inner.session.as_mut().is_some_and(|s| s.refresh().unwrap_or(true)),
                Err(_) => false,
            };
            if changed {
                let _ = handle.emit("todo-changed", ());
            }
        }
    })
    .ok()?;
    for p in [todo.as_deref(), cfg_path.as_deref()].into_iter().flatten() {
        if let Some(dir) = p.parent().filter(|d| d.is_dir()) {
            let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
        }
    }
    Some(watcher)
}

fn with_session<T>(state: &TauriState<AppState>, f: impl FnOnce(&mut Session) -> Res<T>) -> Res<T> {
    let mut inner = state.0.lock().map_err(err)?;
    match inner.session.as_mut() {
        Some(s) => f(s),
        None => Err("Noch keine todo.txt gewählt".into()),
    }
}

// ---------- Befehle ----------

#[tauri::command]
fn init(handle: AppHandle, state: TauriState<AppState>) -> Res<Info> {
    let mut inner = state.0.lock().map_err(err)?;
    open(&handle, &mut inner)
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
    let cfg_path = config::config_path().ok_or("Kein Ort für config.toml gefunden")?;
    config::set_entry(&cfg_path, "file", ConfigValue::Str(path.trim().to_string())).map_err(err)?;
    let mut inner = state.0.lock().map_err(err)?;
    open(&handle, &mut inner)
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
fn settings() -> Res<Vec<SettingRow>> {
    let (cfg, app, _) = read_config();
    let path = config::config_path();
    let env_file = std::env::var("TODO_FILE").ok().filter(|s| !s.is_empty());
    let row = |key: &'static str, current: serde_json::Value| {
        let source = if key == "file" && env_file.is_some() {
            "aus TODO_FILE"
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
    Ok(vec![
        row("file", serde_json::json!(file)),
        row("start_view", serde_json::to_value(cfg.start_view).map_err(err)?),
        row("agenda_days", serde_json::json!(cfg.agenda_days)),
        row("date_on_add", serde_json::json!(cfg.date_on_add)),
        row("default_sort", serde_json::json!(sort)),
        row("color", serde_json::json!(cfg.color)),
        row("app.theme", serde_json::to_value(app.theme).map_err(err)?),
        row("app.font_size", serde_json::json!(app.font_size)),
    ])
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
    if key == "file" && std::env::var("TODO_FILE").is_ok_and(|s| !s.is_empty()) {
        return Err("Die Datei kommt aus TODO_FILE und lässt sich hier nicht ändern".into());
    }
    match value {
        Some(v) => config::set_entry(&path, &key, to_config_value(v)?).map_err(err)?,
        None => config::remove_entry(&path, &key).map_err(err)?,
    }
    let mut inner = state.0.lock().map_err(err)?;
    if key == "file" {
        // Neue Datei: Undo-Stapel und /use gehören zur alten (SPEC 12.8)
        return open(&handle, &mut inner);
    }
    let (cfg, app, warnings) = read_config();
    if let Some(s) = inner.session.as_mut() {
        let file = s.state.config.file.clone();
        s.state.config = Config { file, ..cfg.clone() };
    }
    Ok(info(&inner, cfg.start_view, app, warnings))
}

/// Konfiguration neu lesen, z. B. nach Bearbeiten im Editor.
#[tauri::command]
fn reload_config(state: TauriState<AppState>) -> Res<Info> {
    let mut inner = state.0.lock().map_err(err)?;
    let (cfg, app, warnings) = read_config();
    if let Some(s) = inner.session.as_mut() {
        let file = s.state.config.file.clone();
        s.state.config = Config { file, ..cfg.clone() };
    }
    Ok(info(&inner, cfg.start_view, app, warnings))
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
        .manage(AppState(Mutex::new(Inner::default())))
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
            reload_config,
            config_file
        ])
        .run(tauri::generate_context!())
        .expect("todo konnte nicht gestartet werden");
}
