use anyhow::{Result, bail};

use super::{Command, Context, HelpRow, Output};

pub struct Help;

impl Command for Help {
    fn name(&self) -> &'static str {
        "help"
    }
    fn aliases(&self) -> &'static [&'static str] {
        &["h"]
    }
    fn usage(&self) -> &'static str {
        "[Befehl]"
    }
    fn summary(&self) -> &'static str {
        "Hilfe"
    }
    fn help(&self) -> &'static str {
        "/help [Befehl]  ·  Kurz: /h

Ohne Argument: Übersicht aller Befehle. Mit Befehl: Beschreibung und Beispiele.

Beispiele:
  /help
  /help ls"
    }

    fn run(&self, args: &str, ctx: &mut Context) -> Result<Output> {
        let args = args.trim();
        if !args.is_empty() {
            return match ctx.registry.find(args) {
                Some(c) => Ok(Output::HelpCommand { name: c.name(), text: c.help() }),
                None => bail!("Unbekannter Befehl /{} – /help zeigt alle Befehle", args.trim_start_matches('/')),
            };
        }
        let rows = ctx
            .registry
            .commands()
            .iter()
            .map(|c| HelpRow { name: c.name(), aliases: c.aliases(), usage: c.usage(), summary: c.summary() })
            .collect();
        Ok(Output::HelpOverview(rows))
    }
}
