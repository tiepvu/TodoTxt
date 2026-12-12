//! Eingabeschleife mit History und Tab-Vervollständigung (SPEC 5.2).

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::PathBuf;

use chrono::NaiveDate;

use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hint, Hinter};
use rustyline::history::DefaultHistory;
use rustyline::validate::Validator;
use rustyline::{CompletionType, Config, Editor, Helper};

use todo_core::app::State;
use todo_core::commands::{Output, Prompter, Registry, execute};
use todo_core::config::StartView;
use todo_core::due;
use crate::present;
use crate::render::Renderer;

/// Vervollständigt Befehle (am Zeilenanfang), `+projekte` und `@kontexte` und zeigt
/// bei relativer Fälligkeit das Datum als Hinweis (SPEC 5.2).
#[derive(Default)]
pub struct ReplHelper {
    commands: Vec<String>,
    tokens: Vec<String>,
    today: Option<NaiveDate>,
    color: bool,
}

impl ReplHelper {
    fn refresh(&mut self, registry: &Registry, state: &State) {
        self.commands = registry.completion_words();
        let mut set = BTreeSet::new();
        for (_, t) in state.tasks() {
            set.extend(t.projects);
            set.extend(t.contexts);
        }
        self.tokens = set.into_iter().collect();
        self.today = Some(state.today());
    }
}

impl Completer for ReplHelper {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, _ctx: &rustyline::Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        let before = &line[..pos];
        let start = before.rfind(char::is_whitespace).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
        let word = &before[start..];
        if word.is_empty() {
            return Ok((start, Vec::new()));
        }
        let lower = word.to_lowercase();
        let pool: &[String] = if start == 0 && word.starts_with('/') { &self.commands } else { &self.tokens };
        let candidates = pool
            .iter()
            .filter(|c| c.to_lowercase().starts_with(&lower))
            .map(|c| Pair { display: c.clone(), replacement: c.clone() })
            .collect();
        Ok((start, candidates))
    }
}

/// Nur zur Anzeige – Pfeil rechts übernimmt den Hinweis nicht in die Zeile.
pub struct DueHint(String);

impl Hint for DueHint {
    fn display(&self) -> &str {
        &self.0
    }
    fn completion(&self) -> Option<&str> {
        None
    }
}

/// Hinweis für `due:fr` o. Ä. direkt vor dem Cursor am Zeilenende, z. B. `  → Fr 18.12.`.
pub fn due_hint(line: &str, pos: usize, today: NaiveDate) -> Option<String> {
    if pos != line.len() {
        return None;
    }
    let word = line[..pos].rsplit(char::is_whitespace).next()?;
    let value = word.strip_prefix("due:")?;
    let date = due::resolve_relative(value, today)?;
    Some(format!("  → {}", due::day_label(date)))
}

impl Hinter for ReplHelper {
    type Hint = DueHint;

    fn hint(&self, line: &str, pos: usize, _ctx: &rustyline::Context<'_>) -> Option<DueHint> {
        due_hint(line, pos, self.today?).map(DueHint)
    }
}

impl Highlighter for ReplHelper {
    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        if self.color { Cow::Owned(format!("\x1b[90m{hint}\x1b[0m")) } else { Cow::Borrowed(hint) }
    }
}
impl Validator for ReplHelper {}
impl Helper for ReplHelper {}

type ReplEditor = Editor<ReplHelper, DefaultHistory>;

struct EditorPrompter<'a> {
    editor: &'a mut ReplEditor,
    renderer: Renderer,
    today: NaiveDate,
}

impl Prompter for EditorPrompter<'_> {
    fn show(&mut self, lines: &[(usize, String)]) {
        println!("{}", present::preview(lines, &self.renderer, self.today));
    }

    fn confirm(&mut self, question: &str) -> bool {
        match self.editor.readline(question) {
            Ok(answer) => matches!(answer.trim().to_lowercase().as_str(), "j" | "ja" | "y" | "yes"),
            Err(_) => false,
        }
    }

    fn edit_line(&mut self, initial: &str) -> Option<String> {
        self.editor.readline_with_initial("bearbeiten> ", (initial, "")).ok()
    }
}

pub fn run(mut state: State, history: Option<PathBuf>, color: bool) -> anyhow::Result<()> {
    let registry = Registry::new();
    let renderer = Renderer { color };
    let config = Config::builder()
        .auto_add_history(false)
        .completion_type(CompletionType::List)
        .history_ignore_dups(true)?
        .max_history_size(1000)?
        .build();
    let mut editor: ReplEditor = Editor::with_config(config)?;
    let mut helper = ReplHelper { color, ..Default::default() };
    helper.refresh(&registry, &state);
    editor.set_helper(Some(helper));
    if let Some(path) = &history {
        let _ = editor.load_history(path);
    }

    // Startansicht (SPEC 5.1)
    let start = match state.config.start_view {
        StartView::Agenda => Some("/agenda"),
        StartView::Ls => Some("/ls"),
        StartView::None => None,
    };
    if let Some(cmd) = start {
        println!();
        let today = state.today();
        let mut ui = EditorPrompter { editor: &mut editor, renderer, today };
        let result = execute(&registry, cmd, &mut state, &mut ui);
        print_result(&result, &renderer, state.today());

    }

    loop {
        let line = match editor.readline(&state.prompt()) {
            Ok(line) => line,
            Err(ReadlineError::Interrupted) => continue,
            Err(ReadlineError::Eof) => break,
            Err(e) => return Err(e.into()),
        };
        if !line.trim().is_empty() {
            let _ = editor.add_history_entry(line.as_str());
            save_history(&mut editor, history.as_ref());
        }
        let result = {
            let today = state.today();
            let mut ui = EditorPrompter { editor: &mut editor, renderer, today };
            execute(&registry, &line, &mut state, &mut ui)
        };
        if matches!(result, Ok(Output::Quit)) {
            break;
        }
        print_result(&result, &renderer, state.today());
        if let Some(h) = editor.helper_mut() {
            h.refresh(&registry, &state);
        }
    }
    save_history(&mut editor, history.as_ref());
    Ok(())
}

fn print_result(result: &anyhow::Result<Output>, renderer: &Renderer, today: NaiveDate) {
    match result {
        Ok(output) => {
            if let Some(text) = present::present(output, renderer, today) {
                println!("{text}");
            }
        }
        Err(e) => println!("{}", renderer.error(&format!("Fehler: {e:#}"))),
    }
}

fn save_history(editor: &mut ReplEditor, path: Option<&PathBuf>) {
    if let Some(path) = path {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = editor.save_history(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_only_for_relative_due_at_line_end() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 12).unwrap();
        let line = "Steuer +privat due:fr";
        assert_eq!(due_hint(line, line.len(), today).as_deref(), Some("  → Fr 18.12."));
        assert_eq!(due_hint(line, 3, today), None);
        assert_eq!(due_hint("x due:2026-12-18", 16, today), None);
        assert_eq!(due_hint("x due:bald", 10, today), None);
        assert_eq!(due_hint("x due:", 6, today), None);
    }
}
