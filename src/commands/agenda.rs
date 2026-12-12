//! `/agenda`: fällige Aufgaben nach Tagen (SPEC 6.2, Version 3).

use anyhow::{Result, bail};

use super::{Command, Context, Output};
use crate::filter::{self, Status};
use crate::view;

pub struct Agenda;

impl Command for Agenda {
    fn name(&self) -> &'static str {
        "agenda"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["ag"]
    }
    fn usage(&self) -> &'static str {
        "[Filter]"
    }
    fn summary(&self) -> &'static str {
        "fällige Aufgaben nach Tagen: überfällig, heute, die nächsten Tage"
    }
    fn help(&self) -> &'static str {
        "/agenda [Filter]  ·  Kurz: /ag

Zeigt offene Aufgaben mit due:, gruppiert nach Tagen: Überfällig, Heute, Morgen,
Übermorgen – wie viele Tage, legt agenda_days in der Konfiguration fest (Standard 3).
Innerhalb eines Tages nach Priorität sortiert. Aufgaben ohne Fälligkeit erscheinen nicht.
Wird beim Start automatisch gezeigt (start_view in der Konfiguration).

Filter wie bei /ls schränken zusätzlich ein; status: geht nur mit /ls.
Ein per /use aktives Projekt gilt auch hier, * ignoriert es.

Beispiele:
  /agenda
  /agenda +digra
  /agenda pri:A-B"
    }

    fn run(&self, args: &str, ctx: &mut Context) -> Result<Output> {
        let state = &*ctx.state;
        let f = filter::parse(args, state.today())?;
        if f.status != Status::Open {
            bail!("status: geht nur mit /ls");
        }
        Ok(Output::Agenda(view::agenda(state, &f, state.config.agenda_days)))
    }
}
