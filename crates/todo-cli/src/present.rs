//! Textausgabe der REPL aus den Ergebnissen der Befehle (SPEC 8, 11).
//!
//! Hier entsteht genau der Text, den die Befehle bis Version 3 selbst ausgegeben
//! haben; die Desktop-App nutzt stattdessen die Daten aus `Output`.

use chrono::NaiveDate;

use todo_core::commands::{Change, HelpRow, Output, TagKind, plural};
use crate::render::Renderer;
use todo_core::view::Listing;

/// Text zu einem Ergebnis; `None` bei `Nothing` und `Quit`.
pub fn present(output: &Output, r: &Renderer, today: NaiveDate) -> Option<String> {
    Some(match output {
        Output::Nothing | Output::Quit => return None,
        Output::Info(s) => s.clone(),
        Output::Changed(change) => change_text(change, r, today),
        Output::Listing(listing) => listing_text(listing, r, today),
        Output::Agenda(agenda) => r.agenda(agenda, today),
        Output::Tags { kind, rows } => tags_text(*kind, rows, r, today),
        Output::Archived { tasks, blanks, listing } => format!(
            "Archiviert: {} nach done.txt, {} entfernt\n{}",
            plural(*tasks, "Aufgabe", "Aufgaben"),
            plural(*blanks, "Leerzeile", "Leerzeilen"),
            listing_text(listing, r, today)
        ),
        Output::HelpOverview(rows) => help_text(rows),
        Output::HelpCommand { text, .. } => (*text).to_string(),
    })
}

/// Vorschau betroffener Zeilen vor einer Rückfrage, z. B. bei `/del`.
pub fn preview(lines: &[(usize, String)], r: &Renderer, today: NaiveDate) -> String {
    lines.iter().map(|(n, raw)| format!("  {n} {}", r.raw_line(raw, today))).collect::<Vec<_>>().join("\n")
}

fn change_text(change: &Change, r: &Renderer, today: NaiveDate) -> String {
    match change {
        Change::Added { num, raw } => format!("+ {num} {}", r.raw_line(raw, today)),
        Change::Edited { num, raw } => format!("~ {num} {}", r.raw_line(raw, today)),
        Change::Done(items) => items
            .iter()
            .map(|(n, raw)| match raw {
                Some(raw) => format!("✓ {n} {}", r.raw_line(raw, today)),
                None => format!("{n} ist bereits erledigt"),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Change::Deleted(nums) => {
            format!("Gelöscht: {}", nums.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(", "))
        }
        Change::Undone(label) => format!("Rückgängig: {label}"),
    }
}

fn listing_text(listing: &Listing, r: &Renderer, today: NaiveDate) -> String {
    let mut out = r.list(&listing.entries, today);
    out.push_str(&r.footer(listing.entries.len(), listing.total, listing.done_in_todo));
    out
}

fn tags_text(kind: TagKind, rows: &[(String, usize)], r: &Renderer, today: NaiveDate) -> String {
    if rows.is_empty() {
        return match kind {
            TagKind::Projects => "Keine Projekte in offenen Aufgaben",
            TagKind::Contexts => "Keine Kontexte in offenen Aufgaben",
        }
        .to_string();
    }
    let width = rows.iter().map(|(name, _)| name.chars().count()).max().unwrap_or(0);
    let num_width = rows.iter().map(|(_, n)| n.to_string().len()).max().unwrap_or(1);
    let table = rows
        .iter()
        .map(|(name, n)| format!("{name}{}  {n:>num_width$}", " ".repeat(width - name.chars().count())))
        .collect::<Vec<_>>()
        .join("\n");
    r.tokens(&table, today)
}

fn help_text(rows: &[HelpRow]) -> String {
    let names: Vec<String> = rows
        .iter()
        .map(|c| {
            let mut names = format!("/{}", c.name);
            for a in c.aliases {
                names.push_str(&format!(", /{a}"));
            }
            if !c.usage.is_empty() {
                names.push(' ');
                names.push_str(c.usage);
            }
            names
        })
        .collect();
    let width = names.iter().map(|n| n.chars().count()).max().unwrap_or(0);
    let mut out = String::from("Freitext ohne / fügt eine Aufgabe hinzu. Nummern = Zeilennummern in todo.txt.\n\n");
    for (names, row) in names.iter().zip(rows) {
        let pad = width - names.chars().count();
        out.push_str(&format!("  {names}{}  {}\n", " ".repeat(pad), row.summary));
    }
    out.push_str("\n/help <befehl> zeigt Details, z. B. /help ls · Strg+D beendet");
    out
}
