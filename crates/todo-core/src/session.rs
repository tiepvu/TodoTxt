//! Schnittstelle für Oberflächen ohne Terminal, z. B. die Desktop-App (SPEC 11, 12).
//!
//! Befehle laufen wie in der REPL über [`execute`]. Rückfragen (`/del`,
//! `/archive`, `/edit`) gehen in zwei Schritten: Ohne Antwort bricht der Befehl
//! ohne Änderung ab und [`Session::run`] liefert die Frage; die Oberfläche fragt
//! nach und ruft den Befehl mit der Antwort erneut auf. Hat sich die Datei
//! dazwischen geändert, greift die normale Prüfung aus SPEC 5.3.

use anyhow::Result;
use chrono::{Datelike, NaiveDate};

use crate::app::State;
use crate::commands::{Output, Prompter, Registry, TagKind, execute, tag_counts, with_active_project};
use crate::filter::{self, Status};
use crate::task::Task;
use crate::view::{self, Agenda, Listing};
use crate::{due, parser};

/// Antworten auf Rückfragen eines Befehls, falls schon bekannt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", derive(serde::Deserialize))]
pub struct Answers {
    /// Ja/Nein, z. B. bei `/del` und `/archive`
    pub confirm: Option<bool>,
    /// Bearbeiteter Text bei `/edit`; `Some(None)` = abgebrochen
    pub edit: Option<Option<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "data"))]
pub enum Question {
    /// Ja/Nein mit den betroffenen Zeilen (Nummer, Rohtext)
    Confirm { preview: Vec<(usize, String)>, question: String },
    /// Vorausgefüllte Zeile bei `/edit`
    Edit { initial: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", content = "data"))]
pub enum Reply {
    Done(Output),
    Ask(Question),
}

/// Liefert vorab gegebene Antworten; fehlt eine, merkt er sich die Frage.
struct ScriptedPrompter<'a> {
    answers: &'a Answers,
    preview: Vec<(usize, String)>,
    asked: Option<Question>,
}

impl Prompter for ScriptedPrompter<'_> {
    fn show(&mut self, lines: &[(usize, String)]) {
        self.preview = lines.to_vec();
    }

    fn confirm(&mut self, question: &str) -> bool {
        match self.answers.confirm {
            Some(answer) => answer,
            None => {
                let preview = std::mem::take(&mut self.preview);
                self.asked = Some(Question::Confirm { preview, question: question.trim_end().to_string() });
                false
            }
        }
    }

    fn edit_line(&mut self, initial: &str) -> Option<String> {
        match &self.answers.edit {
            Some(answer) => answer.clone(),
            None => {
                self.asked = Some(Question::Edit { initial: initial.to_string() });
                None
            }
        }
    }
}

/// Eine Zeile, wie sie gelesen wird – für die Vorschau im Bearbeiten-Modus (SPEC 12.6).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct LinePreview {
    /// Die Zeile, wie sie gespeichert würde (relative Fälligkeit aufgelöst)
    pub raw: String,
    pub task: Task,
    /// Meldung, die das Speichern ergäbe – die Oberfläche zeigt sie erst bei Enter
    pub error: Option<String>,
    /// `due:` steht in der Zeile, ist aber (noch) kein gültiges Datum, z. B. beim Tippen
    pub due_invalid: bool,
    /// Beim Erfassen: das aktive Projekt, das angehängt würde (`/use`)
    pub project_added: Option<String>,
}

/// Ein Befehl für den Hilfe-Bereich (SPEC 12.5).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct HelpEntry {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub usage: &'static str,
    pub summary: &'static str,
    /// Hilfetext ohne den Abschnitt „Beispiele:“
    pub text: String,
    pub examples: Vec<String>,
}

pub struct Session {
    pub state: State,
    registry: Registry,
}

impl Session {
    pub fn new(state: State) -> Session {
        Session { state, registry: Registry::new() }
    }

    /// Führt eine Eingabezeile aus wie die REPL.
    pub fn run(&mut self, line: &str, answers: &Answers) -> Result<Reply> {
        let mut ui = ScriptedPrompter { answers, preview: Vec::new(), asked: None };
        let output = execute(&self.registry, line, &mut self.state, &mut ui)?;
        Ok(match ui.asked {
            Some(q) => Reply::Ask(q),
            None => Reply::Done(output),
        })
    }

    /// Datei neu einlesen, wenn sie sich geändert hat (Dateiüberwachung der App).
    pub fn refresh(&mut self) -> Result<bool> {
        if self.state.disk_changed()? {
            self.state.reload()?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn agenda(&self, filter: &str) -> Result<Agenda> {
        let f = filter::parse(filter, self.state.today())?;
        if f.status != Status::Open {
            anyhow::bail!("status: geht nur mit /ls");
        }
        Ok(view::agenda(&self.state, &f, self.state.config.agenda_days))
    }

    pub fn list(&self, filter: &str) -> Result<Listing> {
        let f = filter::parse(filter, self.state.today())?;
        view::listing(&self.state, &f)
    }

    pub fn tags(&self, kind: TagKind) -> Vec<(String, usize)> {
        tag_counts(&self.state, kind)
    }

    /// Tage eines Monats mit der Anzahl offener Aufgaben, die dann fällig sind (Kalender).
    pub fn month(&self, year: i32, month: u32) -> Vec<(NaiveDate, usize)> {
        let mut days: Vec<(NaiveDate, usize)> = Vec::new();
        for (_, task) in self.state.tasks() {
            let Some(d) = task.due.filter(|d| !task.done && d.year() == year && d.month() == month) else {
                continue;
            };
            match days.iter_mut().find(|(day, _)| *day == d) {
                Some((_, n)) => *n += 1,
                None => days.push((d, 1)),
            }
        }
        days.sort();
        days
    }

    /// Vorschau beim Bearbeiten (`/edit`): die Zeile 1:1, nur relative Fälligkeit aufgelöst.
    pub fn preview(&self, raw: &str) -> LinePreview {
        let mut p = with_due(raw.to_string(), self.state.today());
        if p.error.is_none() && raw.trim().is_empty() {
            p.error = Some("Leerer Text – zum Löschen /del verwenden".into());
        }
        p
    }

    /// Vorschau beim Erfassen (Freitext, `/add`): wie die Zeile gespeichert würde –
    /// mit Erstellungsdatum, Priorität vorn und angehängtem aktivem Projekt.
    pub fn preview_add(&self, text: &str) -> LinePreview {
        let today = self.state.today();
        let built = parser::build_add(text, today, self.state.config.date_on_add);
        let (raw, error) = match built {
            Ok(raw) => (raw, None),
            Err(e) => (text.trim().to_string(), Some(e.to_string())),
        };
        let mut p = with_due(raw, today);
        if error.is_some() {
            p.error = error;
            return p;
        }
        let (raw, added) = with_active_project(&self.state, p.raw);
        p.task = parser::parse(&raw);
        p.raw = raw;
        p.project_added = added;
        p
    }

    pub fn help(&self) -> Vec<HelpEntry> {
        self.registry
            .commands()
            .iter()
            .map(|c| {
                let (text, examples) = split_examples(c.help());
                HelpEntry {
                    name: c.name(),
                    aliases: c.aliases(),
                    usage: c.usage(),
                    summary: c.summary(),
                    text,
                    examples,
                }
            })
            .collect()
    }
}

/// Löst relative Fälligkeit auf; ist ein `due:` ungültig, bleibt die Zeile, wie sie ist.
fn with_due(raw: String, today: NaiveDate) -> LinePreview {
    match due::normalize_line(&raw, today) {
        Ok(line) => LinePreview { task: parser::parse(&line), raw: line, error: None, due_invalid: false, project_added: None },
        Err(e) => LinePreview {
            task: parser::parse(&raw),
            raw,
            error: Some(e.to_string()),
            due_invalid: true,
            project_added: None,
        },
    }
}

/// Trennt den Abschnitt „Beispiel(e):“ vom Hilfetext; jede eingerückte Zeile ist ein Beispiel.
fn split_examples(help: &str) -> (String, Vec<String>) {
    let marker = ["\nBeispiele:\n", "\nBeispiel:\n"].into_iter().find_map(|m| help.find(m).map(|i| (i, m.len())));
    match marker {
        Some((i, len)) => {
            let examples = help[i + len..].lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            (help[..i].trim_end().to_string(), examples)
        }
        None => (help.to_string(), Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::split_examples;

    #[test]
    fn examples_are_split_off() {
        let (text, ex) = split_examples("/pri Nr Prio\n\nText.\n\nBeispiele:\n  /pri 3 A\n  /pri 3 -");
        assert_eq!(text, "/pri Nr Prio\n\nText.");
        assert_eq!(ex, vec!["/pri 3 A", "/pri 3 -"]);
        assert_eq!(split_examples("ohne").1, Vec::<String>::new());
    }
}
