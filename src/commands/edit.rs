use anyhow::{Result, bail};

use super::{Command, Context, Output, parse_numbers};
use crate::due;

pub struct Edit;

impl Command for Edit {
    fn name(&self) -> &'static str {
        "edit"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["e"]
    }
    fn usage(&self) -> &'static str {
        "Nr"
    }
    fn summary(&self) -> &'static str {
        "Aufgabe mit vorausgefülltem Text bearbeiten"
    }
    fn help(&self) -> &'static str {
        "/edit Nr  ·  Kurz: /e

Zeigt die vollständige Zeile – inkl. x, Priorität und Datumsangaben – zum Bearbeiten.
Enter speichert, Strg+C bricht ab. Der neue Text ersetzt die Zeile unverändert –
nur ein relatives due: (z. B. due:fr) wird als Datum gespeichert.
Um eine Erledigung zurückzunehmen, „x Datum “ am Anfang entfernen.

Beispiel:
  /edit 7"
    }
    fn uses_numbers(&self) -> bool {
        true
    }

    fn run(&self, args: &str, ctx: &mut Context) -> Result<Output> {
        // Genau eine Nummer, kein Bereich (SPEC 6.1: `/edit Nr`)
        if args.split_whitespace().count() > 1 || args.contains('-') {
            bail!("Genau eine Nummer angeben – z. B. /edit 3");
        }
        let nums = parse_numbers(args, &ctx.state.doc)?;
        let n = nums[0];
        let old = ctx.state.doc.lines[n - 1].text.clone();
        let Some(new) = ctx.ui.edit_line(&old) else {
            return Ok(Output::Text("Abgebrochen".into()));
        };
        if new == old {
            return Ok(Output::Text("Keine Änderung".into()));
        }
        if new.trim().is_empty() {
            bail!("Leerer Text – zum Löschen /del verwenden");
        }
        // Einzige Ausnahme von „1:1“: relative Fälligkeit wird zum Datum (SPEC 6.3)
        let new = due::normalize_line(&new, ctx.state.today())?;
        if new == old {
            return Ok(Output::Text("Keine Änderung".into()));
        }
        let state = &mut *ctx.state;
        let mut doc = state.doc.clone();
        doc.set_text(n, new.clone());
        state.save(doc, format!("/edit {n}"))?;
        let today = state.today();
        Ok(Output::Text(format!("~ {n} {}", state.renderer.raw_line(&new, today))))
    }
}
