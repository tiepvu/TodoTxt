//! `/projects` und `/contexts`: Tokens mit Anzahl offener Aufgaben (SPEC 6.2).

use anyhow::Result;

use super::{Command, Context, Output, TagKind};
use crate::app::State;
use crate::task::Task;

/// Zählt offene Aufgaben je Token; Groß-/Kleinschreibung zählt nicht (wie beim Filter).
/// Angezeigt wird die erste Schreibweise in der Datei. Sortiert nach Anzahl, dann Name.
/// Projekte bzw. Kontexte mit Anzahl offener Aufgaben – für `/projects`, `/contexts` und die App.
pub fn tag_counts(state: &State, kind: TagKind) -> Vec<(String, usize)> {
    match kind {
        TagKind::Projects => counts(state, |t| &t.projects),
        TagKind::Contexts => counts(state, |t| &t.contexts),
    }
}

fn counts(state: &State, tokens: fn(&Task) -> &[String]) -> Vec<(String, usize)> {
    let mut rows: Vec<(String, String, usize)> = Vec::new(); // (klein, Anzeige, Anzahl)
    for (_, task) in state.tasks().filter(|(_, t)| !t.done) {
        let mut seen: Vec<String> = Vec::new();
        for tok in tokens(&task) {
            let key = tok.to_lowercase();
            if seen.contains(&key) {
                continue;
            }
            match rows.iter_mut().find(|r| r.0 == key) {
                Some(row) => row.2 += 1,
                None => rows.push((key.clone(), tok.clone(), 1)),
            }
            seen.push(key);
        }
    }
    rows.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    rows.into_iter().map(|(_, name, n)| (name, n)).collect()
}

pub struct Projects;

impl Command for Projects {
    fn name(&self) -> &'static str {
        "projects"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["pj"]
    }
    fn summary(&self) -> &'static str {
        "alle Projekte mit Anzahl offener Aufgaben"
    }
    fn help(&self) -> &'static str {
        "/projects  ·  Kurz: /pj

Listet alle +projekte aus todo.txt mit der Anzahl offener Aufgaben,
die meisten zuerst. Erledigte Aufgaben zählen nicht mit."
    }

    fn run(&self, _args: &str, ctx: &mut Context) -> Result<Output> {
        Ok(Output::Tags { kind: TagKind::Projects, rows: counts(ctx.state, |t| &t.projects) })
    }
}

pub struct Contexts;

impl Command for Contexts {
    fn name(&self) -> &'static str {
        "contexts"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["cx"]
    }
    fn summary(&self) -> &'static str {
        "alle Kontexte mit Anzahl offener Aufgaben"
    }
    fn help(&self) -> &'static str {
        "/contexts  ·  Kurz: /cx

Listet alle @kontexte aus todo.txt mit der Anzahl offener Aufgaben,
die meisten zuerst. Erledigte Aufgaben zählen nicht mit."
    }

    fn run(&self, _args: &str, ctx: &mut Context) -> Result<Output> {
        Ok(Output::Tags { kind: TagKind::Contexts, rows: counts(ctx.state, |t| &t.contexts) })
    }
}
