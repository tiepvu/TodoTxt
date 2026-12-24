//! Befehl `todo` im Terminal (SPEC 12.8), nur macOS: Verknüpfung in /usr/local/bin auf die
//! CLI im App-Paket. Unter Windows trägt der Installer den Ordner in den PATH ein.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Steht unter macOS ohne Zutun im PATH (/etc/paths).
pub const LINK: &str = "/usr/local/bin/todo";

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Link {
    Missing,
    /// Zeigt auf die CLI dieser App
    Ours,
    /// Zeigt auf eine todo.app an anderer Stelle, z. B. nach dem Verschieben
    Moved,
    /// Etwas anderes – nicht anfassen
    Foreign,
}

/// Mitgelieferte CLI; `None`, wenn die App nicht aus einem Paket läuft (Entwicklung).
pub fn bundled_cli() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let cli = dir.join("todo");
    (dir.ends_with("Contents/MacOS") && cli.is_file()).then_some(cli)
}

pub fn status(link: &Path, cli: &Path) -> Link {
    let Ok(meta) = fs::symlink_metadata(link) else { return Link::Missing };
    match fs::read_link(link) {
        Ok(target) if meta.is_symlink() && target == cli => Link::Ours,
        Ok(target) if target.ends_with("todo.app/Contents/MacOS/todo") => Link::Moved,
        _ => Link::Foreign,
    }
}

/// Startet die App vom Installationsabbild oder aus einer vorübergehenden Kopie von macOS
/// (App Translocation), wäre die Verknüpfung bald ungültig.
fn temporary(cli: &Path) -> bool {
    cli.starts_with("/Volumes") || cli.components().any(|c| c.as_os_str() == "AppTranslocation")
}

/// Legt die Verknüpfung an oder entfernt sie. Fremde Dateien bleiben unberührt.
pub fn set(link: &Path, cli: &Path, on: bool) -> Result<(), String> {
    let found = status(link, cli);
    match (on, found) {
        (true, Link::Ours) | (false, Link::Missing) => return Ok(()),
        (_, Link::Foreign) => {
            return Err(format!("{} gehört nicht zu dieser App und bleibt unverändert", link.display()));
        }
        (true, _) if temporary(cli) => {
            return Err("Bitte todo zuerst in den Ordner „Programme“ verschieben und von dort starten".into());
        }
        _ => {}
    }
    let direct = if on { create(link, cli, found) } else { fs::remove_file(link) };
    match direct {
        Err(e) if matches!(e.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound) => {
            as_admin(&shell_script(link, cli, on))
        }
        other => other.map_err(|e| e.to_string()),
    }
}

fn create(link: &Path, cli: &Path, found: Link) -> std::io::Result<()> {
    if found == Link::Moved {
        fs::remove_file(link)?;
    }
    std::os::unix::fs::symlink(cli, link)
}

fn shell_script(link: &Path, cli: &Path, on: bool) -> String {
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
    let link_q = quote(link);
    // Nur eine Verknüpfung entfernen, nie eine inzwischen dort liegende Datei
    let remove = format!("if [ -L {link_q} ]; then /bin/rm {link_q}; fi");
    if !on {
        return remove;
    }
    let dir = quote(link.parent().unwrap_or(link));
    format!("/bin/mkdir -p {dir} && {remove} && /bin/ln -s {} {link_q}", quote(cli))
}

/// /usr/local/bin gehört root: macOS fragt in einem eigenen Dialog nach dem Kennwort.
fn as_admin(script: &str) -> Result<(), String> {
    let text = script.replace('\\', "\\\\").replace('"', "\\\"");
    let source = format!(
        "do shell script \"{text}\" with prompt \"todo möchte den Befehl „todo“ im Terminal einrichten oder entfernen.\" with administrator privileges"
    );
    let out = Command::new("/usr/bin/osascript").args(["-e", &source]).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let msg = String::from_utf8_lossy(&out.stderr);
    Err(if msg.contains("(-128)") { "abgebrochen, nichts geändert".into() } else { msg.trim().to_string() })
}

/// Einzeln installierte CLI an üblichen Orten; je nach PATH startet sie statt unserer.
pub fn other_install(home: &Path) -> Option<PathBuf> {
    [home.join(".local/bin/todo"), home.join(".cargo/bin/todo"), PathBuf::from("/opt/homebrew/bin/todo")]
        .into_iter()
        .find(|p| p.exists())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn link_is_created_renewed_and_removed() {
        let dir = tempfile::tempdir().unwrap();
        let (link, cli) = (dir.path().join("todo"), dir.path().join("neu/todo.app/Contents/MacOS/todo"));
        assert_eq!(status(&link, &cli), Link::Missing);
        set(&link, &cli, true).unwrap();
        assert_eq!(status(&link, &cli), Link::Ours);
        set(&link, &cli, false).unwrap();
        assert_eq!(status(&link, &cli), Link::Missing);

        // App wurde verschoben: Die alte, ins Leere zeigende Verknüpfung wird ersetzt
        symlink("/alt/todo.app/Contents/MacOS/todo", &link).unwrap();
        assert_eq!(status(&link, &cli), Link::Moved);
        set(&link, &cli, true).unwrap();
        assert_eq!(fs::read_link(&link).unwrap(), cli);
    }

    #[test]
    fn foreign_files_stay_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let (link, cli) = (dir.path().join("todo"), dir.path().join("todo.app/Contents/MacOS/todo"));
        fs::write(&link, "fremd").unwrap();
        assert!(set(&link, &cli, true).is_err() && set(&link, &cli, false).is_err());
        assert_eq!(fs::read_to_string(&link).unwrap(), "fremd");
        fs::remove_file(&link).unwrap();
        symlink("/opt/anderes/todo", &link).unwrap();
        assert!(set(&link, &cli, true).is_err() && set(&link, &cli, false).is_err());
        assert_eq!(fs::read_link(&link).unwrap(), Path::new("/opt/anderes/todo"));
    }

    #[test]
    fn no_link_to_temporary_locations() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("todo");
        for cli in ["/Volumes/todo/todo.app/Contents/MacOS/todo", "/private/var/folders/x/AppTranslocation/y/d/todo.app/Contents/MacOS/todo"] {
            assert!(set(&link, Path::new(cli), true).is_err());
        }
        assert_eq!(status(&link, Path::new("/x")), Link::Missing);
    }

    /// Das Skript für den Admin-Fall, hier ohne Admin-Rechte ausgeführt.
    #[test]
    fn admin_script_handles_quotes_and_missing_dir() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("bin neu/todo");
        let cli = dir.path().join("Eva's \"Apps\"/todo.app/Contents/MacOS/todo");
        let sh = |on| assert!(Command::new("/bin/sh").args(["-c", &shell_script(&link, &cli, on)]).status().unwrap().success());
        sh(true);
        assert_eq!(status(&link, &cli), Link::Ours);
        sh(false);
        assert_eq!(status(&link, &cli), Link::Missing);
    }
}
