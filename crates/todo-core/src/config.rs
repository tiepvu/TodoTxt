//! Konfiguration und Pfade (SPEC 9).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use toml_edit::{Array, DocumentMut, Item, Table, value};

use crate::store::write_atomic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Priority,
    Due,
    Created,
}

/// Was nach dem Start gezeigt wird (SPEC 5.1, 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum StartView {
    #[default]
    Agenda,
    Ls,
    None,
}

pub const AGENDA_DAYS_DEFAULT: u8 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub file: Option<PathBuf>,
    pub date_on_add: bool,
    pub color: bool,
    pub default_sort: Vec<SortKey>,
    pub start_view: StartView,
    /// Tage in `/agenda` ab heute, heute mitgezählt (1–14)
    pub agenda_days: u8,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            file: None,
            date_on_add: true,
            color: true,
            default_sort: vec![SortKey::Priority, SortKey::Due, SortKey::Created],
            start_view: StartView::Agenda,
            agenda_days: AGENDA_DAYS_DEFAULT,
        }
    }
}

/// `~` bzw. `~/…` zum Home-Verzeichnis erweitern.
pub fn expand_tilde(s: &str) -> PathBuf {
    let home = dirs::home_dir();
    match (s, home) {
        ("~", Some(h)) => h,
        (s, Some(h)) if s.starts_with("~/") || s.starts_with("~\\") => h.join(&s[2..]),
        (s, _) => PathBuf::from(s),
    }
}

#[cfg(not(windows))]
fn xdg(var: &str, fallback: &str) -> Option<PathBuf> {
    match env::var_os(var) {
        Some(v) if std::path::Path::new(&v).is_absolute() => Some(PathBuf::from(v)),
        _ => dirs::home_dir().map(|h| h.join(fallback)),
    }
}

/// Linux/macOS: `$XDG_CONFIG_HOME/todo/config.toml` bzw. `~/.config/…`;
/// Windows: `%APPDATA%\todo\config.toml`.
pub fn config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("APPDATA").map(|d| PathBuf::from(d).join("todo").join("config.toml"))
    }
    #[cfg(not(windows))]
    {
        xdg("XDG_CONFIG_HOME", ".config").map(|d| d.join("todo").join("config.toml"))
    }
}

/// Linux/macOS: `$XDG_STATE_HOME/todo/history` bzw. `~/.local/state/…`;
/// Windows: `%LOCALAPPDATA%\todo\history`.
pub fn history_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("todo").join("history"))
    }
    #[cfg(not(windows))]
    {
        xdg("XDG_STATE_HOME", ".local/state").map(|d| d.join("todo").join("history"))
    }
}

/// Liest die Konfiguration. `Err` nur bei Fehlern, die den Start verhindern
/// (relativer Pfad in `file`); alles andere sind Warnungen mit Standardwert.
pub fn parse(text: &str) -> Result<(Config, Vec<String>), String> {
    let mut cfg = Config::default();
    let mut warnings = Vec::new();
    let table: toml::Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!("ungültiges TOML, es gelten die Standardwerte: {}", e.to_string().trim()));
            return Ok((cfg, warnings));
        }
    };
    for (key, value) in &table {
        match key.as_str() {
            "file" => match value.as_str() {
                Some(s) => {
                    let p = expand_tilde(s);
                    if !p.is_absolute() {
                        return Err(format!(
                            "`file = \"{s}\"`: Pfad muss absolut sein oder mit ~ beginnen"
                        ));
                    }
                    cfg.file = Some(p);
                }
                None => warnings.push("`file` muss ein Text sein – wird ignoriert".into()),
            },
            "date_on_add" => match value.as_bool() {
                Some(b) => cfg.date_on_add = b,
                None => warnings.push("`date_on_add` muss true oder false sein – Standard true".into()),
            },
            "color" => match value.as_bool() {
                Some(b) => cfg.color = b,
                None => warnings.push("`color` muss true oder false sein – Standard true".into()),
            },
            "default_sort" => match parse_sort(value) {
                Some(keys) => cfg.default_sort = keys,
                None => warnings.push(
                    "`default_sort` erlaubt nur \"priority\", \"due\", \"created\" – Standard wird verwendet".into(),
                ),
            },
            "start_view" => match value.as_str() {
                Some("agenda") => cfg.start_view = StartView::Agenda,
                Some("ls") => cfg.start_view = StartView::Ls,
                Some("none") => cfg.start_view = StartView::None,
                _ => warnings
                    .push("`start_view` erlaubt nur \"agenda\", \"ls\", \"none\" – Standard \"agenda\"".into()),
            },
            "agenda_days" => match value.as_integer() {
                Some(n @ 1..=14) => cfg.agenda_days = n as u8,
                _ => warnings.push(format!(
                    "`agenda_days` muss eine Zahl von 1 bis 14 sein – Standard {AGENDA_DAYS_DEFAULT}"
                )),
            },
            // Einstellungen der Desktop-App; die CLI überspringt sie ohne Warnung (SPEC 9)
            "app" => {}
            other => warnings.push(format!("unbekannter Eintrag `{other}` wird ignoriert")),
        }
    }
    Ok((cfg, warnings))
}

fn parse_sort(value: &toml::Value) -> Option<Vec<SortKey>> {
    value
        .as_array()?
        .iter()
        .map(|v| match v.as_str()? {
            "priority" => Some(SortKey::Priority),
            "due" => Some(SortKey::Due),
            "created" => Some(SortKey::Created),
            _ => None,
        })
        .collect()
}

// ---------- Desktop-App: [app], Schreiben, Dateisuche (SPEC 9, 12.8) ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Theme {
    #[default]
    System,
    Hell,
    Dunkel,
}

pub const FONT_SIZE_DEFAULT: u8 = 14;

/// Einstellungen der Tabelle `[app]` – nur die Desktop-App liest sie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct AppConfig {
    pub theme: Theme,
    pub font_size: u8,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig { theme: Theme::System, font_size: FONT_SIZE_DEFAULT }
    }
}

/// Liest `[app]`; ungültige Werte ergeben Warnungen und den Standardwert.
pub fn parse_app(text: &str) -> (AppConfig, Vec<String>) {
    let mut cfg = AppConfig::default();
    let mut warnings = Vec::new();
    let Ok(table) = text.parse::<toml::Table>() else {
        return (cfg, warnings);
    };
    let Some(app) = table.get("app") else {
        return (cfg, warnings);
    };
    let Some(app) = app.as_table() else {
        warnings.push("`app` muss eine Tabelle [app] sein – wird ignoriert".into());
        return (cfg, warnings);
    };
    for (key, v) in app {
        match key.as_str() {
            "theme" => match v.as_str() {
                Some("system") => cfg.theme = Theme::System,
                Some("hell") => cfg.theme = Theme::Hell,
                Some("dunkel") => cfg.theme = Theme::Dunkel,
                _ => warnings.push("`theme` erlaubt nur \"system\", \"hell\", \"dunkel\" – Standard \"system\"".into()),
            },
            "font_size" => match v.as_integer() {
                Some(n @ 11..=22) => cfg.font_size = n as u8,
                _ => warnings.push(format!("`font_size` muss eine Zahl von 11 bis 22 sein – Standard {FONT_SIZE_DEFAULT}")),
            },
            other => warnings.push(format!("unbekannter Eintrag `app.{other}` wird ignoriert")),
        }
    }
    (cfg, warnings)
}

/// Wert für [`set_entry`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigValue {
    Str(String),
    Bool(bool),
    Int(i64),
    List(Vec<String>),
}

/// Setzt einen Eintrag (`agenda_days`, `app.theme` …) in der Konfigurationsdatei.
/// Kommentare, Reihenfolge und unbekannte Einträge bleiben erhalten; ein Wert, den das
/// Lesen nicht akzeptieren würde, wird abgelehnt und nichts geschrieben.
pub fn set_entry(path: &Path, key: &str, v: ConfigValue) -> Result<()> {
    let item = match v {
        ConfigValue::Str(s) => value(s),
        ConfigValue::Bool(b) => value(b),
        ConfigValue::Int(n) => value(n),
        ConfigValue::List(items) => value(items.into_iter().collect::<Array>()),
    };
    update(path, key, |table, name| {
        table.insert(name, item);
    })
}

/// Entfernt einen Eintrag; danach gilt der Standardwert.
pub fn remove_entry(path: &Path, key: &str) -> Result<()> {
    update(path, key, |table, name| {
        table.remove(name);
    })
}

fn update(path: &Path, key: &str, f: impl FnOnce(&mut Table, &str)) -> Result<()> {
    let old = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e).with_context(|| path.display().to_string()),
    };
    let mut doc: DocumentMut = old.parse().with_context(|| format!("{} ist kein gültiges TOML", path.display()))?;
    let (table_name, name) = match key.split_once('.') {
        Some((t, n)) => (Some(t), n),
        None => (None, key),
    };
    let table = match table_name {
        None => doc.as_table_mut(),
        Some(t) => {
            let entry = doc.entry(t).or_insert(Item::Table(Table::new()));
            match entry.as_table_mut() {
                Some(table) => table,
                None => bail!("`{t}` ist keine Tabelle"),
            }
        }
    };
    f(table, name);
    let text = doc.to_string();
    // Mit denselben Regeln prüfen, mit denen gelesen wird (SPEC 12.8)
    let mut warnings = match parse(&text) {
        Ok((_, w)) => w,
        Err(e) => bail!(e),
    };
    warnings.extend(parse_app(&text).1);
    if let Some(w) = warnings.iter().find(|w| w.contains(&format!("`{name}`")) || w.contains(&format!("`{key}`"))) {
        bail!("{w}");
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    }
    write_atomic(path, text.as_bytes())
}

/// Steht der Eintrag (`agenda_days`, `app.theme` …) in der Datei? Für die Herkunft in den Einstellungen.
pub fn has_entry(path: &Path, key: &str) -> bool {
    let Some(table) = fs::read_to_string(path).ok().and_then(|t| t.parse::<toml::Table>().ok()) else {
        return false;
    };
    match key.split_once('.') {
        Some((t, k)) => table.get(t).and_then(|v| v.as_table()).is_some_and(|t| t.contains_key(k)),
        None => table.contains_key(key),
    }
}

/// Lässt sich die Konfiguration überhaupt verwenden? `false` bei ungültigem TOML oder
/// relativem `file` – dann behält die laufende App ihre bisherigen Einstellungen (SPEC 12.8).
pub fn is_usable(text: &str) -> bool {
    text.parse::<toml::Table>().is_ok() && parse(text).is_ok()
}

/// Woher die App den Pfad zur todo.txt hat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum FileSource {
    Env,
    Config,
    Home,
}

/// Dateisuche der App (SPEC 12.8): `TODO_FILE`, `file`, vorhandene `~/todo.txt`;
/// `None` = erster Start.
pub fn app_todo_file(cfg: &Config) -> Option<(PathBuf, FileSource)> {
    if let Some(p) = env::var("TODO_FILE").ok().filter(|s| !s.is_empty()) {
        return Some((expand_tilde(&p), FileSource::Env));
    }
    if let Some(p) = &cfg.file {
        return Some((p.clone(), FileSource::Config));
    }
    let home = dirs::home_dir()?.join("todo.txt");
    home.exists().then_some((home, FileSource::Home))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_values() {
        let (c, w) = parse("").unwrap();
        assert_eq!(c, Config::default());
        assert!(w.is_empty());

        let (c, w) = parse("date_on_add = false\ncolor = false\ndefault_sort = [\"due\"]\n").unwrap();
        assert!(!c.date_on_add && !c.color);
        assert_eq!(c.default_sort, vec![SortKey::Due]);
        assert!(w.is_empty());
    }

    #[test]
    fn warnings_keep_defaults() {
        let (c, w) = parse("color = 1\nfoo = 2\ndefault_sort = [\"name\"]\n").unwrap();
        assert_eq!(c, Config::default());
        assert_eq!(w.len(), 3);
        let (_, w) = parse("das ist kein toml").unwrap();
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn start_view_agenda_days_and_app_table() {
        let text = "start_view = \"ls\"\nagenda_days = 7\n\n[app]\ntheme = \"dunkel\"\nfont_size = 16\n";
        let (c, w) = parse(text).unwrap();
        assert_eq!(c.start_view, StartView::Ls);
        assert_eq!(c.agenda_days, 7);
        assert!(w.is_empty(), "{w:?}");

        let (c, w) = parse("start_view = \"kalender\"\nagenda_days = 0\n").unwrap();
        assert_eq!(c.start_view, StartView::Agenda);
        assert_eq!(c.agenda_days, AGENDA_DAYS_DEFAULT);
        assert_eq!(w.len(), 2);
        let (c, w) = parse("agenda_days = 15").unwrap();
        assert_eq!((c.agenda_days, w.len()), (AGENDA_DAYS_DEFAULT, 1));
    }

    #[test]
    fn app_table() {
        let (a, w) = parse_app("[app]\ntheme = \"dunkel\"\nfont_size = 16\n");
        assert_eq!((a.theme, a.font_size, w.len()), (Theme::Dunkel, 16, 0));
        let (a, w) = parse_app("[app]\ntheme = \"bunt\"\nfont_size = 40\nx = 1\n");
        assert_eq!(a, AppConfig::default());
        assert_eq!(w.len(), 3);
    }

    #[test]
    fn set_entry_keeps_comments_and_unknown_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("config.toml");
        set_entry(&path, "start_view", ConfigValue::Str("ls".into())).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "start_view = \"ls\"\n");

        fs::write(&path, "# Meine Einstellungen\nfile = \"~/todo.txt\" # wichtig\nfoo = 1\n").unwrap();
        set_entry(&path, "agenda_days", ConfigValue::Int(5)).unwrap();
        set_entry(&path, "app.theme", ConfigValue::Str("hell".into())).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Meine Einstellungen\nfile = \"~/todo.txt\" # wichtig\nfoo = 1\nagenda_days = 5\n"), "{text}");
        assert!(text.contains("[app]\ntheme = \"hell\""), "{text}");

        remove_entry(&path, "agenda_days").unwrap();
        assert!(!fs::read_to_string(&path).unwrap().contains("agenda_days"));
    }

    #[test]
    fn set_entry_rejects_invalid_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        fs::write(&path, "agenda_days = 3\n").unwrap();
        let err = set_entry(&path, "agenda_days", ConfigValue::Int(40)).unwrap_err().to_string();
        assert!(err.contains("agenda_days"), "{err}");
        assert!(set_entry(&path, "file", ConfigValue::Str("relativ.txt".into())).is_err());
        assert!(set_entry(&path, "app.font_size", ConfigValue::Int(5)).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "agenda_days = 3\n");
    }

    #[test]
    fn usable_unless_toml_or_file_is_broken() {
        assert!(is_usable(""));
        assert!(is_usable("agenda_days = 99\nfoo = 1\n")); // nur Warnungen
        assert!(!is_usable("file = \"/tmp/to"));
        assert!(!is_usable("file = \"todo.txt\""));
    }

    #[test]
    fn relative_file_is_fatal() {
        assert!(parse("file = \"todo.txt\"").is_err());
        let (c, _) = parse("file = \"~/x/todo.txt\"").unwrap();
        assert!(c.file.unwrap().is_absolute());
    }
}
