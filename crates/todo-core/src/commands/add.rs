use anyhow::{Result, anyhow};

use super::{Change, Command, Context, Output};
use crate::app::State;
use crate::{due, parser};

pub struct Add;

/// Hängt das aktive Projekt an, wenn der Text gar kein +projekt enthält (SPEC 6.2).
/// Liefert die Zeile und – falls angehängt – das Projekt.
pub fn with_active_project(state: &State, mut raw: String) -> (String, Option<String>) {
    match &state.active_project {
        Some(p) if parser::parse(&raw).projects.is_empty() => {
            raw.push(' ');
            raw.push_str(p);
            (raw, Some(p.clone()))
        }
        _ => (raw, None),
    }
}

impl Command for Add {
    fn name(&self) -> &'static str {
        "add"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["a"]
    }
    fn usage(&self) -> &'static str {
        "Text"
    }
    fn summary(&self) -> &'static str {
        "Aufgabe hinzufügen (auch Freitext ohne /)"
    }
    fn help(&self) -> &'static str {
        "/add Text  ·  Kurz: /a  ·  oder einfach Freitext ohne /

Hängt die Aufgabe als neue Zeile ans Ende von todo.txt und gibt ihre Nummer aus.
- Das Erstellungsdatum wird automatisch gesetzt (abschaltbar mit date_on_add = false).
- (A) am Anfang setzt die Priorität; ein Datum am Anfang gilt als Erstellungsdatum.
- Text, der mit „x “ beginnt, wird abgelehnt (würde als erledigt gelten).
- Aufgaben, die mit / beginnen, nur über /add erfassen.
- Ist per /use ein Projekt aktiv und enthält der Text kein +projekt, wird es angehängt.
- due: darf relativ sein und wird als Datum gespeichert: heute, morgen, übermorgen,
  mo–so (nächster nach heute), 3d, 2w, 1m, oder 1–31 (nächster Tag mit dieser Nummer).

Beispiele:
  Login-Bug fixen +digra @rechner
  (A) Release vorbereiten due:2026-12-01
  Steuer abgeben +privat due:fr
  /add /etc/hosts prüfen"
    }

    fn run(&self, args: &str, ctx: &mut Context) -> Result<Output> {
        let text = args.trim();
        if text.is_empty() {
            return Ok(Output::Nothing);
        }
        let state = &mut *ctx.state;
        let today = state.today();
        let raw = parser::build_add(text, today, state.config.date_on_add).map_err(|e| anyhow!(e))?;
        // Relative Fälligkeit wie due:fr wird als Datum gespeichert (SPEC 6.3)
        let raw = due::normalize_line(&raw, today)?;
        let (raw, _) = with_active_project(state, raw);
        let mut doc = state.doc.clone();
        let n = doc.push_line(raw.clone());
        state.save(doc, format!("/add {text}"))?;
        Ok(Output::Changed(Change::Added { num: n, raw }))
    }
}
